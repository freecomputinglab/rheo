//! rheo's own project-wide check, run beside tinymist's per-page diagnostics,
//! and the merge of both into the one list per file LSP publishes.
//!
//! LSP replaces a file's whole diagnostic list on every publish, so the two
//! sources cannot be forwarded separately: each would erase the other.

use super::proxy::ReferenceIndex;
use super::uri::FileUri;
use rheo_core::diagnostics::report::{Diagnostic, DiagnosticReport, Severity, SourceFile};
use rheo_core::label_cache::CacheKey;
use rheo_core::labels::LabelIndex;
use rheo_core::{Buffers, Build, CheckSession};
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

impl Checked {
    /// The results a live `rheo watch` wrote, standing in for a check.
    pub(crate) fn from_watch(diagnostics: ByUri, labels: Option<LabelIndex>) -> Self {
        Self {
            diagnostics,
            labels,
        }
    }
}

/// One prepared project build, checked on a worker thread. A request made
/// while a check runs replaces any already waiting, and the running check's
/// now-stale result is discarded; results go to `done`. Each check
/// recompiles only what changed since the one before, which `session` keeps.
pub struct ProjectChecker {
    build: Arc<Build>,
    root: PathBuf,
    session: Arc<Mutex<CheckSession>>,
    queue: Arc<Mutex<Queue>>,
    done: Sender<Checked>,
}

#[derive(Default)]
struct Queue {
    running: bool,
    next: Option<CheckRequest>,
}

impl ProjectChecker {
    /// Checks the project `build` was prepared for.
    pub fn open(build: Arc<Build>, done: Sender<Checked>) -> Self {
        Self {
            root: build.project().root.clone(),
            build,
            session: Arc::default(),
            queue: Arc::default(),
            done,
        }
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
        let session = self.session.clone();
        thread::spawn(move || {
            let mut request = request;
            loop {
                // A panicking check must still clear `running`, or no later
                // check would ever start.
                let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut session = session.lock().unwrap_or_else(|e| e.into_inner());
                    Self::run(&build, &root, &mut session, &request)
                }))
                .unwrap_or_else(|_| {
                    // Whatever state the panic left is not one to narrow from.
                    *session.lock().unwrap_or_else(|e| e.into_inner()) = CheckSession::default();
                    Self::panicked(&request)
                });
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

    fn panicked(request: &CheckRequest) -> Checked {
        warn!("rheo's project check panicked");
        let diagnostic = RheoDiagnostics::lsp(
            1,
            "rheo's project check failed".into(),
            RheoDiagnostics::TOP,
        );
        Checked {
            diagnostics: BTreeMap::from([(request.trigger.clone(), vec![diagnostic])]),
            labels: None,
        }
    }

    fn run(
        build: &Build,
        root: &Path,
        session: &mut CheckSession,
        request: &CheckRequest,
    ) -> Checked {
        let started = Instant::now();
        let checked = match build.check_in(session, &request.buffers) {
            Ok((report, labels)) => {
                let failed = report
                    .diagnostics()
                    .iter()
                    .any(|d| d.severity == Severity::Error);
                if !failed {
                    persist_labels(build, &labels, &request.buffers);
                }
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
        // Bounds the process's memory as it does `rheo watch`'s: see `evict_compile_cache`.
        rheo_core::evict_compile_cache(build.project().config.watch_cache_size());
        let count: usize = checked.diagnostics.values().map(Vec::len).sum();
        info!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            path = ?session.last(),
            "checked the project, finding {count} problems"
        );
        checked
    }
}

/// Writes the accepted `labels` for the next session's seed; a failure only warns.
fn persist_labels(build: &Build, labels: &LabelIndex, buffers: &Buffers) {
    let Some(key) = CacheKey::for_project(build.project(), buffers) else {
        return;
    };
    if let Err(err) = key.write(labels, buffers) {
        warn!(path = %key.path().display(), %err, "could not persist the label index");
    }
}

/// `report` as LSP diagnostics by `file://` URI, for a watch with no editor:
/// a diagnostic without a position lands on `<root>/rheo.toml`.
pub(crate) fn lsp_diagnostics_by_uri(
    root: &Path,
    report: &DiagnosticReport,
) -> BTreeMap<String, Vec<Value>> {
    let request = CheckRequest {
        buffers: Buffers::default(),
        uris: HashMap::new(),
        trigger: FileUri::from_path(&root.join("rheo.toml")),
    };
    RheoDiagnostics::new(root, &request).convert(report)
}

/// A text whose byte offsets are read as LSP positions.
pub struct Utf16Text<'a>(pub &'a str);

impl Utf16Text<'_> {
    /// The line and UTF-16 column of byte `offset`, clamped to the text and
    /// floored to a character boundary.
    pub fn position(&self, offset: usize) -> (u32, u32) {
        let mut offset = offset.min(self.0.len());
        while !self.0.is_char_boundary(offset) {
            offset -= 1;
        }
        let text = &self.0[..offset];
        let line_start = text.rfind('\n').map_or(0, |at| at + 1);
        let line = text.matches('\n').count() as u32;
        let column = text[line_start..].encode_utf16().count() as u32;
        (line, column)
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
            let own = diagnostic
                .span
                .as_ref()
                .map(|span| (&report.files()[span.file], span.range.clone()));
            let (uri, range, elsewhere) = match self.authored(report, diagnostic) {
                Some(call_site) => {
                    let (uri, range, _) = self.locate(Some(call_site));
                    (uri, range, own.as_ref().map(|(file, _)| file.name.as_str()))
                }
                None => self.locate(own),
            };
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

    /// Where the author wrote the code behind a diagnostic whose own span is
    /// not in their file: the trace point in the triggering document if the
    /// trace passes through it, else the innermost authored one. `None` when
    /// the span is already authored, or no trace point is.
    fn authored<'f>(
        &self,
        report: &'f DiagnosticReport,
        diagnostic: &Diagnostic,
    ) -> Option<(&'f SourceFile, Range<usize>)> {
        let is_authored = |file: &SourceFile| !file.generated && !file.name.starts_with('@');
        if let Some(span) = &diagnostic.span
            && is_authored(&report.files()[span.file])
        {
            return None;
        }
        let mut points = diagnostic.trace.iter().filter_map(|point| {
            let span = point.span.as_ref()?;
            let file = &report.files()[span.file];
            is_authored(file).then(|| (file, span.range.clone()))
        });
        let first = points.next()?;
        if self.uri(&first.0.name) == self.request.trigger {
            return Some(first);
        }
        let trigger = points.find(|(file, _)| self.uri(&file.name) == self.request.trigger);
        Some(trigger.unwrap_or(first))
    }

    /// The URI and range a diagnostic spanning `span` goes on, plus the name
    /// of the file it really points into when that is not where it goes.
    fn locate<'f>(
        &self,
        span: Option<(&'f SourceFile, Range<usize>)>,
    ) -> (String, (u32, u32, u32, u32), Option<&'f str>) {
        match span {
            Some((file, range)) if !file.generated && !file.name.starts_with('@') => {
                let text = Utf16Text(&file.text);
                let (start, end) = (text.position(range.start), text.position(range.end));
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
            .unwrap_or_else(|| FileUri::from_path(&path))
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

/// tinymist's error for a label its own compile cannot see.
struct MissingLabel<'a>(&'a str);

impl<'a> MissingLabel<'a> {
    /// The label a diagnostic says does not exist, if it says exactly that.
    fn of(diagnostic: &'a Value) -> Option<Self> {
        let name = diagnostic["message"]
            .as_str()?
            .strip_prefix("label `<")?
            .strip_suffix(">` does not exist in the document")?;
        Some(Self(name))
    }

    /// Whether the error is false: the page child sees only its own page, so
    /// before any check has indexed the project every such error is, and
    /// after one only those naming a label the project defines.
    fn is_false(&self, index: Option<&LabelIndex>) -> bool {
        index.is_none_or(|index| index.get(self.0).is_some())
    }
}

/// The latest diagnostics from tinymist and from rheo per URI, and the labels
/// of rheo's latest successful compile, absent before the first.
#[derive(Default)]
pub struct ProjectView {
    page: HashMap<String, Vec<Value>>,
    /// Diagnostics the page child placed in the prelude file, by the page
    /// that carried them: the prelude's URI, and what it found there.
    prelude: BTreeMap<String, (String, Vec<Value>)>,
    /// Prelude URIs whose list changed since it was last published.
    stale: BTreeSet<String>,
    rheo: ByUri,
    labels: Arc<LabelIndex>,
    references: Arc<ReferenceIndex>,
    indexed: bool,
    /// Whether a work-done progress for a project check is open in the editor.
    progress_open: bool,
}

impl ProjectView {
    /// Marks a check progress open; `false` when one already is.
    pub fn open_progress(&mut self) -> bool {
        !std::mem::replace(&mut self.progress_open, true)
    }

    /// Marks the check progress closed; `true` when it was open.
    pub fn take_progress(&mut self) -> bool {
        std::mem::take(&mut self.progress_open)
    }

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

    /// Records the diagnostics the page child found in the prelude file
    /// `prelude` while compiling `page`, replacing what it last found there.
    pub fn prelude_published(&mut self, page: &str, prelude: String, found: Vec<Value>) {
        let previous = self
            .prelude
            .insert(page.to_string(), (prelude.clone(), found));
        self.stale.extend(previous.map(|(uri, _)| uri));
        self.stale.insert(prelude);
    }

    /// A `publishDiagnostics` for each prelude file whose list a page's
    /// diagnostics changed.
    pub fn take_prelude_publishes(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.stale)
            .into_iter()
            .map(|uri| {
                let diagnostics = self.union(&uri);
                json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
                    "params": {"uri": uri, "diagnostics": diagnostics}})
            })
            .collect()
    }

    /// Records a check and gives a `publishDiagnostics` for every URI either
    /// it or the previous check found problems in, and every file tinymist has
    /// published for when a new index may change what its list filters.
    pub fn checked(&mut self, checked: Checked) -> Vec<Value> {
        let reindexed = checked.labels.is_some();
        if let Some(labels) = checked.labels {
            self.labels = Arc::new(labels);
            self.indexed = true;
        }
        let previous = std::mem::replace(&mut self.rheo, checked.diagnostics);
        let uris: BTreeSet<String> = previous
            .into_keys()
            .chain(self.rheo.keys().cloned())
            .chain(
                reindexed
                    .then(|| {
                        self.page
                            .keys()
                            .chain(self.prelude.values().map(|(uri, _)| uri))
                            .cloned()
                    })
                    .into_iter()
                    .flatten(),
            )
            .collect();
        uris.into_iter()
            .map(|uri| {
                let diagnostics = self.union(&uri);
                json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
                    "params": {"uri": uri, "diagnostics": diagnostics}})
            })
            .collect()
    }

    /// Fills the labels from a syntax scan, only until a check has compiled;
    /// never marks the project indexed, so the missing-label filter still
    /// waits for a real compile.
    pub fn seed(&mut self, labels: LabelIndex) {
        if !self.indexed {
            self.labels = Arc::new(labels);
        }
    }

    /// Replaces the reference index, rebuilt from a scan of every page.
    pub fn seed_references(&mut self, references: ReferenceIndex) {
        self.references = Arc::new(references);
    }

    /// Every label site in every page, as of the latest scan.
    pub fn references(&self) -> Arc<ReferenceIndex> {
        self.references.clone()
    }

    /// The labels of the latest check that compiled.
    pub fn labels(&self) -> Arc<LabelIndex> {
        self.labels.clone()
    }

    /// tinymist's diagnostics for `uri` less its false missing-label errors,
    /// plus those it found in `uri` while compiling other pages (each once),
    /// then rheo's that do not repeat one of them (same range and message).
    fn union(&self, uri: &str) -> Vec<Value> {
        let index = self.indexed.then_some(&*self.labels);
        let repeats = |list: &[Value], d: &Value| {
            list.iter()
                .any(|p| p["range"] == d["range"] && p["message"] == d["message"])
        };
        let mut page: Vec<Value> = self
            .page
            .get(uri)
            .into_iter()
            .flatten()
            .filter(|d| !MissingLabel::of(d).is_some_and(|m| m.is_false(index)))
            .cloned()
            .collect();
        for d in self
            .prelude
            .values()
            .filter(|(prelude, _)| prelude == uri)
            .flat_map(|(_, found)| found)
        {
            let false_label = MissingLabel::of(d).is_some_and(|m| m.is_false(index));
            if !false_label && !repeats(&page, d) {
                page.push(d.clone());
            }
        }
        let rheo = self.rheo.get(uri).map_or(&[][..], Vec::as_slice);
        page.iter()
            .chain(rheo.iter().filter(|d| !repeats(&page, d)))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lsp::synth::RheoProject;
    use rheo_core::diagnostics::report::{Span, TracePoint};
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
        let project = RheoProject::open(root).unwrap();
        let checker = ProjectChecker::open(project.build().clone(), done);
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
    fn a_clean_check_persists_its_label_index() {
        let tmp = project(&[("a.typ", "= A <top>\n")]);
        check(tmp.path(), &[]);
        assert!(tmp.path().join("build/.rheo-check/labels.json").is_file());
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
        assert_eq!(Utf16Text(&own.text).position(99), (1, 1));
        assert_eq!(Utf16Text("é\nb").position(1), (0, 0));
    }

    fn trace_report(trace: &[usize]) -> DiagnosticReport {
        let file = |name: &str, generated, text: &str| SourceFile {
            name: name.into(),
            text: text.into(),
            generated,
        };
        let files = vec![
            file("@rheo/x:1.0.0/lib.typ", false, "boom"),
            file("@rheo/x:1.0.0/other.typ", false, "x"),
            file("content/a.typ", false, "l0\nl1\n#call()"),
            file("main.typ", true, "gen"),
        ];
        let point = |file: usize, start: usize| TracePoint {
            message: "called".into(),
            span: Some(Span {
                file,
                range: start..start + 1,
            }),
        };
        let starts = [0, 0, 6, 0];
        DiagnosticReport::new(
            files,
            vec![Diagnostic {
                severity: Severity::Error,
                message: "bad".into(),
                hints: vec![],
                span: Some(Span {
                    file: 0,
                    range: 0..1,
                }),
                trace: trace.iter().map(|&f| point(f, starts[f])).collect(),
            }],
        )
    }

    #[test]
    fn a_package_diagnostic_lands_on_the_authors_call_site() {
        let request = CheckRequest {
            buffers: Buffers::default(),
            uris: HashMap::new(),
            trigger: "file:///p/content/t.typ".into(),
        };
        let rheo = RheoDiagnostics::new(Path::new("/p"), &request);
        let by_uri = rheo.convert(&trace_report(&[1, 2, 3]));
        let found = &by_uri["file:///p/content/a.typ"][0];
        assert_eq!(found["range"]["start"]["line"], 2);
        assert_eq!(found["message"], "@rheo/x:1.0.0/lib.typ: bad");
    }

    fn frames_report() -> DiagnosticReport {
        let file = |name: &str, generated, text: &str| SourceFile {
            name: name.into(),
            text: text.into(),
            generated,
        };
        let point = |file: usize, start: usize| TracePoint {
            message: "called".into(),
            span: Some(Span {
                file,
                range: start..start + 1,
            }),
        };
        DiagnosticReport::new(
            vec![
                file("@rheo/x:1.0.0/lib.typ", false, "boom"),
                file("content/lib.typ", false, "a\nb\nc\nd"),
                file("content/t.typ", false, "l0\nl1\n#call()"),
                file("main.typ", true, "gen"),
            ],
            vec![Diagnostic {
                severity: Severity::Error,
                message: "bad".into(),
                hints: vec![],
                span: Some(Span {
                    file: 0,
                    range: 0..1,
                }),
                trace: vec![point(1, 6), point(2, 6), point(3, 0)],
            }],
        )
    }

    #[test]
    fn a_package_diagnostic_prefers_the_triggers_frame() {
        let request = CheckRequest {
            buffers: Buffers::default(),
            uris: HashMap::new(),
            trigger: "file:///p/content/t.typ".into(),
        };
        let rheo = RheoDiagnostics::new(Path::new("/p"), &request);
        let by_uri = rheo.convert(&frames_report());
        assert_eq!(by_uri.len(), 1);
        let found = &by_uri["file:///p/content/t.typ"][0];
        assert_eq!(found["range"]["start"]["line"], 2);
    }

    #[test]
    fn a_package_diagnostic_without_the_trigger_in_its_trace_takes_the_innermost() {
        let request = CheckRequest {
            buffers: Buffers::default(),
            uris: HashMap::new(),
            trigger: "file:///p/content/other.typ".into(),
        };
        let rheo = RheoDiagnostics::new(Path::new("/p"), &request);
        let by_uri = rheo.convert(&frames_report());
        assert_eq!(by_uri.len(), 1);
        let found = &by_uri["file:///p/content/lib.typ"][0];
        assert_eq!(found["range"]["start"]["line"], 3);
    }

    #[test]
    fn a_package_diagnostic_without_an_authored_trace_stays_on_the_trigger() {
        let request = CheckRequest {
            buffers: Buffers::default(),
            uris: HashMap::new(),
            trigger: "file:///p/content/t.typ".into(),
        };
        let rheo = RheoDiagnostics::new(Path::new("/p"), &request);
        let by_uri = rheo.convert(&trace_report(&[1, 3]));
        let found = &by_uri["file:///p/content/t.typ"][0];
        assert_eq!(found["range"]["start"]["line"], 0);
        assert_eq!(found["message"], "@rheo/x:1.0.0/lib.typ: bad");
    }

    #[test]
    fn a_report_is_keyed_by_file_uri() {
        let tmp = project(&[("a.typ", "= A\n#nope\n")]);
        let build = RheoProject::open(tmp.path()).unwrap().build().clone();
        let (report, _) = build
            .check_in(&mut CheckSession::default(), &Buffers::default())
            .unwrap();
        let root = tmp.path();
        let by_uri = lsp_diagnostics_by_uri(root, &report);
        let uri = format!("file://{}", root.join("content/a.typ").display());
        assert_eq!(by_uri[&uri][0]["range"]["start"]["line"], 1, "{by_uri:?}");
    }

    #[test]
    fn an_empty_report_has_no_diagnostics() {
        let report = DiagnosticReport::default();
        assert!(lsp_diagnostics_by_uri(Path::new("/p"), &report).is_empty());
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

    fn scanned(name: &str) -> LabelIndex {
        let tmp = project(&[("a.typ", &format!("= A <{name}>\n"))]);
        LabelIndex::scanned(
            tmp.path(),
            [("content/a.typ", None)],
            &rheo_core::buffers::Buffers::default(),
        )
    }

    #[test]
    fn a_seed_fills_labels_but_the_filter_still_drops_every_missing_label() {
        let mut view = ProjectView::default();
        view.seed(scanned("top"));
        assert!(view.labels().get("top").is_some());
        let out = view.page_published(publish("u", json!([missing("top"), missing("tpo")])));
        assert_eq!(out["params"]["diagnostics"], json!([]));
    }

    #[test]
    fn a_seed_after_a_check_is_ignored() {
        let mut view = ProjectView::default();
        let tmp = project(&[("a.typ", "= A <real>\n")]);
        let mut checked = rheo(&[]);
        checked.labels = check(tmp.path(), &[]).labels;
        view.checked(checked);
        view.seed(scanned("top"));
        assert!(view.labels().get("real").is_some());
        assert!(view.labels().get("top").is_none());
    }

    fn missing(name: &str) -> Value {
        diagnostic(
            0,
            &format!("label `<{name}>` does not exist in the document"),
        )
    }

    #[test]
    fn only_the_exact_missing_label_message_is_a_candidate() {
        let name = |d: Value| MissingLabel::of(&d).map(|m| m.0.to_string());
        assert_eq!(
            name(missing("chapters:intro")),
            Some("chapters:intro".into())
        );
        assert_eq!(name(diagnostic(0, "label `<a>` does not exist")), None);
        assert_eq!(
            name(diagnostic(0, "element does not exist in the document")),
            None
        );
        assert_eq!(
            name(diagnostic(0, "label <a> does not exist in the document")),
            None
        );
    }

    #[test]
    fn missing_label_errors_drop_without_an_index_and_for_indexed_labels_only() {
        let tmp = project(&[("a.typ", "= A <top>\n")]);
        let indexed = check(tmp.path(), &[]).labels.unwrap();
        let known = missing("top");
        let typo = missing("tpo");
        let other = diagnostic(0, "unknown variable: x");
        let rule = |d: &Value, index| MissingLabel::of(d).is_some_and(|m| m.is_false(index));
        assert!(rule(&known, None) && rule(&typo, None));
        assert!(rule(&known, Some(&indexed)));
        assert!(!rule(&typo, Some(&indexed)));
        assert!(!rule(&other, None));
    }

    #[test]
    fn the_view_filters_tinymist_only_and_reconsiders_when_the_index_arrives() {
        let tmp = project(&[("a.typ", "= A <top>\n")]);
        let (known, typo) = (missing("top"), missing("tpo"));
        let ours = missing("top");
        let mut view = ProjectView::default();
        let out = view.page_published(publish("u", json!([known, typo])));
        assert_eq!(out["params"]["diagnostics"], json!([]));

        let mut indexed = rheo(&[("u", ours.clone())]);
        indexed.labels = check(tmp.path(), &[]).labels;
        let sent = view.checked(indexed);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["params"]["diagnostics"], json!([typo, ours]));
    }
}
