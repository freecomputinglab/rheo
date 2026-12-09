//! rheo's own project-wide check, run beside tinymist's per-page diagnostics,
//! and the merge of both into the one list per file LSP publishes.
//!
//! LSP replaces a file's whole diagnostic list on every publish, so the two
//! sources cannot be forwarded separately: each would erase the other.

use rheo_core::diagnostics::report::{DiagnosticReport, Severity, SourceFile};
use rheo_core::labels::LabelIndex;
use rheo_core::project::ProjectConfig;
use rheo_core::{Buffers, Build, BuildOptions, FormatPlugin, Result};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use tracing::{info, warn};

/// LSP diagnostics by document URI.
type ByUri = BTreeMap<String, Vec<Value>>;

/// What one check needs besides the build: the editor's unsaved texts, the
/// URI each open file goes by, and the document whose open or save asked
/// for it, which carries whatever has no editable file of its own.
pub struct CheckRequest {
    pub buffers: Buffers,
    pub uris: HashMap<PathBuf, String>,
    pub trigger: String,
}

/// One finished check: rheo's diagnostics by URI, and the labels it compiled,
/// absent when the compile failed.
pub struct Checked {
    diagnostics: ByUri,
    labels: Option<LabelIndex>,
}

/// One prepared project build, checked on a worker thread. A request made
/// while a check runs replaces any already waiting, and the running check's
/// now-stale result is discarded; results go to `done`.
pub struct ProjectChecker {
    build: Arc<Build>,
    root: PathBuf,
    queue: Arc<Mutex<Queue>>,
    done: Sender<Checked>,
}

#[derive(Default)]
struct Queue {
    running: bool,
    next: Option<CheckRequest>,
}

impl ProjectChecker {
    /// Prepares an HTML-only build of the project at `root` that writes nothing.
    pub fn open(root: &Path, done: Sender<Checked>) -> Result<Self> {
        let project = ProjectConfig::from_path(root, None)?;
        let root = project.root.clone();
        let plugins: Vec<Box<dyn FormatPlugin>> = vec![Box::new(rheo_html::HtmlPlugin)];
        let opts = BuildOptions {
            formats: vec!["html".to_string()],
            ..Default::default()
        };
        Ok(Self {
            build: Arc::new(Build::prepare(project, plugins, opts)?),
            root,
            queue: Arc::default(),
            done,
        })
    }

    /// Checks the project with `request`, never blocking the caller.
    pub fn check(&self, request: CheckRequest) {
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if queue.running {
            queue.next = Some(request);
            return;
        }
        queue.running = true;
        drop(queue);
        let (build, root) = (self.build.clone(), self.root.clone());
        let (queue, done) = (self.queue.clone(), self.done.clone());
        thread::spawn(move || {
            let mut request = request;
            loop {
                let checked = Self::run(&build, &root, &request);
                let mut queue = queue.lock().unwrap_or_else(|e| e.into_inner());
                match queue.next.take() {
                    Some(next) => request = next,
                    None => {
                        queue.running = false;
                        // Sent under the lock so a later check's result never
                        // overtakes this one.
                        let _ = done.send(checked);
                        return;
                    }
                }
            }
        });
    }

    fn run(build: &Build, root: &Path, request: &CheckRequest) -> Checked {
        let started = Instant::now();
        let checked = match build.check(&request.buffers) {
            Ok((report, labels)) => {
                let failed = report
                    .diagnostics()
                    .iter()
                    .any(|d| d.severity == Severity::Error);
                Checked {
                    diagnostics: RheoDiagnostics::new(root, request).convert(&report),
                    labels: (!failed).then_some(labels),
                }
            }
            Err(err) => {
                warn!(%err, "rheo could not check the project");
                let diagnostic = RheoDiagnostics::lsp(1, err.to_string(), RheoDiagnostics::TOP);
                Checked {
                    diagnostics: BTreeMap::from([(request.trigger.clone(), vec![diagnostic])]),
                    labels: None,
                }
            }
        };
        let count: usize = checked.diagnostics.values().map(Vec::len).sum();
        info!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            "checked the project, finding {count} problems"
        );
        checked
    }
}

/// Converts a [`DiagnosticReport`] to LSP diagnostics by URI.
struct RheoDiagnostics<'a> {
    root: &'a Path,
    request: &'a CheckRequest,
}

impl<'a> RheoDiagnostics<'a> {
    /// The zero-width range at the start of a file.
    const TOP: (u32, u32, u32, u32) = (0, 0, 0, 0);

    fn new(root: &'a Path, request: &'a CheckRequest) -> Self {
        Self { root, request }
    }

    /// Every diagnostic placed on its own file, or on the triggering document
    /// at line 0 when it has no span or its file is not one an author edits.
    fn convert(&self, report: &DiagnosticReport) -> ByUri {
        let mut by_uri = ByUri::new();
        for diagnostic in report.diagnostics() {
            let mut message = diagnostic.message.clone();
            for hint in &diagnostic.hints {
                message.push_str("\nhint: ");
                message.push_str(hint);
            }
            let severity = match diagnostic.severity {
                Severity::Error => 1,
                Severity::Warning => 2,
            };
            let span = diagnostic
                .span
                .as_ref()
                .map(|span| (&report.files()[span.file], span.range.clone()));
            let (uri, range, elsewhere) = self.locate(span);
            if let Some(name) = elsewhere {
                message = format!("{name}: {message}");
            }
            by_uri
                .entry(uri)
                .or_default()
                .push(Self::lsp(severity, message, range));
        }
        by_uri
    }

    /// The URI and range a diagnostic spanning `span` goes on, plus the name
    /// of the file it really points into when that is not where it goes.
    fn locate<'f>(
        &self,
        span: Option<(&'f SourceFile, Range<usize>)>,
    ) -> (String, (u32, u32, u32, u32), Option<&'f str>) {
        match span {
            Some((file, range)) if !file.generated && !file.name.starts_with('@') => {
                let start = Self::position(file, range.start);
                let end = Self::position(file, range.end);
                (self.uri(&file.name), (start.0, start.1, end.0, end.1), None)
            }
            Some((file, _)) => (self.request.trigger.clone(), Self::TOP, Some(&file.name)),
            None => (self.request.trigger.clone(), Self::TOP, None),
        }
    }

    /// The URI of `name`, a project-relative path: the editor's own when the
    /// file is open.
    fn uri(&self, name: &str) -> String {
        let path = self.root.join(name);
        self.request
            .uris
            .get(&path)
            .cloned()
            .unwrap_or_else(|| format!("file://{}", path.display()))
    }

    /// The line and UTF-16 column of byte `offset` in `file`.
    fn position(file: &SourceFile, offset: usize) -> (u32, u32) {
        let text = &file.text[..offset.min(file.text.len())];
        let line_start = text.rfind('\n').map_or(0, |at| at + 1);
        let line = text.matches('\n').count() as u32;
        let column = text[line_start..].encode_utf16().count() as u32;
        (line, column)
    }

    fn lsp(severity: u8, message: String, (l0, c0, l1, c1): (u32, u32, u32, u32)) -> Value {
        json!({
            "range": {"start": {"line": l0, "character": c0}, "end": {"line": l1, "character": c1}},
            "severity": severity,
            "source": "rheo",
            "message": message,
        })
    }
}

/// The latest diagnostics from tinymist and from rheo per URI, and the labels
/// of rheo's latest successful compile.
#[derive(Default)]
pub struct ProjectView {
    page: HashMap<String, Vec<Value>>,
    rheo: ByUri,
    labels: Arc<LabelIndex>,
}

impl ProjectView {
    /// Records tinymist's `textDocument/publishDiagnostics` and gives it back
    /// carrying the union with rheo's.
    pub fn page_published(&mut self, mut message: Value) -> Value {
        let Some(uri) = message.pointer("/params/uri").and_then(Value::as_str) else {
            return message;
        };
        let uri = uri.to_string();
        let found = message
            .pointer("/params/diagnostics")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        self.page.insert(uri.clone(), found);
        message["params"]["diagnostics"] = json!(self.union(&uri));
        message
    }

    /// Records a check and gives a `publishDiagnostics` for every URI either
    /// it or the previous check found problems in.
    pub fn checked(&mut self, checked: Checked) -> Vec<Value> {
        if let Some(labels) = checked.labels {
            self.labels = Arc::new(labels);
        }
        let previous = std::mem::replace(&mut self.rheo, checked.diagnostics);
        let uris: BTreeSet<String> = previous
            .into_keys()
            .chain(self.rheo.keys().cloned())
            .collect();
        uris.into_iter()
            .map(|uri| {
                let diagnostics = self.union(&uri);
                json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
                    "params": {"uri": uri, "diagnostics": diagnostics}})
            })
            .collect()
    }

    /// The labels of the latest check that compiled.
    #[allow(dead_code)] // Read by label completion, hover and definition.
    pub fn labels(&self) -> Arc<LabelIndex> {
        self.labels.clone()
    }

    /// tinymist's diagnostics for `uri`, then rheo's that do not repeat one
    /// of them (same range and message).
    fn union(&self, uri: &str) -> Vec<Value> {
        let page = self.page.get(uri).map_or(&[][..], Vec::as_slice);
        let rheo = self.rheo.get(uri).map_or(&[][..], Vec::as_slice);
        let repeats = |d: &Value| {
            page.iter()
                .any(|p| p["range"] == d["range"] && p["message"] == d["message"])
        };
        page.iter()
            .chain(rheo.iter().filter(|d| !repeats(d)))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    fn project(pages: &[(&str, &str)]) -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        let toml = format!(
            "version = \"{}\"\ncontent_dir = \"content\"\n",
            env!("CARGO_PKG_VERSION")
        );
        std::fs::write(tmp.path().join("rheo.toml"), toml).unwrap();
        std::fs::create_dir_all(tmp.path().join("content")).unwrap();
        for (rel, text) in pages {
            std::fs::write(tmp.path().join("content").join(rel), text).unwrap();
        }
        tmp
    }

    fn request(root: &Path, buffers: &[(&str, &str)]) -> CheckRequest {
        let path = |rel: &str| root.join("content").join(rel);
        CheckRequest {
            buffers: buffers
                .iter()
                .map(|(rel, text)| (path(rel), text.to_string()))
                .collect(),
            uris: buffers
                .iter()
                .map(|(rel, _)| (path(rel), format!("editor:{rel}")))
                .collect(),
            trigger: "editor:trigger".into(),
        }
    }

    fn check(root: &Path, buffers: &[(&str, &str)]) -> Checked {
        let (done, results) = mpsc::channel();
        let checker = ProjectChecker::open(root, done).unwrap();
        checker.check(request(&checker.root, buffers));
        results.recv_timeout(Duration::from_secs(60)).unwrap()
    }

    #[test]
    fn a_broken_buffer_is_reported_on_its_own_uri_in_utf16_columns() {
        let tmp = project(&[("a.typ", "= A\n"), ("b.typ", "= B\n")]);
        let checked = check(tmp.path(), &[("b.typ", "= B\né #nope\n")]);
        let diagnostics = &checked.diagnostics["editor:b.typ"];
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let d = &diagnostics[0];
        assert_eq!(d["source"], "rheo");
        assert_eq!(d["severity"], 1);
        assert!(d["message"].as_str().unwrap().contains("nope"), "{d}");
        assert_eq!(d["range"]["start"], json!({"line": 1, "character": 3}));
        assert!(checked.labels.is_none());
    }

    #[test]
    fn a_clean_project_has_no_diagnostics_and_keeps_its_labels() {
        let tmp = project(&[("a.typ", "= A <top>\n")]);
        let checked = check(tmp.path(), &[]);
        assert!(checked.diagnostics.is_empty());
        assert!(checked.labels.is_some());
    }

    #[test]
    fn package_generated_and_spanless_diagnostics_go_on_the_trigger() {
        let request = CheckRequest {
            buffers: Buffers::default(),
            uris: HashMap::new(),
            trigger: "file:///p/content/t.typ".into(),
        };
        let rheo = RheoDiagnostics::new(Path::new("/p"), &request);
        let file = |name: &str, generated| SourceFile {
            name: name.into(),
            text: "a\nb".into(),
            generated,
        };
        let (own, package, generated) = (
            file("content/a.typ", false),
            file("@rheo/x:1.0.0/lib.typ", false),
            file("content/a.typ", true),
        );
        assert_eq!(
            rheo.locate(Some((&own, 1..3))),
            ("file:///p/content/a.typ".into(), (0, 1, 1, 1), None)
        );
        let top = (request.trigger.clone(), RheoDiagnostics::TOP);
        let (uri, range, name) = rheo.locate(Some((&package, 1..3)));
        assert_eq!(
            ((uri, range), name),
            (top.clone(), Some("@rheo/x:1.0.0/lib.typ"))
        );
        let (uri, range, name) = rheo.locate(Some((&generated, 0..1)));
        assert_eq!(((uri, range), name), (top.clone(), Some("content/a.typ")));
        let (uri, range, name) = rheo.locate(None);
        assert_eq!(((uri, range), name), (top, None));
        assert_eq!(RheoDiagnostics::position(&own, 99), (1, 1));
    }

    fn publish(uri: &str, diagnostics: Value) -> Value {
        json!({"method": "textDocument/publishDiagnostics",
            "params": {"uri": uri, "diagnostics": diagnostics}})
    }

    fn diagnostic(line: u32, message: &str) -> Value {
        RheoDiagnostics::lsp(1, message.into(), (line, 0, line, 1))
    }

    fn rheo(found: &[(&str, Value)]) -> Checked {
        Checked {
            diagnostics: found
                .iter()
                .map(|(uri, d)| (uri.to_string(), vec![d.clone()]))
                .collect(),
            labels: None,
        }
    }

    #[test]
    fn a_file_keeps_both_sources_and_rheo_clears_after_a_clean_check() {
        let mut view = ProjectView::default();
        let page = diagnostic(0, "tinymist");
        let out = view.page_published(publish("u", json!([page])));
        assert_eq!(out["params"]["diagnostics"], json!([page]));

        let ours = diagnostic(3, "rheo");
        let sent = view.checked(rheo(&[("u", ours.clone()), ("other", ours.clone())]));
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[1]["params"]["uri"], "u");
        assert_eq!(sent[1]["params"]["diagnostics"], json!([page, ours]));

        let again = diagnostic(1, "tinymist again");
        let out = view.page_published(publish("u", json!([again])));
        assert_eq!(out["params"]["diagnostics"], json!([again, ours]));

        let sent = view.checked(rheo(&[]));
        assert_eq!(sent.len(), 2, "both files are republished to clear");
        assert_eq!(sent[0]["params"]["diagnostics"], json!([]));
        assert_eq!(sent[1]["params"]["diagnostics"], json!([again]));
        assert!(view.checked(rheo(&[])).is_empty());
    }

    #[test]
    fn a_rheo_diagnostic_repeating_tinymist_is_dropped() {
        let mut view = ProjectView::default();
        let page = diagnostic(2, "same");
        view.page_published(publish("u", json!([page])));
        let sent = view.checked(rheo(&[("u", diagnostic(2, "same"))]));
        assert_eq!(sent[0]["params"]["diagnostics"], json!([page]));
    }

    #[test]
    fn labels_survive_a_failed_check() {
        let mut view = ProjectView::default();
        let before = view.labels();
        view.checked(Checked {
            diagnostics: ByUri::new(),
            labels: Some(LabelIndex::default()),
        });
        let replaced = view.labels();
        assert!(!Arc::ptr_eq(&before, &replaced));
        view.checked(rheo(&[]));
        assert!(Arc::ptr_eq(&replaced, &view.labels()));
    }
}
