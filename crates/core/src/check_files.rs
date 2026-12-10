//! Files shared between `rheo watch` and `rheo lsp`, kept in
//! `<build dir>/.rheo-check/`.
//!
//! A running watch compiles the whole project anyway, so it writes a
//! heartbeat marker (`watch.json`) and its diagnostics (`diagnostics.json`)
//! here. The language server reads them rather than compiling the project a
//! second time. Liveness is the marker's mtime alone: when it goes stale the
//! language server falls back to its own checks.

use crate::output::OutputConfig;
use crate::project::ProjectConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How often a watch rewrites its marker.
pub const HEARTBEAT: Duration = Duration::from_secs(2);
/// A marker older than this is dead (three missed beats).
pub const STALE_AFTER: Duration = Duration::from_secs(6);

const MARKER_FILE: &str = "watch.json";
const DIAGNOSTICS_FILE: &str = "diagnostics.json";

/// The `.rheo-check` directory under `project`'s build dir. Ignores any CLI
/// `--build-dir` so every process agrees; `None` if the build dir cannot be
/// resolved.
pub fn check_dir(project: &ProjectConfig) -> Option<PathBuf> {
    let build_dir = crate::build::resolve_build_dir(project, None).ok()?;
    Some(OutputConfig::new(&project.root, build_dir).dir_for_plugin(".rheo-check"))
}

/// Serializes `value` to `path` via a temp file in the same directory, then
/// renames it into place.
pub fn write_json_atomic(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let json = serde_json::to_vec(value).map_err(io::Error::other)?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{name}.{}.{n}.tmp", std::process::id()));
    let result = std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Written by a running watch as a heartbeat.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WatchMarker {
    pub pid: u32,
    pub rheo_version: String,
    pub root: PathBuf,
}

impl WatchMarker {
    /// Writes (or refreshes) the current process's marker in `dir`.
    pub fn write(dir: &Path) -> io::Result<()> {
        let marker = Self {
            pid: std::process::id(),
            rheo_version: env!("CARGO_PKG_VERSION").to_string(),
            root: std::env::current_dir().unwrap_or_default(),
        };
        write_json_atomic(&dir.join(MARKER_FILE), &marker)
    }

    /// Best-effort delete.
    pub fn remove(dir: &Path) {
        let _ = std::fs::remove_file(dir.join(MARKER_FILE));
    }

    /// True iff the marker parses, matches this rheo version, and was
    /// touched within [`STALE_AFTER`].
    pub fn is_live(dir: &Path) -> bool {
        let path = dir.join(MARKER_FILE);
        let Ok(bytes) = std::fs::read(&path) else {
            return false;
        };
        let Ok(marker) = serde_json::from_slice::<Self>(&bytes) else {
            return false;
        };
        if marker.rheo_version != env!("CARGO_PKG_VERSION") {
            return false;
        }
        let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
            return false;
        };
        // A future mtime (clock skew) counts as fresh.
        modified.elapsed().map_or(true, |age| age <= STALE_AFTER)
    }
}

/// Writes LSP `Diagnostic` objects keyed by `file://` URI.
pub fn write_diagnostics(
    dir: &Path,
    by_uri: &BTreeMap<String, Vec<serde_json::Value>>,
) -> io::Result<()> {
    write_json_atomic(&dir.join(DIAGNOSTICS_FILE), by_uri)
}

/// The diagnostics a watch wrote; `None` when absent or unreadable.
pub fn read_diagnostics(dir: &Path) -> Option<BTreeMap<String, Vec<serde_json::Value>>> {
    let bytes = std::fs::read(dir.join(DIAGNOSTICS_FILE)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn write_json_atomic_leaves_no_temp_file() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sub").join("x.json");
        write_json_atomic(&path, &vec![1, 2, 3]).unwrap();
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["x.json".to_string()]);
    }

    #[test]
    fn fresh_marker_is_live() {
        let tmp = tempfile::tempdir().unwrap();
        WatchMarker::write(tmp.path()).unwrap();
        assert!(WatchMarker::is_live(tmp.path()));
    }

    #[test]
    fn old_marker_is_not_live() {
        let tmp = tempfile::tempdir().unwrap();
        WatchMarker::write(tmp.path()).unwrap();
        let file = std::fs::File::options()
            .write(true)
            .open(tmp.path().join(MARKER_FILE))
            .unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(10))
            .unwrap();
        assert!(!WatchMarker::is_live(tmp.path()));
    }

    #[test]
    fn other_version_marker_is_not_live() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = WatchMarker {
            pid: 1,
            rheo_version: "0.0.0-other".into(),
            root: PathBuf::from("/x"),
        };
        write_json_atomic(&tmp.path().join(MARKER_FILE), &marker).unwrap();
        assert!(!WatchMarker::is_live(tmp.path()));
    }

    #[test]
    fn missing_marker_is_not_live() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!WatchMarker::is_live(tmp.path()));
    }

    #[test]
    fn diagnostics_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(read_diagnostics(tmp.path()).is_none());
        let mut map = BTreeMap::new();
        map.insert(
            "file:///a.typ".to_string(),
            vec![serde_json::json!({"message": "boom", "severity": 1})],
        );
        write_diagnostics(tmp.path(), &map).unwrap();
        assert_eq!(read_diagnostics(tmp.path()), Some(map));
    }

    #[test]
    fn remove_deletes_marker() {
        let tmp = tempfile::tempdir().unwrap();
        WatchMarker::write(tmp.path()).unwrap();
        WatchMarker::remove(tmp.path());
        assert!(!tmp.path().join(MARKER_FILE).exists());
        assert!(!WatchMarker::is_live(tmp.path()));
    }
}
