use crate::{
    Result,
    assets::CopyGlobs,
    project::{ProjectConfig, ProjectMode},
};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use tracing::{debug, info, warn};

/// The set of asset sources a build depends on, used by the watcher to decide
/// which changed files are relevant — independent of file extension.
///
/// This is derived from what the format plugins actually declare through the
/// [`FormatPlugin::assets`](crate::FormatPlugin::assets) mechanism (plus
/// project/plugin/package `copy` globs), so watch coverage tracks whatever each
/// plugin — or an imported Typst package — contributes, without hard-coding any
/// extension. Build it with [`crate::Build::watch_asset_spec`].
#[derive(Debug, Default)]
pub struct WatchAssetSpec {
    /// Absolute (canonicalized where possible) source paths of every resolved
    /// asset across all enabled plugins.
    asset_paths: HashSet<PathBuf>,
    /// Compiled copy-glob sets (absolute patterns), pre-compiled by the caller
    /// so the watcher and the copy step share one glob engine and one
    /// compilation — see [`CopyGlobs`].
    copy_globs: Vec<CopyGlobs>,
    /// Package `source_root` directories that must be watched in addition to the
    /// project root, since package assets live outside the project tree.
    package_roots: Vec<PathBuf>,
}

impl WatchAssetSpec {
    /// Assemble a spec from resolved asset source paths, pre-compiled copy
    /// globs, and package source roots. Asset paths are canonicalized where
    /// possible so they compare equal to the (canonicalized) paths reported by
    /// the filesystem watcher; each `CopyGlobs`'s base must already have been
    /// canonicalized by the caller for the same reason.
    pub fn new(
        asset_paths: Vec<PathBuf>,
        copy_globs: Vec<CopyGlobs>,
        mut package_roots: Vec<PathBuf>,
    ) -> Self {
        let asset_paths = asset_paths
            .into_iter()
            .map(|p| p.canonicalize().unwrap_or(p))
            .collect();

        package_roots = package_roots
            .into_iter()
            .map(|p| p.canonicalize().unwrap_or(p))
            .collect();
        package_roots.sort();
        package_roots.dedup();

        Self {
            asset_paths,
            copy_globs,
            package_roots,
        }
    }

    /// Directories outside the project root that must also be watched.
    pub fn package_roots(&self) -> &[PathBuf] {
        &self.package_roots
    }

    /// True if `path` is one of the resolved asset sources or matches a copy glob.
    fn matches(&self, path: &Path) -> bool {
        let canonical = path.canonicalize().ok();
        if self.asset_paths.contains(path)
            || canonical
                .as_deref()
                .is_some_and(|c| self.asset_paths.contains(c))
        {
            return true;
        }
        self.copy_globs
            .iter()
            .any(|g| g.is_match(path) || canonical.as_deref().is_some_and(|c| g.is_match(c)))
    }
}

/// How long the watcher waits for the filesystem to go quiet before it
/// recompiles.
///
/// ONE SAVE IS SEVERAL EVENTS — an editor writing a temp file and renaming it,
/// a formatter rewriting a handful of files — and coalescing them into one
/// rebuild is what this exists for. It is not a place to be generous: this
/// interval is added to EVERY rebuild, so on a project that compiles quickly it
/// IS the rebuild. MEASURED on a project whose compile costs ~0.8s, the old
/// 1-second window made the edit-to-output latency 1.8s.
const DEBOUNCE_QUIET: Duration = Duration::from_millis(150);

/// The ceiling on how long a batch of changes may postpone its own rebuild.
///
/// [`DEBOUNCE_QUIET`] restarts on every event, so a process writing steadily —
/// a formatter walking a tree, a script generating content, a long `git
/// checkout` — can defer a rebuild indefinitely. Measured from the FIRST change
/// of a batch rather than the last, so a rebuild always happens within this of
/// something having changed.
const DEBOUNCE_MAX: Duration = Duration::from_millis(750);

/// How often the watch loop wakes to re-check its two debounce deadlines.
///
/// Has to be well under [`DEBOUNCE_QUIET`], or the quiet window is really this
/// interval rounded up.
const DEBOUNCE_POLL: Duration = Duration::from_millis(50);

/// Event indicating files have changed and compilation should be triggered
#[derive(Debug)]
pub enum WatchEvent {
    /// Source files or assets changed, trigger recompilation. `assets` is true
    /// when a changed path was one the browser caches under an unchanged URL.
    /// `paths` is every relevant path in this debounced batch (`Content` and
    /// `Asset` alike) — a narrowed rebuild (`Build::rebuild`) reads it to
    /// decide whether the batch is exactly spine vertebra sources.
    FilesChanged { assets: bool, paths: Vec<PathBuf> },
    /// Config file changed, need to reload ProjectConfig
    ConfigChanged,
}

/// A registered filesystem watcher whose events queue on `rx` until
/// [`watch_project`] drains them. Started before the initial build, so an edit
/// made while that build runs is rebuilt like any other, not lost.
pub struct ProjectWatcher {
    watcher: RecommendedWatcher,
    rx: Receiver<notify::Result<notify::Event>>,
    watched_roots: Vec<PathBuf>,
}

impl ProjectWatcher {
    /// Register watches for:
    /// - All .typ files in the project
    /// - Assets declared by the format plugins or imported packages (any filename,
    ///   any subdirectory, any extension — see [`WatchAssetSpec`])
    /// - Project configuration (rheo.toml)
    pub fn start(project: &ProjectConfig, asset_spec: &WatchAssetSpec) -> Result<Self> {
        let (tx, rx) = channel();

        // Create watcher
        let mut watcher = RecommendedWatcher::new(
            tx,
            notify::Config::default().with_poll_interval(Duration::from_millis(500)),
        )
        .map_err(|e| crate::RheoError::file_watcher(e, "creating file watcher"))?;

        // Watch based on project mode
        match project.mode {
            ProjectMode::SingleFile => {
                // Watch only the single file's parent directory (non-recursive)
                let file_to_watch = &project.typ_files[0];
                let watch_dir = file_to_watch.parent().ok_or_else(|| {
                    crate::RheoError::project_config("file has no parent directory")
                })?;

                info!(file = %file_to_watch.display(), "watching single file");
                watcher
                    .watch(watch_dir, RecursiveMode::NonRecursive)
                    .map_err(|e| crate::RheoError::file_watcher(e, "watching file directory"))?;
            }
            ProjectMode::Directory => {
                // Existing behavior: recursive watch of project root
                info!(path = %project.root.display(), "watching project directory");
                watcher
                    .watch(&project.root, RecursiveMode::Recursive)
                    .map_err(|e| crate::RheoError::file_watcher(e, "watching project directory"))?;
            }
        }

        // Watch each package source root (outside the project tree) so edits to
        // package-declared assets also trigger rebuilds. A failure here is not fatal:
        // the package cache may be read-only or large, and the rest of the watch
        // should still work.
        let mut watched_roots: Vec<PathBuf> = Vec::new();
        for root in asset_spec.package_roots() {
            match watcher.watch(root, RecursiveMode::Recursive) {
                Ok(()) => {
                    debug!(path = %root.display(), "watching package asset root");
                    watched_roots.push(root.to_path_buf());
                }
                Err(e) => {
                    warn!(error = %e, path = %root.display(), "failed to watch package asset root")
                }
            }
        }

        // The loaded config file may live outside the primary watched tree — in an
        // ancestor directory (single-file walk-up) or at a custom `--config` path.
        // Watch its parent directory (non-recursive) when it is not already covered,
        // so config edits are detected regardless of mode or filename.
        let primary_watch_dir = match project.mode {
            ProjectMode::SingleFile => project.typ_files[0].parent(),
            ProjectMode::Directory => Some(project.root.as_path()),
        };
        if let Some(config_parent) = project.config_path.as_deref().and_then(|p| p.parent())
            && primary_watch_dir.is_none_or(|primary| !config_parent.starts_with(primary))
        {
            match watcher.watch(config_parent, RecursiveMode::NonRecursive) {
                Ok(()) => debug!(path = %config_parent.display(), "watching config directory"),
                Err(e) => {
                    warn!(error = %e, path = %config_parent.display(), "failed to watch config directory")
                }
            }
        }

        Ok(Self {
            watcher,
            rx,
            watched_roots,
        })
    }
}

/// Watch project files for changes and trigger recompilation
///
/// Changes are debounced on TWO deadlines, and both are needed: a rebuild fires
/// once the filesystem has been quiet for [`DEBOUNCE_QUIET`], or once
/// [`DEBOUNCE_MAX`] has passed since the first change of the batch, whichever
/// comes first. The quiet window coalesces the several events one editor save
/// produces; the ceiling keeps a steady stream of writes from postponing the
/// rebuild forever.
///
/// The asset spec is replaced whenever the callback returns one, which
/// `rheo watch` does on every config reload. The watcher then registers new
/// package roots and drops stale ones, so an asset or package added to
/// `rheo.toml` mid-session is picked up without a restart.
///
/// # Arguments
/// * `watcher` - Started by [`ProjectWatcher::start`]; its queued events run first
/// * `project` - Project configuration with source files
/// * `build_dir` - Canonicalized build directory path to exclude from watching
/// * `asset_spec` - Resolved asset sources / package roots to treat as relevant
/// * `callback` - Function called when files change, receives WatchEvent.
///   `Ok(Some(spec))` replaces the asset spec; `Ok(None)` leaves it unchanged
///
/// # Returns
/// * `Ok(())` when watching stops gracefully (e.g., Ctrl+C)
pub fn watch_project<F>(
    watcher: ProjectWatcher,
    project: &ProjectConfig,
    build_dir: &Path,
    mut asset_spec: WatchAssetSpec,
    mut callback: F,
) -> Result<()>
where
    F: FnMut(WatchEvent) -> Result<Option<WatchAssetSpec>>,
{
    let ProjectWatcher {
        mut watcher,
        rx,
        mut watched_roots,
    } = watcher;

    // `first_event_time` below is set by ANY relevant change, so it is the
    // "anything pending?" gate; `batch` only picks WHICH event to send.
    let mut batch = Batch::default();
    let mut last_event_time = std::time::Instant::now();
    // Set on the FIRST change of a batch and cleared when that batch fires, so
    // `DEBOUNCE_MAX` has something to measure from. `None` means nothing is
    // pending, and is therefore the "anything to do?" test.
    let mut first_event_time: Option<std::time::Instant> = None;

    info!("watching for changes (press Ctrl+C to stop)");

    loop {
        match rx.recv_timeout(DEBOUNCE_POLL) {
            Ok(result) => {
                match result {
                    // Ignore Access events (file opens/reads) - only care about
                    // modifications. The Typst compiler opens source files during
                    // compilation, which would trigger infinite recompilation loops
                    // if we treated Access as a change.
                    Ok(event) if !matches!(event.kind, notify::EventKind::Access(_)) => {
                        // Filter events to only relevant files (.typ files, rheo.toml, assets)
                        let mut relevant: Vec<&Path> = Vec::new();
                        for path in &event.paths {
                            match classify(path, project, build_dir, &asset_spec) {
                                Some(r) => batch.note(r, path.clone()),
                                None => continue,
                            }
                            relevant.push(path);
                        }

                        if !relevant.is_empty() {
                            debug!(paths = ?relevant, "detected file changes");
                            last_event_time = std::time::Instant::now();
                            first_event_time.get_or_insert(last_event_time);
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        warn!(error = %e, "file watcher error");
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                // Watcher channel closed - exit cleanly
                info!("file watcher stopped");
                break;
            }
        }

        // ONCE PER ITERATION, whichever arm above ran, and that placement is the
        // point of it: checked only on the timeout arm, the `DEBOUNCE_MAX`
        // ceiling could never fire during exactly the situation it exists for —
        // a stream of events arriving faster than the poll, which never reaches
        // a timeout at all.
        if let Some(first) = first_event_time
            && (last_event_time.elapsed() >= DEBOUNCE_QUIET || first.elapsed() >= DEBOUNCE_MAX)
        {
            let event = batch.event();

            match callback(event) {
                Ok(Some(spec)) => {
                    let wanted = spec.package_roots().to_vec();
                    let (to_watch, to_unwatch) = package_root_changes(&watched_roots, &wanted);
                    for root in to_unwatch {
                        if let Err(e) = watcher.unwatch(&root) {
                            debug!(error = %e, path = %root.display(), "failed to unwatch package asset root");
                        }
                        watched_roots.retain(|r| r != &root);
                    }
                    for root in to_watch {
                        match watcher.watch(&root, RecursiveMode::Recursive) {
                            Ok(()) => {
                                debug!(path = %root.display(), "watching package asset root");
                                watched_roots.push(root);
                            }
                            Err(e) => {
                                warn!(error = %e, path = %root.display(), "failed to watch package asset root")
                            }
                        }
                    }
                    asset_spec = spec;
                }
                Ok(None) => {}
                Err(e) => warn!(error = %e, "compilation failed, continuing to watch"),
            }

            // Reset for the next batch of changes.
            batch = Batch::default();
            first_event_time = None;
        }
    }

    Ok(())
}

/// Diff the package roots currently watched against the wanted set, returning
/// `(to_watch, to_unwatch)`.
fn package_root_changes(watched: &[PathBuf], wanted: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let to_watch = wanted
        .iter()
        .filter(|w| !watched.contains(w))
        .cloned()
        .collect();
    let to_unwatch = watched
        .iter()
        .filter(|w| !wanted.contains(w))
        .cloned()
        .collect();
    (to_watch, to_unwatch)
}

/// Rebuild once per `rebuild [<path>...]` line on stdin, with no filesystem
/// watcher and no debounce. Ends when stdin does. See [`parse_request`].
pub fn watch_stdin<F>(
    project: &ProjectConfig,
    build_dir: &Path,
    mut asset_spec: WatchAssetSpec,
    mut callback: F,
) -> Result<()>
where
    F: FnMut(WatchEvent) -> Result<Option<WatchAssetSpec>>,
{
    use std::io::BufRead;

    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| crate::RheoError::file_watcher(e.into(), "reading stdin"))?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some(paths) = parse_request(line) else {
            warn!(line, "unrecognised request, expected `rebuild [<path>...]`");
            continue;
        };

        let mut batch = Batch::default();
        for path in paths {
            let path = project.root.join(path);
            match classify(&path, project, build_dir, &asset_spec) {
                Some(r) => batch.note(r, path),
                None => warn!(path = %path.display(), "path is not relevant to the build"),
            }
        }

        match callback(batch.event()) {
            Ok(Some(spec)) => asset_spec = spec,
            Ok(None) => {}
            Err(e) => warn!(error = %e, "compilation failed, continuing to watch"),
        }
    }

    info!("stdin closed");
    Ok(())
}

/// The paths of a `rebuild [<path>...]` line, or `None` for any other line.
fn parse_request(line: &str) -> Option<Vec<&str>> {
    let mut words = line.split_whitespace();
    (words.next()? == "rebuild").then(|| words.collect())
}

/// What one batch of changed paths amounts to.
#[derive(Default)]
struct Batch {
    /// `rheo.toml` changed: needs a full project reload rather than a recompile.
    config: bool,
    /// A changed path was a declared asset, copy glob or font: the browser holds
    /// its old bytes under an unchanged URL, so it must navigate rather than morph.
    assets: bool,
    /// Every relevant path in the batch, see [`WatchEvent::FilesChanged`].
    paths: Vec<PathBuf>,
}

impl Batch {
    fn note(&mut self, r: Relevance, path: PathBuf) {
        self.paths.push(path);
        match r {
            Relevance::Config => self.config = true,
            Relevance::Asset => self.assets = true,
            Relevance::Content => {}
        }
    }

    /// A config change subsumes a file change, since reloading the project
    /// recompiles it anyway.
    fn event(&mut self) -> WatchEvent {
        if self.config {
            WatchEvent::ConfigChanged
        } else {
            WatchEvent::FilesChanged {
                assets: self.assets,
                paths: std::mem::take(&mut self.paths),
            }
        }
    }
}

/// Why a changed path matters to the build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Relevance {
    /// The project's configuration file.
    Config,
    /// A declared asset, a copy-glob match, or a font. The browser holds the
    /// old bytes under an unchanged URL, so only a navigation picks these up.
    Asset,
    /// A `.typ` source file, whose compiled HTML is the whole delta.
    Content,
}

/// Classify why a path matters to the build, or `None` if it doesn't.
fn classify(
    path: &Path,
    project: &ProjectConfig,
    build_dir: &Path,
    asset_spec: &WatchAssetSpec,
) -> Option<Relevance> {
    // CRITICAL: Exclude all paths under the build directory to prevent infinite loops
    // Try canonicalized comparison first (handles symlinks and relative paths)
    if let Ok(canonical_path) = path.canonicalize() {
        if canonical_path.starts_with(build_dir) {
            return None;
        }
    }
    // Fallback: If canonicalize fails (file doesn't exist yet), check prefix match
    // This handles cases where notify fires events for paths being created
    else if path.starts_with(build_dir) {
        return None;
    }

    // `rheo lsp` writes and deletes support files under `<root>/.rheo/lsp/` when
    // a project opens or closes. Nothing the build reads lives there, so a change
    // must not trigger a full rebuild. Only that subdirectory is excluded.
    let lsp_support = project.root.join(".rheo").join("lsp");
    let lsp_support_canonical = lsp_support
        .canonicalize()
        .unwrap_or_else(|_| lsp_support.clone());
    if path.starts_with(&lsp_support) || path.starts_with(&lsp_support_canonical) {
        return None;
    }
    if let Ok(canonical_path) = path.canonicalize()
        && canonical_path.starts_with(&lsp_support_canonical)
    {
        return None;
    }

    // The config file is relevant in both modes (see `is_config_path`).
    if is_config_path(path, project) {
        return Some(Relevance::Config);
    }

    // A declared/resolved asset (from any plugin or imported package) or a
    // copy-glob match is relevant regardless of extension or location. This
    // covers both project-local assets and package assets under a package root.
    if asset_spec.matches(path) {
        return Some(Relevance::Asset);
    }

    match project.mode {
        ProjectMode::SingleFile => {
            // Otherwise only the exact target .typ file is relevant.
            (path == project.typ_files[0].as_path()).then_some(Relevance::Content)
        }
        ProjectMode::Directory => {
            // Any .typ file in the project triggers recompilation.
            if path.extension().and_then(|e| e.to_str()) == Some("typ") {
                return Some(Relevance::Content);
            }

            // Check if it's a font file
            let font_extensions = ["ttf", "otf", "woff", "woff2"];
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| font_extensions.contains(&e))
                .then_some(Relevance::Asset)
        }
    }
}

/// True if `path` is the project's configuration file.
///
/// Matches the actually-loaded `project.config_path` (so a custom-named or
/// relocated `--config` file is detected), and also any file literally named
/// `rheo.toml` so that creating a config where none existed still triggers a
/// reload.
fn is_config_path(path: &Path, project: &ProjectConfig) -> bool {
    if let Some(cfg) = project.config_path.as_deref()
        && same_file(path, cfg)
    {
        return true;
    }
    path.file_name().and_then(|n| n.to_str()) == Some("rheo.toml")
}

/// Compare two paths for identity, tolerating non-canonical forms (e.g. a
/// relative `--config` argument vs. an absolute event path).
fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_package_root_changes() {
        let p = |s: &str| PathBuf::from(s);
        let (w, u) = package_root_changes(&[p("a"), p("b")], &[p("b"), p("c")]);
        assert_eq!((w, u), (vec![p("c")], vec![p("a")]));
        let (w, u) = package_root_changes(&[p("a")], &[p("a")]);
        assert!(w.is_empty() && u.is_empty());
    }

    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Build a directory-mode project rooted at `temp` with one .typ file.
    fn dir_project(temp: &TempDir) -> ProjectConfig {
        fs::write(temp.path().join("doc.typ"), "#heading[Test]").unwrap();
        ProjectConfig::from_path(temp.path(), None).unwrap()
    }

    #[test]
    fn parse_request_lines() {
        assert_eq!(parse_request("rebuild"), Some(vec![]));
        assert_eq!(
            parse_request("rebuild a.typ b.typ"),
            Some(vec!["a.typ", "b.typ"])
        );
        assert_eq!(parse_request("  rebuild a.typ  "), Some(vec!["a.typ"]));
        assert_eq!(parse_request(""), None);
        assert_eq!(parse_request("nonsense"), None);
    }

    #[test]
    fn batch_event_precedence() {
        let mut b = Batch::default();
        assert!(matches!(
            b.event(),
            WatchEvent::FilesChanged { assets: false, .. }
        ));
        b.note(Relevance::Asset, PathBuf::from("a.css"));
        assert!(matches!(
            b.event(),
            WatchEvent::FilesChanged { assets: true, .. }
        ));
        b.note(Relevance::Config, PathBuf::from("rheo.toml"));
        assert!(matches!(b.event(), WatchEvent::ConfigChanged));
    }

    fn empty_spec() -> WatchAssetSpec {
        WatchAssetSpec::default()
    }

    #[test]
    fn test_declared_asset_with_any_extension_is_relevant() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        // A plugin might declare an asset with any extension — here .scss in a
        // subdirectory. The watcher must treat it as relevant purely because it
        // is a declared source, not because of its extension.
        let scss = project.root.join("styles").join("theme.scss");
        let spec = WatchAssetSpec::new(vec![scss.clone()], vec![], vec![]);

        assert_eq!(
            classify(&scss, &project, &build_dir, &spec),
            Some(Relevance::Asset)
        );
        // An undeclared file with the same unusual extension is NOT relevant.
        let other = project.root.join("styles").join("other.scss");
        assert_eq!(classify(&other, &project, &build_dir, &spec), None);
    }

    #[test]
    fn test_font_file_is_asset_relevance() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        let font = project.root.join("fonts").join("custom.woff2");
        assert_eq!(
            classify(&font, &project, &build_dir, &empty_spec()),
            Some(Relevance::Asset)
        );
    }

    #[test]
    fn test_copy_glob_match_is_relevant() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        let spec = WatchAssetSpec::new(
            vec![],
            vec![CopyGlobs::compile(&project.root, &["images/**".to_string()]).unwrap()],
            vec![],
        );

        let matched = project.root.join("images").join("logo.png");
        assert_eq!(
            classify(&matched, &project, &build_dir, &spec),
            Some(Relevance::Asset)
        );

        let unmatched = project.root.join("docs").join("notes.md");
        assert_eq!(classify(&unmatched, &project, &build_dir, &spec), None);
    }

    #[test]
    fn test_package_asset_path_is_relevant() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        // Simulate a package source root outside the project tree.
        let pkg_root = TempDir::new().unwrap();
        let pkg_css = pkg_root.path().join("assets").join("pkg.css");
        let spec = WatchAssetSpec::new(
            vec![pkg_css.clone()],
            vec![],
            vec![pkg_root.path().to_path_buf()],
        );

        assert_eq!(
            classify(&pkg_css, &project, &build_dir, &spec),
            Some(Relevance::Asset)
        );
        assert_eq!(spec.package_roots().len(), 1);

        // A file under the package root that is not a declared asset is ignored.
        let stray = pkg_root.path().join("assets").join("readme.bin");
        assert_eq!(classify(&stray, &project, &build_dir, &spec), None);
    }

    #[test]
    fn test_typ_file_still_relevant() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        let typ = project.root.join("chapters").join("intro.typ");
        assert_eq!(
            classify(&typ, &project, &build_dir, &empty_spec()),
            Some(Relevance::Content)
        );
    }

    #[test]
    fn test_asset_under_build_dir_is_excluded() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");
        fs::create_dir_all(&build_dir).unwrap();

        // A generated asset under the build dir must never re-trigger the watcher,
        // even if it is a declared asset source.
        let generated = build_dir.join("style.css");
        fs::write(&generated, "body {}").unwrap();
        let spec = WatchAssetSpec::new(vec![generated.clone()], vec![], vec![]);

        assert_eq!(classify(&generated, &project, &build_dir, &spec), None);
    }

    #[test]
    fn test_lsp_support_files_are_excluded() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        // Support files written by `rheo lsp`, both existing and already deleted.
        let lsp_dir = project.root.join(".rheo").join("lsp").join("typ");
        fs::create_dir_all(&lsp_dir).unwrap();
        let metadata = lsp_dir.join("metadata.typ");
        fs::write(&metadata, "#let x = 1").unwrap();
        assert_eq!(
            classify(&metadata, &project, &build_dir, &empty_spec()),
            None
        );
        let deleted = lsp_dir.join("rheo.typ");
        assert_eq!(
            classify(&deleted, &project, &build_dir, &empty_spec()),
            None
        );

        // A page under the content dir is still relevant.
        let typ = project.root.join("intro.typ");
        assert_eq!(
            classify(&typ, &project, &build_dir, &empty_spec()),
            Some(Relevance::Content)
        );
    }

    /// A single-file project whose loaded config lives at `config_path`.
    fn single_file_project(root: &Path, config_path: PathBuf) -> ProjectConfig {
        ProjectConfig {
            name: "document".into(),
            root: root.to_path_buf(),
            config: crate::RheoConfig::default(),
            typ_files: vec![root.join("document.typ")],
            mode: ProjectMode::SingleFile,
            config_path: Some(config_path),
        }
    }

    #[test]
    fn test_config_file_relevant_in_single_file_mode() {
        let temp = TempDir::new().unwrap();
        let config = temp.path().join("rheo.toml");
        let project = single_file_project(temp.path(), config.clone());
        let build_dir = temp.path().join("build");

        assert_eq!(
            classify(&config, &project, &build_dir, &empty_spec()),
            Some(Relevance::Config)
        );
        assert!(is_config_path(&config, &project));
    }

    #[test]
    fn test_custom_named_config_is_relevant() {
        let temp = TempDir::new().unwrap();
        let config = temp.path().join("prod.toml");
        let project = single_file_project(temp.path(), config.clone());
        let build_dir = temp.path().join("build");

        // The custom-named config is detected via project.config_path...
        assert_eq!(
            classify(&config, &project, &build_dir, &empty_spec()),
            Some(Relevance::Config)
        );
        assert!(is_config_path(&config, &project));
        // ...while an unrelated .toml is not.
        let other = temp.path().join("other.toml");
        assert_eq!(classify(&other, &project, &build_dir, &empty_spec()), None);
    }

    #[test]
    fn test_sibling_rheo_toml_relevant_in_directory_mode() {
        let temp = TempDir::new().unwrap();
        let project = dir_project(&temp);
        let build_dir = project.root.join("build");

        // Directory mode with no loaded config still reacts to a rheo.toml by name.
        let config = project.root.join("rheo.toml");
        assert_eq!(
            classify(&config, &project, &build_dir, &empty_spec()),
            Some(Relevance::Config)
        );
    }

    #[test]
    fn test_single_file_target_and_asset_relevant_others_not() {
        let temp = TempDir::new().unwrap();
        let file = temp.path().join("document.typ");
        fs::write(&file, "#heading[Test]").unwrap();
        let project = ProjectConfig::from_path(&file, None).unwrap();
        let build_dir = project.root.join("build");

        let css = project.root.join("custom.css");
        let spec = WatchAssetSpec::new(vec![css.clone()], vec![], vec![]);

        // The target file and the declared asset are relevant.
        assert_eq!(
            classify(&project.typ_files[0], &project, &build_dir, &spec),
            Some(Relevance::Content)
        );
        assert_eq!(
            classify(&css, &project, &build_dir, &spec),
            Some(Relevance::Asset)
        );

        // Another .typ file in the same directory is NOT relevant in single-file mode.
        let other = project.root.join("other.typ");
        assert_eq!(classify(&other, &project, &build_dir, &spec), None);
    }
}
