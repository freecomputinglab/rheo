//! Follows a live `rheo watch`. While a watch heartbeats in the project's
//! check directory, the language server runs no checks of its own: a thread
//! loads the watch's labels and diagnostics whenever they change and sends
//! them down the same channel a `ProjectChecker` uses.
//!
//! The watch compiles files on disk, so while it is live rheo's own
//! diagnostics reflect saved files only; tinymist's per-page diagnostics
//! still follow the editor's buffers.
//!
//! When the watch stops, the follower does nothing further. The session's
//! gate opens again, so the next `didOpen` or `didSave` runs the language
//! server's own check as before.

use super::diagnostics::Checked;
use rheo_core::Buffers;
use rheo_core::check_files::{WatchMarker, read_diagnostics};
use rheo_core::label_cache::CacheKey;
use rheo_core::labels::LabelIndex;
use rheo_core::project::ProjectConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, SystemTime};

const POLL: Duration = Duration::from_secs(1);
const LABELS_FILE: &str = "labels.json";
const DIAGNOSTICS_FILE: &str = "diagnostics.json";

/// The mtimes of the labels and diagnostics files last loaded.
pub(crate) type Seen = (Option<SystemTime>, Option<SystemTime>);

fn mtime(path: PathBuf) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// One poll: whether a watch is live, and, when it is and its results are
/// new since `last`, those results.
pub(crate) fn poll_once(
    dir: &Path,
    project: &ProjectConfig,
    last: &mut Option<Seen>,
) -> (bool, Option<Checked>) {
    if !WatchMarker::is_live(dir) {
        return (false, None);
    }
    let now = (
        mtime(dir.join(LABELS_FILE)),
        mtime(dir.join(DIAGNOSTICS_FILE)),
    );
    if *last == Some(now) {
        return (true, None);
    }
    *last = Some(now);
    let buffers = Buffers::default();
    let labels = CacheKey::for_project(project, &buffers).and_then(|key| {
        key.read()?;
        Some(key.merge(LabelIndex::default(), &buffers))
    });
    let diagnostics = read_diagnostics(dir).unwrap_or_default();
    (true, Some(Checked::from_watch(diagnostics, labels)))
}

/// Spawns the follower for `project`, storing liveness in `live`. It ends
/// when `done` has no receiver or the session has dropped its handle on `live`.
pub(crate) fn spawn(
    dir: PathBuf,
    project: Arc<rheo_core::Build>,
    live: Arc<AtomicBool>,
    done: Sender<Checked>,
) {
    thread::spawn(move || {
        let mut last = None;
        loop {
            let (now_live, checked) = poll_once(&dir, project.project(), &mut last);
            live.store(now_live, Ordering::SeqCst);
            if let Some(checked) = checked
                && done.send(checked).is_err()
            {
                return;
            }
            if !now_live {
                // Forget what was loaded: a restarted watch reloads.
                last = None;
            }
            // The session holds the other handle on `live`; once it is gone,
            // stop, dropping `done` so the publishing thread can end. Without
            // this a session that never sees a watch would never send, never
            // learn the receiver is gone, and keep the proxy from exiting.
            if Arc::strong_count(&live) == 1 {
                return;
            }
            thread::sleep(POLL);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_core::check_files::write_diagnostics;
    use std::collections::BTreeMap;

    fn project(root: &Path) -> ProjectConfig {
        std::fs::write(
            root.join("rheo.toml"),
            format!("version = \"{}\"\n", env!("CARGO_PKG_VERSION")),
        )
        .unwrap();
        ProjectConfig::from_path(root, None).unwrap()
    }

    #[test]
    fn polls_follow_the_watch() {
        let tmp = tempfile::tempdir().unwrap();
        let project = project(tmp.path());
        let dir = tmp.path().join("check");
        let mut last = None;
        let (live, checked) = poll_once(&dir, &project, &mut last);
        assert!(!live && checked.is_none());

        std::fs::create_dir_all(&dir).unwrap();
        WatchMarker::write(&dir).unwrap();
        write_diagnostics(&dir, &BTreeMap::new()).unwrap();
        let (live, checked) = poll_once(&dir, &project, &mut last);
        assert!(live && checked.is_some());
        let (live, checked) = poll_once(&dir, &project, &mut last);
        assert!(live && checked.is_none());

        let file = std::fs::File::options()
            .write(true)
            .open(dir.join(DIAGNOSTICS_FILE))
            .unwrap();
        file.set_modified(SystemTime::now() + Duration::from_secs(1))
            .unwrap();
        let (live, checked) = poll_once(&dir, &project, &mut last);
        assert!(live && checked.is_some());

        let marker = std::fs::File::options()
            .write(true)
            .open(dir.join("watch.json"))
            .unwrap();
        marker
            .set_modified(SystemTime::now() - Duration::from_secs(10))
            .unwrap();
        let (live, checked) = poll_once(&dir, &project, &mut last);
        assert!(!live && checked.is_none());
    }
}
