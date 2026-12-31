//! JSON-RPC transport between the editor and a `tinymist` subprocess.
//!
//! Known limitation: the project's `[inputs]` reach tinymist once, in its `initialize`, so an edit to `rheo.toml`'s `[inputs]` needs a restart.

mod completion;
mod cursor;
mod definition;
mod documents;
mod labels;
mod positions;
mod references;
mod reload;
mod semantic_tokens;
mod symbols;

use super::diagnostics::{CheckRequest, Checked, ProjectChecker, ProjectView};
use super::follow;
use super::framing::{Frame, Framing};
use super::root::ProjectRoot;
use super::synth::RheoProject;
use super::tinymist::TinymistBinary;
use crate::lsp::uri::FileUri;
use completion::LabelCompletion;
use definition::LabelQuery;
use documents::OpenDocuments;
use positions::Translated;
pub use references::ReferenceIndex;
use references::ReferencesQuery;
use reload::WatchedChanges;
use rheo_core::buffers::Buffers;
use rheo_core::check_files;
use rheo_core::label_cache::CacheKey;
use rheo_core::labels::LabelIndex;
use rheo_core::parser::LabelSites;
use rheo_core::{Result, RheoError};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};
use typst::syntax::Source;

/// Failure policy: fail open to passthrough, never closed to silence. A
/// project that cannot open proxies bare for the session with one
/// `window/showMessage` warning; a page that cannot be synthesized is
/// forwarded as the author wrote it, for that URI alone and without a popup;
/// a body that is not JSON is forwarded byte for byte; the page child
/// exiting ends the proxy so the editor restarts it. Nothing retries, and no
/// pump path panics.
///
/// Supervises the `tinymist` child that compiles the page being edited
/// (`docs/lsp/diagnostics-source.md`). The editor side stays single — one
/// stdin read, one stdout written.
pub struct TinymistProxy {
    page: TinymistChild,
    session: EditorSession,
}

impl TinymistProxy {
    /// Spawns the child. The project is the one `initialize` names, or
    /// `fallback_root` when it names none.
    pub fn spawn(fallback_root: Option<&Path>) -> Result<Self> {
        Ok(Self {
            page: TinymistChild::spawn()?,
            session: EditorSession::new(fallback_root),
        })
    }

    /// Runs the proxy on this process's own stdio until the child exits.
    pub fn run(self) -> Result<()> {
        self.run_on(io::stdin(), io::stdout(), io::stderr())
    }

    /// Pumps `editor_in` to the child, its stdout to `editor_out` and its
    /// stderr to `editor_err`, until it exits; then joins every thread.
    fn run_on<I, O, E>(self, mut editor_in: I, editor_out: O, editor_err: E) -> Result<()>
    where
        I: Read + Send + 'static,
        O: Write + Send + 'static,
        E: Write + Send + 'static,
    {
        let Self { page, mut session } = self;
        let editor_out = Shared::new(editor_out);
        let editor_err = Shared::new(editor_err);
        let checked = session.checked.take();
        let view = session.view.clone();
        let session = Shared::new(session);
        let (page, page_input) = page.start(&editor_out, &editor_err, &session);
        if let Some(checked) = checked {
            Self::publish_checks(checked, view, editor_out.clone());
        }

        // The session outlives the pump so its project's support files are
        // removed only once the child is waited on.
        let editor_session = session.clone();
        let answers = editor_out.clone();
        let stdin_pump = thread::spawn(move || -> io::Result<()> {
            while let Some(frame) = next_frame(&mut editor_in, "editor")? {
                let Frame::Message(message) = frame else {
                    let Frame::Raw(body) = frame else { continue };
                    page_input.send_raw(&body)?;
                    continue;
                };
                if EditorSession::is_watch_registration_response(&message)
                    || EditorSession::is_progress_create_response(&message)
                {
                    continue;
                }
                if message.get("method").and_then(Value::as_str) == Some("initialize") {
                    let notice = editor_session.lock().initialize(message.get("params"))?;
                    if let Some(notice) = notice {
                        answers.send(&notice)?;
                    }
                }
                let answer = editor_session.lock().answer(&message);
                if let Some(answer) = answer {
                    answers.send(&answer)?;
                    continue;
                }
                // Before the check is requested, so its end cannot beat the begin.
                let begin = editor_session.lock().progress_begin(&message);
                if let Some(begin) = begin {
                    answers.send(&begin)?;
                }
                let (rewritten, stranded) = {
                    let mut session = editor_session.lock();
                    let rewritten = session.page_message(&message);
                    (rewritten, session.take_outbox())
                };
                for end in &stranded {
                    answers.send(end)?;
                }
                page_input.send_editor(rewritten.as_ref().unwrap_or(&message))?;
                let registration = editor_session.lock().watch_registration(&message);
                if let Some(registration) = registration {
                    answers.send(&registration)?;
                }
                let create = editor_session.lock().progress_create(&message);
                if let Some(create) = create {
                    answers.send(&create)?;
                }
                let resent = {
                    let mut session = editor_session.lock();
                    let mut resent = session.resend_after_prelude();
                    resent.extend(session.reload_on_watched_files(&message));
                    resent.extend(session.reload_on_unknown_page(&message));
                    resent
                };
                for message in &resent {
                    page_input.send(message)?;
                }
                let stranded = editor_session.lock().take_outbox();
                for end in &stranded {
                    answers.send(end)?;
                }
            }
            Ok(())
        });

        let page_done = page.finish();
        // The editor closes its stdin after `exit`; if the child died on its
        // own the pump may sit on a read that never ends, so give it a moment
        // and go on without it rather than hang the shutdown.
        let grace = Instant::now() + Duration::from_millis(500);
        while !stdin_pump.is_finished() && Instant::now() < grace {
            thread::sleep(Duration::from_millis(10));
        }
        // Dropping the project removes its support files even if the pump
        // still holds the session.
        session.lock().project = None;
        let pumped = if stdin_pump.is_finished() {
            stdin_pump
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("the editor pump panicked")))
        } else {
            warn!("tinymist exited before the editor closed its input; shutting down");
            Ok(())
        };
        drop(session);
        let pumped = pumped.map_err(|err| RheoError::io(err, "proxying LSP traffic"));
        page_done?;
        pumped
    }

    /// Publishes each finished project check to the editor, merged with the
    /// page child's diagnostics; ends once every checker is gone.
    fn publish_checks<O: Write + Send + 'static>(
        checked: Receiver<Checked>,
        view: Shared<ProjectView>,
        editor_out: Shared<O>,
    ) {
        thread::spawn(move || {
            for checked in checked {
                let mut view = view.lock();
                for message in view.checked(checked) {
                    if editor_out.send(&message).is_err() {
                        return;
                    }
                }
                if view.take_progress() && editor_out.send(&EditorSession::progress_end()).is_err()
                {
                    return;
                }
            }
        });
    }
}

/// What the proxy knows of the editor's session: the project its
/// `initialize` named, the pages open in it, the document each pending
/// request to the page child is about, and rheo's own view of the project.
struct EditorSession {
    fallback_root: Option<PathBuf>,
    /// Opened on `initialize`; removes the support files it wrote when dropped.
    project: Option<Box<RheoProject>>,
    documents: OpenDocuments,
    /// `params.textDocument.uri` of each pending editor request, keyed by its
    /// serialized id: a response names no document of its own.
    requests: HashMap<String, String>,
    /// Pending semantic-token requests, by serialized id: `true` for `full/delta`.
    semantic_tokens: HashMap<String, bool>,
    /// The serialized id of the editor's `initialize` request.
    initialize_id: Option<String>,
    /// Checks the project on open and save; opened with `project`.
    checker: Option<ProjectChecker>,
    /// Whether the editor accepts `workspace/didChangeWatchedFiles`
    /// registrations.
    dynamic_watch: bool,
    /// Whether the editor accepts `window/workDoneProgress/create`.
    work_done_progress: bool,
    done: Sender<Checked>,
    /// Content-relative paths that stayed off the spine after a reload (an
    /// excluded file, say), so saving them does not reload again. Cleared on
    /// every reload.
    not_pages: HashSet<String>,
    /// Messages for the editor produced while handling a message, drained by the pump.
    outbox: Vec<Value>,
    /// Whether a live `rheo watch` is supplying the project's checks; kept
    /// current by the follower thread. While true the session runs no checks
    /// of its own, so rheo's diagnostics reflect saved files only.
    watch_live: Arc<AtomicBool>,
    /// Taken by the proxy to publish finished checks.
    checked: Option<Receiver<Checked>>,
    /// Locked after the session, never before it.
    view: Shared<ProjectView>,
}

impl EditorSession {
    fn new(fallback_root: Option<&Path>) -> Self {
        let (done, checked) = mpsc::channel();
        Self {
            fallback_root: fallback_root.map(Path::to_path_buf),
            project: None,
            documents: OpenDocuments::default(),
            requests: HashMap::new(),
            semantic_tokens: HashMap::new(),
            initialize_id: None,
            checker: None,
            dynamic_watch: false,
            work_done_progress: false,
            done,
            not_pages: HashSet::new(),
            outbox: Vec::new(),
            watch_live: Arc::new(AtomicBool::new(false)),
            checked: Some(checked),
            view: Shared::new(ProjectView::default()),
        }
    }

    /// Opens the rheo project at or above the workspace `params` names, or
    /// the fallback root when it names no workspace. A project that cannot
    /// open leaves the session proxying tinymist bare, never retried, and
    /// returns the one `window/showMessage` warning to tell the author.
    fn initialize(&mut self, params: Option<&Value>) -> io::Result<Option<Value>> {
        let root = match params.and_then(Self::workspace) {
            Some(workspace) => ProjectRoot::find(&workspace),
            None => self.fallback_root.clone(),
        };
        self.dynamic_watch = params
            .and_then(|p| {
                p.pointer("/capabilities/workspace/didChangeWatchedFiles/dynamicRegistration")
            })
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.work_done_progress = params
            .and_then(|p| p.pointer("/capabilities/window/workDoneProgress"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut notice = None;
        self.project = root.as_deref().and_then(|root| match RheoProject::open(root) {
            Ok(project) => Some(Box::new(project)),
            Err(err) => {
                warn!(root = %root.display(), %err, "could not open the rheo project; proxying tinymist without it");
                notice = Some(json!({"jsonrpc": "2.0", "method": "window/showMessage",
                    "params": {"type": 2, "message": format!(
                        "rheo could not open this project, so tinymist runs without it: {err}")}}));
                None
            }
        });
        self.checker = self
            .project
            .as_ref()
            .map(|project| ProjectChecker::open(project.build().clone(), self.done.clone()));
        if let Some(project) = &self.project {
            self.seed_labels(project);
        }
        self.follow_watch();
        Ok(notice)
    }

    /// Follows the current project's `rheo watch`; the previous follower
    /// exits once it sees its liveness flag is no longer shared.
    fn follow_watch(&mut self) {
        self.watch_live = Arc::new(AtomicBool::new(false));
        let Some(project) = &self.project else {
            return;
        };
        if let Some(dir) = check_files::check_dir(project.build().project()) {
            follow::spawn(
                dir,
                project.build().clone(),
                self.watch_live.clone(),
                self.done.clone(),
            );
        }
    }

    /// Fills the view's labels from a syntax scan of every page on a spawned
    /// thread, so completion has labels before the first check lands. Preparing
    /// the session and parsing the pages is too slow for the pump on a large project.
    fn seed_labels(&self, project: &RheoProject) {
        let root = project.root();
        let vertebrae = project.vertebrae();
        let buffers: Buffers = self
            .documents
            .texts()
            .map(|(path, _, text)| (path, text.to_string()))
            .collect();
        let view = self.view.clone();
        let cache = CacheKey::for_project(project.build().project(), &buffers);
        thread::spawn(move || {
            let started = Instant::now();
            let labels = LabelIndex::scanned(
                &root,
                vertebrae
                    .iter()
                    .map(|(page, handle)| (page.as_str(), handle.as_ref())),
                &buffers,
            );
            let labels = match &cache {
                Some(cache) => cache.merge(labels, &buffers),
                None => labels,
            };
            debug!(
                elapsed_ms = started.elapsed().as_millis() as u64,
                "scanned the project's labels"
            );
            view.lock().seed(labels);
            let references = ReferenceIndex::scan(
                &root,
                vertebrae.iter().map(|(page, _)| page.as_str()),
                &buffers,
            );
            view.lock().seed_references(references);
        });
    }

    /// Checks the project with the open pages' author texts when `message`
    /// opens or saves `uri`.
    fn check_on_open_or_save(&mut self, message: &Value, uri: Option<&str>) {
        let method = message.get("method").and_then(Value::as_str);
        if let (Some(uri), Some("textDocument/didOpen" | "textDocument/didSave")) = (uri, method) {
            self.check_open_pages(uri);
        }
    }

    /// Checks the project with the open pages' author texts; `trigger` is the
    /// document whose event asked.
    fn check_open_pages(&mut self, trigger: &str) {
        let Some(checker) = &self.checker else {
            return;
        };
        if self.watch_live.load(Ordering::SeqCst) {
            if self.view.lock().take_progress() {
                self.outbox.push(Self::progress_end());
            }
            return;
        }
        let texts: Vec<_> = self.documents.texts().collect();
        checker.check(CheckRequest {
            buffers: texts
                .iter()
                .map(|(path, _, text)| (path.clone(), text.to_string()))
                .collect(),
            uris: texts
                .iter()
                .map(|(path, uri, _)| (path.clone(), uri.to_string()))
                .collect(),
            trigger: trigger.to_string(),
        });
    }

    /// The id of the proxy's own `client/registerCapability` request.
    const WATCH_REGISTRATION_ID: &'static str = "rheo-watch-pages";

    /// The request registering for page and manifest changes, to send the
    /// editor once it is `initialized`; `None` when it cannot register, in
    /// which case the notification is still handled if it sends one.
    fn watch_registration(&self, message: &Value) -> Option<Value> {
        if !self.dynamic_watch
            || self.project.is_none()
            || message.get("method").and_then(Value::as_str) != Some("initialized")
        {
            return None;
        }
        Some(json!({"jsonrpc": "2.0", "id": Self::WATCH_REGISTRATION_ID,
            "method": "client/registerCapability", "params": {"registrations": [{
                "id": Self::WATCH_REGISTRATION_ID,
                "method": "workspace/didChangeWatchedFiles",
                "registerOptions": {"watchers": [
                    {"globPattern": "**/*.typ"}, {"globPattern": "**/rheo.toml"}]}}]}}))
    }

    /// Whether `message` answers [`Self::watch_registration`]'s request, which
    /// the page child never sent and must not see.
    fn is_watch_registration_response(message: &Value) -> bool {
        message.get("method").is_none()
            && message.get("id") == Some(&json!(Self::WATCH_REGISTRATION_ID))
    }

    /// The id of the proxy's own `window/workDoneProgress/create` request.
    const PROGRESS_CREATE_ID: &'static str = "rheo-progress-create";
    /// The token of the progress reporting a project check.
    const PROGRESS_TOKEN: &'static str = "rheo-check";

    /// The request creating the check progress, to send the editor once it is
    /// `initialized`; `None` when it does not support work-done progress.
    fn progress_create(&self, message: &Value) -> Option<Value> {
        if !self.work_done_progress
            || self.project.is_none()
            || message.get("method").and_then(Value::as_str) != Some("initialized")
        {
            return None;
        }
        Some(json!({"jsonrpc": "2.0", "id": Self::PROGRESS_CREATE_ID,
            "method": "window/workDoneProgress/create",
            "params": {"token": Self::PROGRESS_TOKEN}}))
    }

    /// Whether `message` answers [`Self::progress_create`]'s request, which
    /// the page child never sent and must not see.
    fn is_progress_create_response(message: &Value) -> bool {
        message.get("method").is_none()
            && message.get("id") == Some(&json!(Self::PROGRESS_CREATE_ID))
    }

    /// The `$/progress` end closing the check progress.
    fn progress_end() -> Value {
        json!({"jsonrpc": "2.0", "method": "$/progress",
            "params": {"token": Self::PROGRESS_TOKEN, "value": {"kind": "end"}}})
    }

    /// The editor-bound messages queued since the last call.
    fn take_outbox(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.outbox)
    }

    /// The `$/progress` begin to send the editor when `message` makes the
    /// session request a check and no progress is open; marks one open.
    fn progress_begin(&self, message: &Value) -> Option<Value> {
        let method = message.get("method").and_then(Value::as_str);
        let uri = message.pointer("/params/textDocument/uri");
        if !self.work_done_progress
            || self.checker.is_none()
            || self.watch_live.load(Ordering::SeqCst)
            || uri.is_none()
            || !matches!(
                method,
                Some("textDocument/didOpen" | "textDocument/didSave")
            )
            || !self.view.lock().open_progress()
        {
            return None;
        }
        Some(json!({"jsonrpc": "2.0", "method": "$/progress",
            "params": {"token": Self::PROGRESS_TOKEN, "value": {
                "kind": "begin", "title": "rheo", "message": "checking the project"}}}))
    }

    /// The `didChange` messages that re-send every open page to the page child
    /// when `message` is a watched-files change that alters the spine.
    fn reload_on_watched_files(&mut self, message: &Value) -> Vec<Value> {
        let (Some(project), Some(params)) = (self.project.as_deref_mut(), message.get("params"))
        else {
            return Vec::new();
        };
        let changes = WatchedChanges::new(params);
        if message.get("method").and_then(Value::as_str) != Some("workspace/didChangeWatchedFiles")
            || !changes.requires_reload(&project.root(), &project.content_dir())
        {
            return Vec::new();
        }
        let keep_same_spine = !changes.touches_manifest(&project.root());
        self.reload_project(keep_same_spine)
    }

    /// Saving or opening a `.typ` file that is on disk under the content
    /// directory but not on the spine is treated as the editor reporting it
    /// created, for editors that refuse the watched-files registration.
    fn reload_on_unknown_page(&mut self, message: &Value) -> Vec<Value> {
        if !matches!(
            message.get("method").and_then(Value::as_str),
            Some("textDocument/didSave" | "textDocument/didOpen")
        ) {
            return Vec::new();
        }
        let Some(project) = self.project.as_deref() else {
            return Vec::new();
        };
        let Some(rel) = message
            .pointer("/params/textDocument/uri")
            .and_then(Value::as_str)
            .and_then(|uri| OpenDocuments::content_rel_path(project, uri))
        else {
            return Vec::new();
        };
        if project.has_page(&rel)
            || project.prelude_rel() == Some(rel.as_str())
            || self.not_pages.contains(&rel)
            || !project.page_path(&rel).is_file()
        {
            return Vec::new();
        }
        let resent = self.reload_project(false);
        if self
            .project
            .as_deref()
            .is_some_and(|project| !project.has_page(&rel))
        {
            self.not_pages.insert(rel);
        }
        resent
    }

    /// Reloads the project and returns the `didChange` messages re-sending
    /// every open page. With `keep_same_spine`, a reload whose pages match the
    /// current ones is dropped, keeping the checker's session to narrow from:
    /// an editor saving by rename-and-replace reports every save as a page
    /// deleted and created.
    fn reload_project(&mut self, keep_same_spine: bool) -> Vec<Value> {
        let Some(project) = self.project.as_deref_mut() else {
            return Vec::new();
        };
        match project.reloaded() {
            Ok(new) if keep_same_spine && new.vertebrae() == project.vertebrae() => {
                debug!("the watched-files change left the spine as it was");
                Vec::new()
            }
            Ok(new) => {
                self.not_pages.clear();
                info!("reloaded the rheo project after its pages changed");
                let new = Box::new(new);
                self.checker = Some(ProjectChecker::open(new.build().clone(), self.done.clone()));
                self.seed_labels(&new);
                let resent = self.documents.resend(&new);
                self.project = Some(new);
                self.follow_watch();
                let trigger = self
                    .documents
                    .texts()
                    .next()
                    .map(|(_, uri, _)| uri.to_string());
                if let Some(uri) = trigger {
                    self.check_open_pages(&uri);
                }
                resent
            }
            Err(err) => {
                warn!(%err, "could not reload the rheo project; keeping the previous one");
                Vec::new()
            }
        }
    }

    /// The `didChange` messages that re-send every open page when the prelude
    /// file was just opened, changed or closed, since pages carry its text.
    fn resend_after_prelude(&mut self) -> Vec<Value> {
        match self.project.as_deref() {
            Some(project) => self.documents.resend_after_prelude(project),
            None => Vec::new(),
        }
    }

    /// The workspace an `initialize` names: `rootUri`, else `rootPath`, else
    /// the first workspace folder.
    fn workspace(params: &Value) -> Option<PathBuf> {
        let uri = |key| params.pointer(key).and_then(Value::as_str);
        uri("/rootUri")
            .and_then(FileUri::to_path)
            .or_else(|| uri("/rootPath").map(PathBuf::from))
            .or_else(|| uri("/workspaceFolders/0/uri").and_then(FileUri::to_path))
    }

    /// The message the page child gets in place of `message`, or `None` to
    /// forward it unchanged — always `None` outside a rheo project.
    fn page_message(&mut self, message: &Value) -> Option<Value> {
        let project = self.project.as_deref()?;
        if message.get("method").and_then(Value::as_str) == Some("initialize") {
            self.initialize_id = message.get("id").map(Value::to_string);
            let mut message = Self::utf16_initialize(message);
            Self::add_package_path(&mut message, &project.package_path());
            Self::add_features(&mut message);
            Self::add_inputs(&mut message, &project.build().project().config.inputs);
            return Some(message);
        }
        let uri = Self::document_uri(message);
        if let (Some(id), Some(_), Some(uri)) = (message.get("id"), message.get("method"), uri) {
            self.requests.insert(id.to_string(), uri.to_string());
            let delta = match message.get("method").and_then(Value::as_str) {
                Some("textDocument/semanticTokens/full") => Some(false),
                Some("textDocument/semanticTokens/full/delta") => Some(true),
                _ => None,
            };
            if let Some(delta) = delta {
                self.semantic_tokens.insert(id.to_string(), delta);
            }
        }
        let rewritten = self.documents.rewrite(project, message).or_else(|| {
            let mut message = message.clone();
            if let Some(params) = message.get_mut("params") {
                self.documents.to_synth(params, uri);
            }
            Some(message)
        });
        self.check_on_open_or_save(message, uri);
        rewritten
    }

    /// The proxy's own response to a definition or hover request on a label
    /// rheo's index places, which then never reaches the page child.
    fn answer(&self, message: &Value) -> Option<Value> {
        let project = self.project.as_deref()?;
        let id = message.get("id")?;
        if message.get("method").and_then(Value::as_str) == Some("workspace/symbol") {
            let query = message.pointer("/params/query").and_then(Value::as_str);
            let labels = self.view.lock().labels();
            let open: Vec<_> = self.documents.texts().collect();
            let root = &project.build().project().root;
            let result =
                symbols::workspace_symbols(&labels, query.unwrap_or_default(), root, &open);
            return Some(json!({"jsonrpc": "2.0", "id": id, "result": result}));
        }
        let text = self.documents.text(Self::document_uri(message)?)?;
        if message.get("method").and_then(Value::as_str) == Some("textDocument/completion") {
            let completion = LabelCompletion::at(text, message.pointer("/params/position")?)?;
            let indexed = self.view.lock().labels();
            let mut names: Vec<(String, Option<String>)> = indexed
                .iter()
                .map(|l| {
                    (
                        l.name.clone(),
                        l.page.as_ref().map(|p| p.as_str().to_string()),
                    )
                })
                .collect();
            let sites = LabelSites::from_source(&Source::detached(text));
            for site in sites.definitions {
                if !names.iter().any(|(n, _)| *n == site.name) {
                    names.push((site.name, None));
                }
            }
            let result = completion.reply(
                &Value::Null,
                names.iter().map(|(n, p)| (n.as_str(), p.as_deref())),
            );
            return Some(json!({"jsonrpc": "2.0", "id": id, "result": result}));
        }
        if let Some(query) = ReferencesQuery::at(message, text) {
            let (labels, index) = {
                let view = self.view.lock();
                (view.labels(), view.references())
            };
            let [name, trimmed] = query.names();
            let canonical = [name, trimmed]
                .into_iter()
                .find_map(|n| labels.resolve(n).map(|l| l.name.clone()))
                .unwrap_or_else(|| trimmed.to_string());
            let open: Vec<_> = self.documents.texts().collect();
            let root = &project.build().project().root;
            let result = query.reply(&canonical, &index, root, &open);
            return Some(json!({"jsonrpc": "2.0", "id": id, "result": result}));
        }
        let query = LabelQuery::at(message, text)?;
        let labels = self.view.lock().labels();
        let open: Vec<_> = self.documents.texts().collect();
        let root = &project.build().project().root;
        let result = query.reply(|name| labels.resolve(name)?.site.clone(), root, &open)?;
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// The message the editor gets in place of the page child's `message`,
    /// its lines moved to the author's, or `None` to drop a notification or
    /// request whose position the author did not write. A response is always
    /// kept, with a `result` it cannot map replaced by `null`.
    fn editor_message(&mut self, mut message: Value) -> Option<Value> {
        if self.project.is_none() {
            return Some(message);
        }
        if message.get("method").is_none() {
            let id = message.get("id").map(Value::to_string);
            let uri = id.as_ref().and_then(|id| self.requests.remove(id));
            let tokens = id.as_ref().and_then(|id| self.semantic_tokens.remove(id));
            let is_initialize = id.is_some() && id == self.initialize_id;
            if let Some(result) = message.get_mut("result") {
                if is_initialize {
                    // Plain `full` tells the editor never to ask for deltas,
                    // whose offsets would index the unmapped array.
                    if let Some(full) = result
                        .pointer_mut("/capabilities/semanticTokensProvider/full")
                        .filter(|full| full.is_object())
                    {
                        *full = Value::Bool(true);
                    }
                }
                match tokens {
                    Some(true) => *result = Value::Null,
                    Some(false) => self.semantic_tokens_to_author(result, uri.as_deref()),
                    None => {}
                }
                if tokens.is_some() {
                    return Some(message);
                }
                if self.documents.to_author(result, uri.as_deref()) == Translated::Unmappable {
                    *result = Value::Null;
                }
            }
            return Some(message);
        }
        let uri = Self::document_uri(&message).map(str::to_owned);
        let is_publish = message.get("method").and_then(Value::as_str)
            == Some("textDocument/publishDiagnostics");
        let Some(params) = message.get_mut("params") else {
            return Some(message);
        };
        if let Some((prelude, found)) = is_publish
            .then(|| self.documents.take_prelude_diagnostics(params))
            .flatten()
            && let Some(page) = params.get("uri").and_then(Value::as_str)
        {
            self.view.lock().prelude_published(page, prelude, found);
        }
        match self.documents.to_author(params, uri.as_deref()) {
            Translated::Kept => Some(message),
            Translated::Unmappable => {
                debug!(method = ?message.get("method"), "dropping a message positioned outside the author's text");
                None
            }
        }
    }

    /// The document a message's `params.textDocument` names.
    fn document_uri(message: &Value) -> Option<&str> {
        message.pointer("/params/textDocument/uri")?.as_str()
    }

    /// `initialize` without the editor's offered position encodings, so
    /// tinymist settles on UTF-16, the encoding rheo applies edits in.
    /// Moves `result.data` of a `semanticTokens/full` reply onto author lines.
    fn semantic_tokens_to_author(&self, result: &mut Value, uri: Option<&str>) {
        let Some(page) = uri.and_then(|uri| self.documents.page(uri)) else {
            return;
        };
        let Some(data) = result.get_mut("data") else {
            return;
        };
        let Some(tokens) = data
            .as_array()
            .and_then(|a| a.iter().map(Value::as_u64).collect::<Option<Vec<_>>>())
        else {
            return;
        };
        let moved = semantic_tokens::to_author(&tokens, |l| page.synth_line_to_author(l));
        *data = json!(moved);
    }

    /// Hands tinymist the project's package path as `--package-path`, so
    /// its imports resolve through the project's `[packages]` tables as a
    /// build's do; [`ChildInput::rewrite_initialize`] then extends the same
    /// `typstExtraArgs`. An editor's own `--package-path` is replaced.
    fn add_package_path(message: &mut Value, dir: &Path) {
        let Some(params) = message.get_mut("params").and_then(Value::as_object_mut) else {
            return;
        };
        let options = params.entry("initializationOptions").or_insert(Value::Null);
        if !options.is_object() {
            *options = json!({});
        }
        let Some(options) = options.as_object_mut() else {
            return;
        };
        let ours = [json!("--package-path"), json!(dir.to_string_lossy())];
        match options.get_mut("typstExtraArgs") {
            Some(Value::Array(theirs)) => {
                if let Some(at) = theirs.iter().position(|a| a == "--package-path") {
                    theirs.drain(at..(at + 2).min(theirs.len()));
                }
                theirs.extend(ours);
            }
            _ => {
                options.insert("typstExtraArgs".into(), Value::Array(ours.into()));
            }
        }
    }

    /// Enables Typst's `html` and `bundle` features in tinymist, as rheo's
    /// own world does, so a page whose prelude calls `html.elem(…)`
    /// evaluates. An editor's own `--features` is replaced.
    fn add_features(message: &mut Value) {
        let Some(params) = message.get_mut("params").and_then(Value::as_object_mut) else {
            return;
        };
        let options = params.entry("initializationOptions").or_insert(Value::Null);
        if !options.is_object() {
            *options = json!({});
        }
        let Some(options) = options.as_object_mut() else {
            return;
        };
        let ours = [json!("--features"), json!("html,bundle")];
        match options.get_mut("typstExtraArgs") {
            Some(Value::Array(theirs)) => {
                if let Some(at) = theirs.iter().position(|a| a == "--features") {
                    theirs.drain(at..(at + 2).min(theirs.len()));
                }
                theirs.retain(|a| !a.as_str().is_some_and(|a| a.starts_with("--features=")));
                theirs.extend(ours);
            }
            _ => {
                options.insert("typstExtraArgs".into(), Value::Array(ours.into()));
            }
        }
    }

    /// Appends one `--input KEY=VALUE` pair per entry of the project's
    /// `[inputs]`, sorted by key, to `typstExtraArgs`, so pages that read
    /// `sys.inputs` compile in tinymist as in a build.
    fn add_inputs(message: &mut Value, inputs: &HashMap<String, String>) {
        if inputs.is_empty() {
            return;
        }
        let Some(params) = message.get_mut("params").and_then(Value::as_object_mut) else {
            return;
        };
        let options = params.entry("initializationOptions").or_insert(Value::Null);
        if !options.is_object() {
            *options = json!({});
        }
        let Some(options) = options.as_object_mut() else {
            return;
        };
        let mut keys: Vec<_> = inputs.keys().collect();
        keys.sort();
        let ours = keys
            .into_iter()
            .flat_map(|k| [json!("--input"), json!(format!("{k}={}", inputs[k]))]);
        match options.get_mut("typstExtraArgs") {
            Some(Value::Array(theirs)) => theirs.extend(ours),
            _ => {
                options.insert("typstExtraArgs".into(), Value::Array(ours.collect()));
            }
        }
    }

    fn utf16_initialize(message: &Value) -> Value {
        let mut message = message.clone();
        if let Some(general) = message
            .pointer_mut("/params/capabilities/general")
            .and_then(Value::as_object_mut)
        {
            general.remove("positionEncodings");
        }
        message
    }
}

/// One spawned `tinymist lsp` subprocess and its three pipes.
struct TinymistChild {
    process: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
    stderr: ChildStderr,
}

impl TinymistChild {
    fn spawn() -> Result<Self> {
        let tinymist = TinymistBinary::resolve();
        let mut process = Command::new(tinymist.program())
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => RheoError::ProjectConfig {
                    message: tinymist.not_found(),
                },
                _ => RheoError::io(err, "spawning `tinymist lsp`"),
            })?;
        debug!(pid = process.id(), ?tinymist, "spawned tinymist");
        let pipe = || io::Error::other("tinymist spawned without a piped stdio stream");
        let io_err = |err| RheoError::io(err, "taking tinymist's pipes");
        Ok(Self {
            stdin: process.stdin.take().ok_or_else(pipe).map_err(io_err)?,
            stdout: process.stdout.take().ok_or_else(pipe).map_err(io_err)?,
            stderr: process.stderr.take().ok_or_else(pipe).map_err(io_err)?,
            process,
        })
    }

    /// Starts this child's stdout pump and stderr drain, handing back the
    /// running child and the sole owner of its stdin: once every clone of
    /// that is dropped the child sees EOF, so an editor that vanishes
    /// without `exit` still ends it.
    fn start<O, E>(
        self,
        editor_out: &Shared<O>,
        editor_err: &Shared<E>,
        session: &Shared<EditorSession>,
    ) -> (RunningChild, ChildInput)
    where
        O: Write + Send + 'static,
        E: Write + Send + 'static,
    {
        let Self {
            process,
            stdin,
            mut stdout,
            mut stderr,
        } = self;
        let out = editor_out.clone();
        let session = session.clone();
        let view = session.lock().view.clone();
        let stdout_pump = thread::spawn(move || -> io::Result<()> {
            while let Some(frame) = next_frame(&mut stdout, "tinymist")? {
                let Frame::Message(message) = frame else {
                    let Frame::Raw(body) = frame else { continue };
                    out.send_raw(&body)?;
                    continue;
                };
                let message = session.lock().editor_message(message);
                let Some(message) = message else { continue };
                if message.get("method").and_then(Value::as_str)
                    == Some("textDocument/publishDiagnostics")
                {
                    // Sent under the view's lock so a check's publish never
                    // interleaves with this one.
                    let mut view = view.lock();
                    out.send(&view.page_published(message))?;
                    for published in view.take_prelude_publishes() {
                        out.send(&published)?;
                    }
                } else {
                    out.send(&message)?;
                }
            }
            Ok(())
        });
        let mut err = editor_err.clone();
        let stderr_drain = thread::spawn(move || io::copy(&mut stderr, &mut err).map(|_| ()));
        let running = RunningChild {
            process,
            threads: [stdout_pump, stderr_drain],
        };
        let input = ChildInput {
            stdin: Arc::new(Mutex::new(stdin)),
        };
        (running, input)
    }
}

/// Reads the next frame, treating a stream that ends part-way through one as
/// a clean end: the peer died or closed mid-write, which is not a proxy error.
fn next_frame(reader: &mut impl Read, peer: &str) -> io::Result<Option<Frame>> {
    match Framing::read_frame(reader) {
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
            debug!(peer, "the stream ended mid-frame");
            Ok(None)
        }
        other => other,
    }
}

/// A child whose output threads are running.
struct RunningChild {
    process: Child,
    threads: [JoinHandle<io::Result<()>>; 2],
}

impl RunningChild {
    /// Waits for the child, then joins its output threads, which end on their
    /// own once its pipes close.
    fn finish(mut self) -> Result<()> {
        let status = self
            .process
            .wait()
            .map_err(|err| RheoError::io(err, "waiting for tinymist"))?;
        debug!(%status, "tinymist exited");
        for thread in self.threads {
            thread
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("a tinymist output thread panicked")))
                .map_err(|err| RheoError::io(err, "proxying LSP traffic"))?;
        }
        if !status.success() {
            return Err(RheoError::ProjectConfig {
                message: format!("tinymist exited with {status}"),
            });
        }
        Ok(())
    }
}

/// A child's stdin, shared between the editor pump and anything else that
/// writes to it.
#[derive(Clone)]
struct ChildInput {
    stdin: Arc<Mutex<ChildStdin>>,
}

impl ChildInput {
    /// Forwards an editor message, giving `initialize` rheo's options.
    fn send_editor(&self, message: &Value) -> io::Result<()> {
        if message.get("method").and_then(Value::as_str) == Some("initialize") {
            let mut message = message.clone();
            Self::rewrite_initialize(&mut message);
            return self.send(&message);
        }
        self.send(message)
    }

    fn send_raw(&self, body: &[u8]) -> io::Result<()> {
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        Framing::write_raw(&mut *stdin, body)
    }

    fn send(&self, message: &Value) -> io::Result<()> {
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        Framing::write_message(&mut *stdin, message)
    }

    /// Merges rheo's options into an `initialize` request's
    /// `initializationOptions`, keeping whatever the editor sent: arrays are
    /// extended, any other value is replaced. `typstExtraArgs` carries
    /// `--input rheo-version=...` so tinymist's world matches a build's.
    fn rewrite_initialize(request: &mut Value) {
        let Some(params) = request.get_mut("params").and_then(Value::as_object_mut) else {
            return;
        };
        let options = params.entry("initializationOptions").or_insert(Value::Null);
        if !options.is_object() {
            *options = json!({});
        }
        let Some(options) = options.as_object_mut() else {
            return;
        };
        let version = concat!("rheo-version=", env!("CARGO_PKG_VERSION"));
        match options.get_mut("typstExtraArgs") {
            Some(Value::Array(theirs)) => theirs.extend([json!("--input"), json!(version)]),
            _ => {
                options.insert("typstExtraArgs".into(), json!(["--input", version]));
            }
        }
    }
}

/// A value several threads share. For a writer, [`Shared::send`] holds the
/// lock for a whole framed message, so output never interleaves inside one; plain [`Write`] locks per call, which is enough
/// for log bytes.
struct Shared<W>(Arc<Mutex<W>>);

impl<W> Clone for Shared<W> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<W> Shared<W> {
    fn new(value: W) -> Self {
        Self(Arc::new(Mutex::new(value)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, W> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl<W: Write> Shared<W> {
    fn send_raw(&self, body: &[u8]) -> io::Result<()> {
        Framing::write_raw(&mut *self.lock(), body)
    }

    fn send(&self, message: &Value) -> io::Result<()> {
        Framing::write_message(&mut *self.lock(), message)
    }
}

impl<W: Write> Write for Shared<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.lock().flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the tinymist the proxy would spawn actually runs: a stub
    /// embedded for `--all-features` builds answers `--version` with failure.
    fn tinymist_available() -> bool {
        Command::new(TinymistBinary::resolve().program())
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
    }

    /// Runs a whole session (`initialize` with `init`, `initialized`,
    /// `shutdown`, `exit`) through a live proxy, calling `on_initialize` once
    /// `initialize` is answered; returns every reply the editor saw.
    fn drive_session(init: Value, on_initialize: impl FnOnce()) -> Vec<Value> {
        let proxy = TinymistProxy::spawn(None).expect("spawn proxy");
        let pid = proxy.page.process.id();

        let (editor_in, mut to_proxy) = io::pipe().unwrap();
        let (mut from_proxy, editor_out) = io::pipe().unwrap();
        let (tx, incoming) = std::sync::mpsc::channel();
        thread::spawn(move || {
            while let Some(Frame::Message(message)) = Framing::read_frame(&mut from_proxy).unwrap()
            {
                tx.send(message).unwrap();
            }
        });
        let proxy = thread::spawn(move || proxy.run_on(editor_in, editor_out, io::sink()));

        let mut replies = Vec::new();
        let mut request = |to: &mut io::PipeWriter, id: i64, method: &str, params: Value| {
            let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
            Framing::write_message(to, &message).unwrap();
            loop {
                let message = incoming
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap_or_else(|_| panic!("no reply to {method} within 10s"));
                if message.get("method").is_none() {
                    let done = message["id"] == json!(id);
                    replies.push(message);
                    if done {
                        break;
                    }
                }
            }
        };
        request(&mut to_proxy, 1, "initialize", init);
        on_initialize();
        let initialized = json!({"jsonrpc": "2.0", "method": "initialized", "params": {}});
        Framing::write_message(&mut to_proxy, &initialized).unwrap();
        request(&mut to_proxy, 2, "shutdown", Value::Null);
        let exit = json!({"jsonrpc": "2.0", "method": "exit"});
        Framing::write_message(&mut to_proxy, &exit).unwrap();
        drop(to_proxy);

        proxy.join().unwrap().expect("proxy run");
        assert!(
            !Path::new(&format!("/proc/{pid}")).exists(),
            "tinymist {pid} was not waited on"
        );
        // Anything left over arrived after the shutdown reply.
        replies.extend(incoming.iter().filter(|m| m.get("method").is_none()));
        replies
    }

    #[test]
    fn supervises_the_child_and_answers_each_request_once() {
        if !tinymist_available() {
            eprintln!("skipping: no working tinymist to spawn");
            return;
        }
        let init = json!({"processId": null, "rootUri": null, "capabilities": {}});
        let replies = drive_session(init, || {});
        for id in [1, 2] {
            let count = replies.iter().filter(|m| m["id"] == json!(id)).count();
            assert_eq!(count, 1, "expected one reply to request {id}: {replies:?}");
        }
    }

    #[test]
    fn initialize_opens_the_project_its_root_uri_names() {
        if !tinymist_available() {
            eprintln!("skipping: no working tinymist to spawn");
            return;
        }
        let (_tmp, root) = project_dir();
        let support = root.join(".rheo/lsp/typ/rheo.typ");
        let init = json!({"processId": null, "rootUri": format!("file://{}", root.display()),
            "capabilities": {}});
        drive_session(init, || assert!(support.is_file(), "project not opened"));
        assert!(
            support.is_file(),
            "support files are kept for other sessions"
        );
    }

    fn project_dir() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let toml = format!(
            "version = \"{}\"\ncontent_dir = \"content\"\n",
            env!("CARGO_PKG_VERSION")
        );
        std::fs::write(root.join("rheo.toml"), toml).unwrap();
        std::fs::create_dir_all(root.join("content")).unwrap();
        std::fs::write(root.join("content/a.typ"), "= A\n").unwrap();
        (tmp, root)
    }

    #[test]
    fn workspace_prefers_root_uri_then_root_path_then_folders() {
        let workspace = |params| EditorSession::workspace(&params);
        let all = json!({"rootUri": "file:///a", "rootPath": "/b",
            "workspaceFolders": [{"uri": "file:///c", "name": "c"}]});
        assert_eq!(workspace(all), Some(PathBuf::from("/a")));
        let path = json!({"rootUri": null, "rootPath": "/b",
            "workspaceFolders": [{"uri": "file:///c", "name": "c"}]});
        assert_eq!(workspace(path), Some(PathBuf::from("/b")));
        let folders = json!({"workspaceFolders": [{"uri": "file:///c", "name": "c"}]});
        assert_eq!(workspace(folders), Some(PathBuf::from("/c")));
        assert_eq!(workspace(json!({"rootUri": null})), None);
    }

    fn did_open(uri: &str) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument":
            {"uri": uri, "languageId": "typst", "version": 1, "text": "= A\n"}}})
    }

    #[test]
    fn outside_a_project_page_messages_pass_through() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.typ"), "= A\n").unwrap();
        let mut session = EditorSession::new(None);
        let init = json!({"method": "initialize", "params": {
            "rootUri": format!("file://{}", tmp.path().display()),
            "capabilities": {"general": {"positionEncodings": ["utf-8"]}}}});
        session.initialize(init.get("params")).unwrap();
        assert!(session.project.is_none());
        assert_eq!(session.page_message(&init), None);
        let open = did_open(&format!("file://{}", tmp.path().join("a.typ").display()));
        assert_eq!(session.page_message(&open), None);
    }

    #[test]
    fn inside_a_project_pages_are_synthesized_and_utf16_is_forced() {
        let (_tmp, root) = project_dir();
        let mut session = EditorSession::new(None);
        let init = json!({"method": "initialize", "params": {
            "rootUri": format!("file://{}", root.join("content").display()),
            "capabilities": {"general": {"positionEncodings": ["utf-8", "utf-16"]}}}});
        session.initialize(init.get("params")).unwrap();
        let sent = session.page_message(&init).unwrap();
        assert_eq!(sent["params"]["capabilities"]["general"], json!({}));
        let open = did_open(&format!("file://{}", root.join("content/a.typ").display()));
        let sent = session.page_message(&open).unwrap();
        let text = sent["params"]["textDocument"]["text"].as_str().unwrap();
        assert!(
            text.contains("rheo-context") && !text.contains("sys.inputs"),
            "{text}"
        );
    }

    /// A session in [`project_dir`] with `content/a.typ` open; returns its
    /// URI and how many lines rheo injects above the author's text.
    fn open_page() -> (tempfile::TempDir, EditorSession, String, u64) {
        let (tmp, root) = project_dir();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        let uri = format!("file://{}", root.join("content/a.typ").display());
        let sent = session.page_message(&did_open(&uri)).unwrap();
        let text = sent["params"]["textDocument"]["text"].as_str().unwrap();
        let delta = text
            .find("= A\n")
            .map(|at| text[..at].matches('\n').count());
        (tmp, session, uri, delta.unwrap() as u64)
    }

    fn diagnostic(line: u64) -> Value {
        json!({"message": "m", "range": {"start": {"line": line, "character": 0},
            "end": {"line": line, "character": 1}}})
    }

    #[test]
    fn page_diagnostics_reach_the_editor_on_author_lines() {
        let (_tmp, mut session, uri, delta) = open_page();
        let publish = json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
            "params": {"uri": uri, "diagnostics": [diagnostic(delta), diagnostic(0)]}});
        let out = session.editor_message(publish).unwrap();
        assert_eq!(
            out["params"]["diagnostics"],
            json!([diagnostic(0)]),
            "the injected-prefix diagnostic is dropped, not moved"
        );
    }

    #[test]
    fn hover_goes_in_on_the_synthesized_line_and_comes_back_on_the_author_line() {
        let (_tmp, mut session, uri, delta) = open_page();
        let hover = json!({"jsonrpc": "2.0", "id": 7, "method": "textDocument/hover",
            "params": {"textDocument": {"uri": uri}, "position": {"line": 0, "character": 2}}});
        let sent = session.page_message(&hover).unwrap();
        assert_eq!(sent["params"]["position"]["line"], delta);

        let reply = json!({"jsonrpc": "2.0", "id": 7, "result": {"contents": "x",
            "range": diagnostic(delta)["range"]}});
        let out = session.editor_message(reply).unwrap();
        assert_eq!(out["result"]["range"], diagnostic(0)["range"]);
        assert!(session.requests.is_empty());
    }

    #[test]
    fn semantic_tokens_come_back_on_author_lines_without_injected_ones() {
        let (_tmp, mut session, uri, delta) = open_page();
        let change = json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": "= A\nb\nc\nd"}]}});
        session.page_message(&change);
        let request = json!({"jsonrpc": "2.0", "id": 9, "method": "textDocument/semanticTokens/full",
            "params": {"textDocument": {"uri": uri}}});
        session.page_message(&request).unwrap();
        // One token on an injected line, one two lines into the body.
        let reply = json!({"jsonrpc": "2.0", "id": 9, "result": {"resultId": "r",
            "data": [delta - 1, 1, 2, 3, 0, 3, 4, 5, 6, 0]}});
        let out = session.editor_message(reply).unwrap();
        assert_eq!(out["result"]["data"], json!([2, 4, 5, 6, 0]));
        assert_eq!(out["result"]["resultId"], "r");
        assert!(session.semantic_tokens.is_empty());
    }

    #[test]
    fn initialize_offers_plain_full_semantic_tokens() {
        let (_tmp, mut session, _uri, _delta) = open_page();
        let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}});
        session.page_message(&init).unwrap();
        let reply = json!({"jsonrpc": "2.0", "id": 1, "result": {"capabilities": {
            "semanticTokensProvider": {"full": {"delta": true}, "legend": {}}}}});
        let out = session.editor_message(reply).unwrap();
        let provider = &out["result"]["capabilities"]["semanticTokensProvider"];
        assert_eq!(provider["full"], true);
        assert_eq!(provider["legend"], json!({}));
    }

    #[test]
    fn completion_on_a_label_is_answered_with_buffer_labels() {
        let (_tmp, mut session, uri, _delta) = open_page();
        let change = json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": "= A <fresh>\nSee @fr"}]}});
        session.page_message(&change);
        let request = json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/completion",
            "params": {"textDocument": {"uri": uri}, "position": {"line": 1, "character": 7}}});
        let out = session.answer(&request).expect("answered by the proxy");
        assert_eq!(out["id"], 3);
        let items = out["result"]["items"].as_array().unwrap();
        assert_eq!(items[0]["label"], "fresh", "{out}");
        assert_eq!(items[0]["textEdit"]["newText"], "fresh");
        assert_eq!(out["result"]["isIncomplete"], true);
    }

    #[test]
    fn completion_off_a_label_is_forwarded() {
        let (_tmp, mut session, uri, _delta) = open_page();
        let change = json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": "= A\nplain"}]}});
        session.page_message(&change);
        let request = json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/completion",
            "params": {"textDocument": {"uri": uri}, "position": {"line": 1, "character": 3}}});
        assert!(session.answer(&request).is_none());
    }

    #[test]
    fn definition_on_a_placed_label_is_answered_and_else_forwarded() {
        let (_tmp, root) = project_dir();
        std::fs::write(root.join("content/b.typ"), "= B <bee>\n").unwrap();
        let mut session = EditorSession::new(None);
        let checked = session.checked.take().unwrap();
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        let uri = format!("file://{}", root.join("content/a.typ").display());
        let mut open = did_open(&uri);
        open["params"]["textDocument"]["text"] = json!("#link(<bee>)[x] and `@nope`.\n");
        session.page_message(&open);
        let done = checked.recv_timeout(std::time::Duration::from_secs(60));
        session.view.lock().checked(done.expect("a check"));

        let definition = |character| {
            json!({"jsonrpc": "2.0", "id": 9, "method": "textDocument/definition", "params": {
                "textDocument": {"uri": uri}, "position": {"line": 0, "character": character}}})
        };
        let answer = session
            .answer(&definition(8))
            .expect("answered by the proxy");
        assert_eq!(answer["id"], 9);
        assert_eq!(
            answer["result"]["uri"],
            format!("file://{}", root.join("content/b.typ").display())
        );
        assert_eq!(
            answer["result"]["range"]["start"],
            json!({"line": 0, "character": 0})
        );
        assert!(
            session.answer(&definition(23)).is_none(),
            "no site: forwarded"
        );
    }

    #[test]
    fn references_on_a_label_are_answered_and_else_forwarded() {
        let (_tmp, root) = project_dir();
        std::fs::write(root.join("content/b.typ"), "= B <ns:bee>\n@ns:bee\n").unwrap();
        std::fs::write(root.join("content/a.typ"), "#f(<bee>) and `x`.\n").unwrap();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        let uri = format!("file://{}", root.join("content/a.typ").display());
        let mut open = did_open(&uri);
        open["params"]["textDocument"]["text"] = json!("#f(<bee>) and `x`.\n");
        session.page_message(&open);
        let start = Instant::now();
        while session.view.lock().labels().get("ns:bee").is_none()
            || session
                .view
                .lock()
                .references()
                .sites_matching("ns:bee")
                .len()
                < 3
        {
            assert!(start.elapsed() < Duration::from_secs(30), "no seed");
            thread::sleep(Duration::from_millis(20));
        }
        let b_uri = format!("file://{}", root.join("content/b.typ").display());
        let references = |character, include| {
            json!({"jsonrpc": "2.0", "id": 9, "method": "textDocument/references", "params": {
                "textDocument": {"uri": uri}, "position": {"line": 0, "character": character},
                "context": {"includeDeclaration": include}}})
        };
        let answer = session.answer(&references(5, true)).expect("answered");
        let found = answer["result"].as_array().unwrap();
        assert_eq!(found.len(), 3);
        assert!(found.iter().any(|l| l["uri"] == uri));
        assert_eq!(found.iter().filter(|l| l["uri"] == b_uri).count(), 2);
        let answer = session.answer(&references(5, false)).unwrap();
        assert_eq!(answer["result"].as_array().unwrap().len(), 2);
        assert!(
            session.answer(&references(15, true)).is_none(),
            "off a label: forwarded"
        );
    }

    #[test]
    fn workspace_symbol_is_answered_by_the_proxy() {
        let (_tmp, root) = project_dir();
        std::fs::write(root.join("content/b.typ"), "= B <bee>\n").unwrap();
        let mut session = EditorSession::new(None);
        let checked = session.checked.take().unwrap();
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        let uri = format!("file://{}", root.join("content/a.typ").display());
        session.page_message(&did_open(&uri));
        let done = checked.recv_timeout(std::time::Duration::from_secs(60));
        session.view.lock().checked(done.expect("a check"));
        let request = json!({"jsonrpc": "2.0", "id": 4, "method": "workspace/symbol",
            "params": {"query": "bee"}});
        let answer = session.answer(&request).expect("answered by the proxy");
        assert_eq!(answer["id"], 4);
        assert!(
            answer["result"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["name"] == "bee")
        );
    }

    #[test]
    fn an_unmappable_result_becomes_null() {
        let (_tmp, mut session, uri, _) = open_page();
        let hover = json!({"jsonrpc": "2.0", "id": "h", "method": "textDocument/hover",
            "params": {"textDocument": {"uri": uri}, "position": {"line": 0, "character": 0}}});
        session.page_message(&hover);
        let reply = json!({"jsonrpc": "2.0", "id": "h", "result": {"contents": "x",
            "range": diagnostic(0)["range"]}});
        let out = session.editor_message(reply).unwrap();
        assert_eq!(out, json!({"jsonrpc": "2.0", "id": "h", "result": null}));
    }

    #[test]
    fn unloadable_project_is_proxied_bare() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("rheo.toml"), "not = [valid").unwrap();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", tmp.path().display())});
        session.initialize(Some(&init)).unwrap();
        assert!(session.project.is_none());
    }

    #[test]
    fn a_project_that_cannot_open_warns_once_and_forwards_pages_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("rheo.toml"), "not = [valid").unwrap();
        std::fs::write(tmp.path().join("a.typ"), "= A\n").unwrap();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", tmp.path().display())});
        let notice = session.initialize(Some(&init)).unwrap().unwrap();
        assert_eq!(notice["method"], "window/showMessage");
        assert_eq!(notice["params"]["type"], 2);
        let open = did_open(&format!("file://{}", tmp.path().join("a.typ").display()));
        assert_eq!(session.page_message(&open), None, "forwarded as is");
        assert!(session.editor_message(open.clone()) == Some(open));
    }

    #[test]
    fn a_page_that_fails_to_synthesize_is_forwarded_and_others_still_rewrite() {
        let (_tmp, mut session, uri, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        let outside = format!("file://{}", root.join("content/../../x.typ").display());
        let open = did_open(&outside);
        assert_eq!(session.page_message(&open), Some(open));
        assert!(session.documents.page(&outside).is_none());

        let change = json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": "= A2\n"}]}});
        let sent = session.page_message(&change).unwrap();
        let text = sent["params"]["contentChanges"][0]["text"]
            .as_str()
            .unwrap();
        assert!(
            text.contains("rheo-context") && text.contains("= A2\n"),
            "{text}"
        );
    }

    #[test]
    fn a_stream_that_ends_mid_frame_ends_the_pump_quietly() {
        let mut cut: &[u8] = b"Content-Length: ";
        assert!(next_frame(&mut cut, "editor").unwrap().is_none());
    }

    #[test]
    fn a_body_that_is_not_json_is_forwarded_byte_for_byte() {
        let mut framed = Vec::new();
        Framing::write_raw(&mut framed, b"{not json").unwrap();
        let frame = Framing::read_frame(&mut framed.as_slice()).unwrap();
        assert!(matches!(frame, Some(Frame::Raw(body)) if body == b"{not json"));
        let mut out = Vec::new();
        Framing::write_raw(&mut out, b"{not json").unwrap();
        assert_eq!(out, framed);
    }

    #[test]
    fn a_page_child_that_dies_ends_the_proxy_without_waiting_for_the_editor() {
        if !tinymist_available() {
            eprintln!("skipping: no working tinymist to spawn");
            return;
        }
        let proxy = TinymistProxy::spawn(None).expect("spawn proxy");
        let pid = proxy.page.process.id();
        let (editor_in, _keep_open) = io::pipe().unwrap();
        let (_from_proxy, editor_out) = io::pipe().unwrap();
        let done = thread::spawn(move || proxy.run_on(editor_in, editor_out, io::sink()));
        let status = Command::new("kill").arg("-9").arg(pid.to_string()).status();
        assert!(status.unwrap().success());
        let started = Instant::now();
        while !done.is_finished() {
            assert!(started.elapsed() < Duration::from_secs(10), "proxy hung");
            thread::sleep(Duration::from_millis(20));
        }
        assert!(done.join().unwrap().is_err());
    }

    fn initialize(options: Value) -> Value {
        json!({"method": "initialize", "params": {"rootUri": null, "initializationOptions": options}})
    }

    fn version_args() -> Vec<Value> {
        vec![
            json!("--input"),
            json!(concat!("rheo-version=", env!("CARGO_PKG_VERSION"))),
        ]
    }

    #[test]
    fn initialize_adds_version_input() {
        let mut request = initialize(Value::Null);
        ChildInput::rewrite_initialize(&mut request);
        let options = &request["params"]["initializationOptions"];
        assert_eq!(options["typstExtraArgs"], json!(version_args()));
        assert!(options.get("exportTarget").is_none());
        let mut bare = json!({"method": "initialize"});
        ChildInput::rewrite_initialize(&mut bare);
        assert_eq!(bare, json!({"method": "initialize"}));
    }

    #[test]
    fn initialize_keeps_editor_options_and_extends_extra_args() {
        let mut request = initialize(json!({"theme": "dark", "typstExtraArgs": ["--root", "/x"]}));
        ChildInput::rewrite_initialize(&mut request);
        let options = &request["params"]["initializationOptions"];
        assert_eq!(options["theme"], "dark");
        let mut expected = vec![json!("--root"), json!("/x")];
        expected.extend(version_args());
        assert_eq!(options["typstExtraArgs"], json!(expected));
        assert_eq!(request["params"]["rootUri"], Value::Null);
    }

    #[test]
    fn add_inputs_appends_sorted_pairs_and_keeps_prior_args() {
        let inputs: HashMap<String, String> = [("theme", "dark"), ("cycle", "26-27")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let mut bare = initialize(Value::Null);
        EditorSession::add_inputs(&mut bare, &inputs);
        assert_eq!(
            bare["params"]["initializationOptions"]["typstExtraArgs"],
            json!(["--input", "cycle=26-27", "--input", "theme=dark"])
        );
        let mut with = initialize(json!({"typstExtraArgs": ["--root", "/x"]}));
        EditorSession::add_inputs(&mut with, &inputs);
        assert_eq!(
            with["params"]["initializationOptions"]["typstExtraArgs"],
            json!([
                "--root",
                "/x",
                "--input",
                "cycle=26-27",
                "--input",
                "theme=dark"
            ])
        );
        let mut empty = initialize(Value::Null);
        EditorSession::add_inputs(&mut empty, &HashMap::new());
        assert_eq!(empty, initialize(Value::Null));
    }

    #[test]
    fn add_features_replaces_editor_features() {
        let mut bare = initialize(Value::Null);
        EditorSession::add_features(&mut bare);
        assert_eq!(
            bare["params"]["initializationOptions"]["typstExtraArgs"],
            json!(["--features", "html,bundle"])
        );
        let mut with =
            initialize(json!({"typstExtraArgs": ["--features", "a11y-extras", "--root", "/x"]}));
        EditorSession::add_features(&mut with);
        assert_eq!(
            with["params"]["initializationOptions"]["typstExtraArgs"],
            json!(["--root", "/x", "--features", "html,bundle"])
        );
    }

    fn watched(path: &Path, kind: u64) -> Value {
        json!({"jsonrpc": "2.0", "method": "workspace/didChangeWatchedFiles", "params": {
            "changes": [{"uri": format!("file://{}", path.display()), "type": kind}]}})
    }

    #[test]
    fn a_page_saved_by_rename_and_replace_keeps_the_project() {
        let (_tmp, mut session, uri, _) = open_page();
        let before = session.project.as_deref().unwrap().build().clone();
        let save = json!({"jsonrpc": "2.0", "method": "workspace/didChangeWatchedFiles",
            "params": {"changes": [{"uri": uri, "type": 3}, {"uri": uri, "type": 1}]}});
        assert!(session.reload_on_watched_files(&save).is_empty());
        let after = session.project.as_deref().unwrap().build();
        assert!(Arc::ptr_eq(&before, after), "the project was reloaded");
    }

    #[test]
    fn a_created_page_resends_open_pages_and_a_modified_one_does_not() {
        let (_tmp, mut session, uri, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        std::fs::write(root.join("content/b.typ"), "= B\n").unwrap();

        let modified = watched(&root.join("content/b.typ"), 2);
        assert!(session.reload_on_watched_files(&modified).is_empty());

        let created = watched(&root.join("content/b.typ"), 1);
        let resent = session.reload_on_watched_files(&created);
        assert_eq!(resent.len(), 1, "{resent:?}");
        assert_eq!(resent[0]["method"], "textDocument/didChange");
        assert_eq!(resent[0]["params"]["textDocument"]["uri"], uri);
        let text = resent[0]["params"]["contentChanges"][0]["text"]
            .as_str()
            .unwrap();
        assert!(
            text.contains("rheo-context") && text.contains("= A\n"),
            "{text}"
        );
        let module = std::fs::read_to_string(root.join(".rheo/lsp/typ/rheo.typ")).unwrap();
        assert!(
            module.contains("b.typ") || module.contains("\"b\""),
            "new page in the injected spine: {module}"
        );
        assert!(
            root.join(".rheo/lsp/typ/rheo.typ").is_file(),
            "reload must leave the new project's support files in place"
        );
    }

    fn did_save(uri: &str) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didSave",
            "params": {"textDocument": {"uri": uri}}})
    }

    #[test]
    fn saving_a_new_page_resends_it_synthesized() {
        let (_tmp, mut session, _, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        let path = root.join("content/b.typ");
        std::fs::write(&path, "= B\n").unwrap();
        let uri = format!("file://{}", path.display());
        session.page_message(&did_open(&uri));
        let resent = session.reload_on_unknown_page(&did_save(&uri));
        let b = resent
            .iter()
            .find(|m| m["params"]["textDocument"]["uri"] == uri.as_str())
            .unwrap_or_else(|| panic!("{resent:?}"));
        assert_eq!(b["method"], "textDocument/didChange");
        let text = b["params"]["contentChanges"][0]["text"].as_str().unwrap();
        assert!(text.contains("rheo-context"), "{text}");
    }

    #[test]
    fn saving_an_excluded_file_reloads_once() {
        let (_tmp, mut session, _, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        let toml = std::fs::read_to_string(root.join("rheo.toml")).unwrap();
        std::fs::write(
            root.join("rheo.toml"),
            format!("{toml}[spine]\nexclude = [\"skip.typ\"]\n"),
        )
        .unwrap();
        session.reload_project(false);
        std::fs::write(root.join("content/skip.typ"), "= S\n").unwrap();
        let uri = format!("file://{}", root.join("content/skip.typ").display());
        assert!(!session.reload_on_unknown_page(&did_save(&uri)).is_empty());
        assert!(session.not_pages.contains("skip.typ"));
        assert!(session.reload_on_unknown_page(&did_save(&uri)).is_empty());
    }

    #[test]
    fn saving_a_known_page_does_not_reload() {
        let (_tmp, mut session, uri, _) = open_page();
        assert!(session.reload_on_unknown_page(&did_save(&uri)).is_empty());
    }

    #[test]
    fn a_failed_reload_keeps_the_previous_project() {
        let (_tmp, mut session, _, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        let toml = std::fs::read_to_string(root.join("rheo.toml")).unwrap();
        std::fs::write(root.join("rheo.toml"), "not = [valid").unwrap();

        let resent = session.reload_on_watched_files(&watched(&root.join("rheo.toml"), 2));
        assert!(resent.is_empty());
        assert!(session.project.is_some(), "dropped to passthrough");
        assert!(root.join(".rheo/lsp/typ/rheo.typ").is_file());
        std::fs::write(root.join("rheo.toml"), toml).unwrap();
        let resent = session.reload_on_watched_files(&watched(&root.join("rheo.toml"), 2));
        assert_eq!(resent.len(), 1);
    }

    #[test]
    fn a_page_that_leaves_the_spine_is_resent_as_the_authors_text() {
        let (_tmp, mut session, _, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        std::fs::write(root.join("content/b.typ"), "= B\n").unwrap();
        std::fs::remove_file(root.join("content/a.typ")).unwrap();
        let resent = session.reload_on_watched_files(&watched(&root.join("content/a.typ"), 3));
        assert_eq!(resent[0]["params"]["contentChanges"][0]["text"], "= A\n");
        assert!(
            session
                .documents
                .text(resent[0]["params"]["textDocument"]["uri"].as_str().unwrap())
                .is_none()
        );
    }

    #[test]
    fn progress_is_created_only_for_a_client_that_shows_it() {
        let (_tmp, root) = project_dir();
        let initialized = json!({"method": "initialized", "params": {}});
        for (capable, sent) in [(true, true), (false, false)] {
            let mut session = EditorSession::new(None);
            let init = json!({"rootUri": format!("file://{}", root.display()),
                "capabilities": {"window": {"workDoneProgress": capable}}});
            session.initialize(Some(&init)).unwrap();
            let create = session.progress_create(&initialized);
            assert_eq!(create.is_some(), sent);
            if let Some(create) = create {
                assert_eq!(create["id"], "rheo-progress-create");
                assert_eq!(create["params"]["token"], "rheo-check");
            }
        }
    }

    #[test]
    fn progress_begins_once_per_check_in_flight() {
        let (_tmp, root) = project_dir();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display()),
            "capabilities": {"window": {"workDoneProgress": true}}});
        session.initialize(Some(&init)).unwrap();
        let open = json!({"method": "textDocument/didOpen", "params": {"textDocument": {
            "uri": format!("file://{}/content/a.typ", root.display()),
            "languageId": "typst", "version": 1, "text": "= A\n"}}});
        let begin = session.progress_begin(&open).unwrap();
        assert_eq!(begin["params"]["value"]["kind"], "begin");
        assert!(session.progress_begin(&open).is_none());
        assert!(session.view.lock().take_progress());
        assert!(session.progress_begin(&open).is_some());
    }

    #[test]
    fn a_live_watch_gates_progress_and_checks() {
        let (_tmp, root) = project_dir();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display()),
            "capabilities": {"window": {"workDoneProgress": true}}});
        session.initialize(Some(&init)).unwrap();
        session.watch_live.store(true, Ordering::SeqCst);
        let uri = format!("file://{}/content/a.typ", root.display());
        let open = json!({"method": "textDocument/didOpen", "params": {"textDocument": {
            "uri": uri, "languageId": "typst", "version": 1, "text": "= A\n"}}});
        assert!(session.progress_begin(&open).is_none());
        session.check_on_open_or_save(&open, Some(&uri));
        let checked = session.checked.as_ref().unwrap();
        assert!(checked.recv_timeout(Duration::from_millis(500)).is_err());
        session.watch_live.store(false, Ordering::SeqCst);
        assert!(session.progress_begin(&open).is_some());
    }

    #[test]
    fn a_live_watch_ends_an_open_progress() {
        let (_tmp, root) = project_dir();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display()),
            "capabilities": {"window": {"workDoneProgress": true}}});
        session.initialize(Some(&init)).unwrap();
        let uri = format!("file://{}/content/a.typ", root.display());
        let open = json!({"method": "textDocument/didOpen", "params": {"textDocument": {
            "uri": uri, "languageId": "typst", "version": 1, "text": "= A\n"}}});
        assert!(session.progress_begin(&open).is_some());
        session.watch_live.store(true, Ordering::SeqCst);
        session.check_open_pages(&uri);
        assert!(!session.view.lock().take_progress());
        let ends = session.take_outbox();
        assert_eq!(ends.len(), 1);
        assert_eq!(ends[0]["params"]["value"]["kind"], "end");
    }

    #[test]
    fn a_reload_refollows_the_watch() {
        let (_tmp, mut session, _, _) = open_page();
        let root = session.project.as_deref().unwrap().root();
        let before = session.watch_live.clone();
        let resent = session.reload_on_watched_files(&watched(&root.join("rheo.toml"), 2));
        assert_eq!(resent.len(), 1);
        assert!(!Arc::ptr_eq(&before, &session.watch_live));
    }

    #[test]
    fn the_progress_create_response_is_recognised() {
        assert!(EditorSession::is_progress_create_response(
            &json!({"jsonrpc": "2.0", "id": "rheo-progress-create", "result": null})
        ));
        assert!(!EditorSession::is_progress_create_response(
            &json!({"jsonrpc": "2.0", "id": 1, "result": null})
        ));
    }

    #[test]
    fn registration_is_sent_only_to_a_client_that_can_register() {
        let (_tmp, root) = project_dir();
        let initialized = json!({"method": "initialized", "params": {}});
        for (capable, sent) in [(true, true), (false, false)] {
            let mut session = EditorSession::new(None);
            let init = json!({"rootUri": format!("file://{}", root.display()), "capabilities":
                {"workspace": {"didChangeWatchedFiles": {"dynamicRegistration": capable}}}});
            session.initialize(Some(&init)).unwrap();
            assert_eq!(session.watch_registration(&initialized).is_some(), sent);
        }
    }

    /// A session in a project whose prelude is `content/_lib/prelude.typ`,
    /// with two pages and the prelude open; returns the URIs of `a`, `b`
    /// and the prelude.
    fn open_prelude() -> (tempfile::TempDir, EditorSession, [String; 3]) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let toml = format!(
            "version = \"{}\"\ncontent_dir = \"content\"\n[spine]\nprelude = \"_lib/prelude.typ\"\n",
            env!("CARGO_PKG_VERSION")
        );
        std::fs::write(root.join("rheo.toml"), toml).unwrap();
        std::fs::create_dir_all(root.join("content/_lib")).unwrap();
        std::fs::write(
            root.join("content/_lib/prelude.typ"),
            "#let x = 1\n#let y = 2\n",
        )
        .unwrap();
        for page in ["a", "b"] {
            std::fs::write(root.join(format!("content/{page}.typ")), "= P\n").unwrap();
        }
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        let uri = |rel: &str| format!("file://{}", root.join(rel).display());
        let uris = ["content/a.typ", "content/b.typ", "content/_lib/prelude.typ"].map(uri);
        for uri in &uris {
            let text = std::fs::read_to_string(uri.strip_prefix("file://").unwrap()).unwrap();
            let open = json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
                "textDocument": {"uri": uri, "languageId": "typst", "version": 1, "text": text}}});
            session.page_message(&open).unwrap();
        }
        (tmp, session, uris)
    }

    fn publish(uri: &str, diagnostics: Vec<Value>) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics",
            "params": {"uri": uri, "diagnostics": diagnostics}})
    }

    #[test]
    fn the_prelude_is_served_with_rheo_context_and_requests_shift_into_it() {
        let (_tmp, mut session, [_, _, prelude]) = open_prelude();
        let page = session.documents.page(&prelude).unwrap();
        assert!(page.text.contains("rheo-context"));
        let start = page.text.find("#let x = 1").unwrap();
        let delta = page.text[..start].matches('\n').count() as u64;
        let hover = json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/hover",
            "params": {"textDocument": {"uri": prelude}, "position": {"line": 1, "character": 2}}});
        let sent = session.page_message(&hover).unwrap();
        assert_eq!(sent["params"]["position"]["line"], delta + 1);
        let reply = json!({"jsonrpc": "2.0", "id": 3, "result": {"contents": "x",
            "range": {"start": {"line": delta + 1, "character": 0},
                      "end": {"line": delta + 1, "character": 3}}}});
        let out = session.editor_message(reply).unwrap();
        assert_eq!(out["result"]["range"]["start"]["line"], 1);
    }

    #[test]
    fn page_diagnostics_in_the_prelude_publish_once_on_its_uri() {
        let (_tmp, mut session, [a, b, prelude]) = open_prelude();
        let at = session.documents.page(&a).unwrap().prelude().unwrap().start as u64;
        let body = session.documents.page(&a).unwrap().author_line_to_synth(0) as u64;
        let found = |line| {
            let mut d = diagnostic(line);
            d["message"] = json!("unknown variable");
            d
        };
        for page in [&a, &b] {
            let out = session
                .editor_message(publish(page, vec![found(at + 1), diagnostic(body)]))
                .unwrap();
            assert_eq!(out["params"]["diagnostics"], json!([diagnostic(0)]));
            session.view.lock().page_published(out);
        }
        let published = session.view.lock().take_prelude_publishes();
        let last = published.last().unwrap();
        assert_eq!(last["params"]["uri"], json!(prelude));
        assert_eq!(last["params"]["diagnostics"], json!([found(1)]));
    }

    #[test]
    fn a_prelude_change_resends_open_pages_with_the_buffer() {
        let (_tmp, mut session, [_, _, prelude]) = open_prelude();
        assert!(!session.resend_after_prelude().is_empty());
        assert!(session.resend_after_prelude().is_empty());
        let change = json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": prelude, "version": 2},
            "contentChanges": [{"text": "#let edited = 1\n"}]}});
        let sent = session.page_message(&change).unwrap();
        assert!(
            sent["params"]["contentChanges"][0]["text"]
                .as_str()
                .unwrap()
                .contains("#let edited")
        );
        let resent = session.resend_after_prelude();
        assert_eq!(resent.len(), 2, "both pages: {resent:?}");
        for message in resent {
            let text = message["params"]["contentChanges"][0]["text"]
                .as_str()
                .unwrap();
            assert!(text.contains("#let edited") && !text.contains("#let x = 1"));
        }
    }
}
