//! JSON-RPC transport between the editor and two `tinymist` subprocesses.

#[allow(dead_code)]
mod cursor;
mod documents;
#[allow(dead_code)]
mod labels;
mod positions;
#[allow(dead_code)]
mod reload;

use super::framing::Framing;
use super::root::ProjectRoot;
use super::synth::RheoProject;
use documents::OpenDocuments;
use positions::Translated;
use reload::file_uri_path;
use rheo_core::{Result, RheoError};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use tempfile::TempDir;
use tracing::{debug, warn};

/// Supervises the two `tinymist` children of the hybrid design
/// (`docs/lsp/diagnostics-source.md`): one compiling the page being edited,
/// one compiling the synthesized bundle root. The editor side stays single —
/// one stdin read, one stdout written.
pub struct TinymistProxy {
    page: TinymistChild,
    bundle: TinymistChild,
    session: EditorSession,
}

impl TinymistProxy {
    /// Spawns both children. The project is the one `initialize` names, or
    /// `fallback_root` when it names none.
    pub fn spawn(fallback_root: Option<&Path>) -> Result<Self> {
        let mut page = TinymistChild::spawn(Role::Page)?;
        let bundle = TinymistChild::spawn(Role::Bundle).inspect_err(|_| page.kill())?;
        Ok(Self {
            page,
            bundle,
            session: EditorSession::new(fallback_root),
        })
    }

    /// Runs the proxy on this process's own stdio until both children exit.
    pub fn run(self) -> Result<()> {
        self.run_on(io::stdin(), io::stdout(), io::stderr())
    }

    /// Pumps `editor_in` to both children, the page child's stdout to
    /// `editor_out`, and both children's stderr to `editor_err`, until both
    /// children exit; then joins every thread.
    fn run_on<I, O, E>(self, mut editor_in: I, editor_out: O, editor_err: E) -> Result<()>
    where
        I: Read + Send + 'static,
        O: Write + Send + 'static,
        E: Write + Send + 'static,
    {
        let Self {
            page,
            bundle,
            session,
        } = self;
        let editor_out = Shared::new(editor_out);
        let editor_err = Shared::new(editor_err);
        let session = Shared::new(session);
        let (page, page_input) = page.start(&editor_out, &editor_err, &session);
        let (bundle, bundle_input) = bundle.start(&editor_out, &editor_err, &session);

        // Routing is a stub: every editor message reaches both children, except
        // that the bundle child's copies of rheo pages are the proxy's own (see
        // [`BundleFeed`]). The session outlives the pumps so its shadow root is
        // dropped only once both children are waited on.
        let editor_session = session.clone();
        let stdin_pump = thread::spawn(move || -> io::Result<Option<JoinHandle<()>>> {
            let mut feeder = None;
            while let Some(message) = Framing::read_message(&mut editor_in)? {
                let method = message.get("method").and_then(Value::as_str);
                if method == Some("initialize") {
                    editor_session.lock().initialize(message.get("params"))?;
                }
                let rewritten = editor_session.lock().page_message(&message);
                page_input.send_editor(rewritten.as_ref().unwrap_or(&message))?;
                let to_bundle = editor_session.lock().bundle_messages(&message);
                match to_bundle {
                    Some(messages) => messages.iter().try_for_each(|m| bundle_input.send(m))?,
                    None => bundle_input.send_editor(&message)?,
                }
                // tinymist accepts commands only once initialized.
                if method == Some("initialized") {
                    let main = editor_session.lock().shadow()?.bundle_main();
                    bundle_input.pin_main(&main)?;
                    feeder = Some(BundleFeed::spawn(&editor_session, &bundle_input));
                }
            }
            Ok(feeder)
        });

        // Wait on both before surfacing either's failure, so neither outlives
        // the proxy.
        let page_done = page.finish();
        let bundle_done = bundle.finish();
        let pumped = stdin_pump.join().expect("stdin pump thread panicked");
        let pumped = pumped.map(|feeder| {
            if let Some(feeder) = feeder {
                feeder.join().expect("bundle feed thread panicked");
            }
        });
        drop(session);
        let pumped = pumped.map_err(|err| RheoError::io(err, "proxying LSP traffic"));
        page_done?;
        bundle_done?;
        pumped
    }
}

/// What the proxy knows of the editor's session: the project its
/// `initialize` named, the pages open in it, and the document each pending
/// request to the page child is about.
struct EditorSession {
    fallback_root: Option<PathBuf>,
    /// Created on `initialize`; removes every file it holds when dropped.
    shadow: Option<ShadowRoot>,
    documents: OpenDocuments,
    bundle: BundleFeed,
    /// `params.textDocument.uri` of each pending editor request, keyed by its
    /// serialized id: a response names no document of its own.
    requests: HashMap<String, String>,
}

impl EditorSession {
    fn new(fallback_root: Option<&Path>) -> Self {
        Self {
            fallback_root: fallback_root.map(Path::to_path_buf),
            shadow: None,
            documents: OpenDocuments::default(),
            bundle: BundleFeed::default(),
            requests: HashMap::new(),
        }
    }

    /// Opens the rheo project at or above the workspace `params` names, or
    /// the fallback root when it names no workspace.
    fn initialize(&mut self, params: Option<&Value>) -> io::Result<()> {
        let root = match params.and_then(Self::workspace) {
            Some(workspace) => ProjectRoot::find(&workspace),
            None => self.fallback_root.clone(),
        };
        self.shadow = Some(ShadowRoot::create(root.as_deref()).map_err(io::Error::other)?);
        Ok(())
    }

    /// The workspace an `initialize` names: `rootUri`, else `rootPath`, else
    /// the first workspace folder.
    fn workspace(params: &Value) -> Option<PathBuf> {
        let uri = |key| params.pointer(key).and_then(Value::as_str);
        uri("/rootUri")
            .and_then(file_uri_path)
            .or_else(|| uri("/rootPath").map(PathBuf::from))
            .or_else(|| uri("/workspaceFolders/0/uri").and_then(file_uri_path))
    }

    /// The shadow root, created from the fallback root if no `initialize`
    /// has been seen.
    fn shadow(&mut self) -> io::Result<&ShadowRoot> {
        if self.shadow.is_none() {
            self.initialize(None)?;
        }
        Ok(self.shadow.as_ref().expect("initialized above"))
    }

    /// The message the page child gets in place of `message`, or `None` to
    /// forward it unchanged — always `None` outside a rheo project.
    fn page_message(&mut self, message: &Value) -> Option<Value> {
        let Some(ShadowRoot::Project(project)) = &self.shadow else {
            return None;
        };
        if message.get("method").and_then(Value::as_str) == Some("initialize") {
            return Some(Self::utf16_initialize(message));
        }
        let uri = Self::document_uri(message);
        if let (Some(id), Some(_), Some(uri)) = (message.get("id"), message.get("method"), uri) {
            self.requests.insert(id.to_string(), uri.to_string());
        }
        self.documents.rewrite(project, message).or_else(|| {
            let mut message = message.clone();
            if let Some(params) = message.get_mut("params") {
                self.documents.to_synth(params, uri);
            }
            Some(message)
        })
    }

    /// What the bundle child gets in place of the editor's `message`, or
    /// `None` to forward it as is. A rheo page's copy in the bundle child is
    /// the proxy's own, so the editor's sync of one is dropped, except that a
    /// save or close re-feeds the page. Re-feeding costs a whole bundle compile
    /// (seconds on a large project), hence never per keystroke.
    // TODO: also re-feed an edited page once the editor goes idle, debounced.
    fn bundle_messages(&mut self, message: &Value) -> Option<Vec<Value>> {
        let Some(ShadowRoot::Project(project)) = &self.shadow else {
            return None;
        };
        let method = message.get("method")?.as_str()?;
        let refresh = match method {
            "textDocument/didSave" | "textDocument/didClose" => true,
            "textDocument/didOpen" | "textDocument/didChange" => false,
            _ => return None,
        };
        let page = OpenDocuments::page_of(project, Self::document_uri(message)?)?;
        if !project.pages().contains(&page) {
            return None;
        }
        Some(match refresh {
            true => self.bundle.refresh(project, &self.documents, &page),
            false => Vec::new(),
        })
    }

    /// The pages the bundle child is fed; none outside a rheo project.
    fn bundle_pages(&self) -> Vec<String> {
        match &self.shadow {
            Some(ShadowRoot::Project(project)) => project.pages(),
            _ => Vec::new(),
        }
    }

    /// See [`BundleFeed::open`].
    fn bundle_open(&mut self, page: &str) -> Option<Value> {
        let Some(ShadowRoot::Project(project)) = &self.shadow else {
            return None;
        };
        self.bundle.open(project, &self.documents, page)
    }

    /// See [`BundleFeed::nudge`].
    fn bundle_nudge(&mut self) -> Vec<Value> {
        let Some(ShadowRoot::Project(project)) = &self.shadow else {
            return Vec::new();
        };
        self.bundle.nudge(project)
    }

    /// The message the editor gets in place of the page child's `message`,
    /// its lines moved to the author's, or `None` to drop a notification or
    /// request whose position the author did not write. A response is always
    /// kept, with a `result` it cannot map replaced by `null`.
    fn editor_message(&mut self, mut message: Value) -> Option<Value> {
        if !matches!(self.shadow, Some(ShadowRoot::Project(_))) {
            return Some(message);
        }
        if message.get("method").is_none() {
            let uri = message
                .get("id")
                .and_then(|id| self.requests.remove(&id.to_string()));
            if let Some(result) = message.get_mut("result")
                && self.documents.to_author(result, uri.as_deref()) == Translated::Unmappable
            {
                *result = Value::Null;
            }
            return Some(message);
        }
        let uri = Self::document_uri(&message).map(str::to_owned);
        let Some(params) = message.get_mut("params") else {
            return Some(message);
        };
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

/// The documents the bundle child compiles. Its pinned main `#include`s
/// every spine page by path, and for a page it holds no overlay of tinymist
/// reads the author's raw file, which lacks rheo's injection. So every page
/// is fed as an overlay of its synthesized text under its real URI — from the
/// editor's buffer when open, else from what a build reads — and never
/// written to disk.
#[derive(Default)]
struct BundleFeed {
    /// The version last sent for each fed page, by content-relative path.
    versions: HashMap<String, i64>,
    /// The version last sent for the bundle main, once opened.
    main_version: Option<i64>,
}

impl BundleFeed {
    /// Feeds every page, then nudges the main once, on a thread of its own
    /// that takes `session`'s lock per page, so the editor is not held up.
    fn spawn(session: &Shared<EditorSession>, input: &ChildInput) -> JoinHandle<()> {
        let (session, input) = (session.clone(), input.clone());
        thread::spawn(move || {
            let pages = session.lock().bundle_pages();
            let fed = pages
                .iter()
                .try_for_each(|page| {
                    let open = session.lock().bundle_open(page);
                    open.map_or(Ok(()), |message| input.send(&message))
                })
                .and_then(|()| {
                    let nudge = session.lock().bundle_nudge();
                    nudge.iter().try_for_each(|message| input.send(message))
                });
            match fed {
                Ok(()) => debug!(pages = pages.len(), "fed the bundle child"),
                Err(err) => debug!(%err, "stopped feeding the bundle child"),
            }
        })
    }

    /// A `didOpen` of `page`'s synthesized text, or `None` once it is fed.
    ///
    /// Also `None` for a page with no file on disk (one `auto_index`
    /// synthesizes): an overlay-only dependency of a failing compile sends
    /// tinymist into a continuous recompile loop, and tinymist reports every
    /// bundle compile as failed. The bundle child then fails to find the page.
    fn open(&mut self, project: &RheoProject, docs: &OpenDocuments, page: &str) -> Option<Value> {
        if self.versions.contains_key(page) || !project.page_path(page).is_file() {
            return None;
        }
        let text = Self::text(project, docs, page)?;
        self.versions.insert(page.to_string(), 0);
        Some(
            json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": {"uri": Self::uri(&project.page_path(page)), "languageId": "typst",
                "version": 0, "text": text}}}),
        )
    }

    /// `page`'s current synthesized text (opened, if not yet fed), then a
    /// nudge of the main so tinymist compiles it.
    fn refresh(&mut self, project: &RheoProject, docs: &OpenDocuments, page: &str) -> Vec<Value> {
        let mut out: Vec<Value> = self.open(project, docs, page).into_iter().collect();
        if out.is_empty()
            && let Some(text) = Self::text(project, docs, page)
        {
            let version = self.versions.entry(page.to_string()).or_default();
            *version += 1;
            out.push(Self::change(&project.page_path(page), *version, text));
        }
        out.extend(self.nudge(project));
        out
    }

    /// Changes the bundle main so tinymist recompiles with every overlay sent
    /// since: it ignores an overlay update for a file outside its last
    /// compile's dependencies, and pinning alone may not compile at all. The
    /// first nudge opens the main.
    fn nudge(&mut self, project: &RheoProject) -> Vec<Value> {
        let main = project.bundle_main();
        let text = project.bundle().text;
        let mut out = Vec::new();
        let version = match self.main_version {
            Some(version) => version + 1,
            None => {
                out.push(
                    json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
                    "textDocument": {"uri": Self::uri(&main), "languageId": "typst",
                        "version": 0, "text": text}}}),
                );
                1
            }
        };
        self.main_version = Some(version);
        out.push(Self::change(
            &main,
            version,
            format!("{text}\n// rheo lsp: {version}\n"),
        ));
        out
    }

    fn change(path: &Path, version: i64, text: String) -> Value {
        json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": Self::uri(path), "version": version},
            "contentChanges": [{"text": text}]}})
    }

    fn text(project: &RheoProject, docs: &OpenDocuments, page: &str) -> Option<String> {
        project
            .synthesize_text(page, docs.author_text(page))
            .inspect_err(|err| warn!(page, %err, "could not synthesize a page for the bundle"))
            .ok()
    }

    /// `path` as a `file://` URI, percent-encoding all but unreserved bytes.
    fn uri(path: &Path) -> String {
        let mut uri = String::from("file://");
        for byte in path.to_string_lossy().bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                    uri.push(byte as char)
                }
                _ => uri.push_str(&format!("%{byte:02X}")),
            }
        }
        uri
    }
}

/// Which half of the two-child design a child serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Compiles the page being edited; its diagnostics and replies are the
    /// ones the editor sees.
    Page,
    /// Compiles the synthesized bundle root, the only place cross-page labels
    /// exist. Nothing it says reaches the editor.
    Bundle,
}

impl Role {
    fn speaks_to_editor(self) -> bool {
        self == Role::Page
    }

    /// The `initializationOptions` rheo adds for this child: `typstExtraArgs`
    /// carries `--input rheo-version=...` so tinymist's world matches a build's.
    /// The bundle child compiles to Typst's bundle target, which needs both
    /// features, each as its own flag.
    fn initialize_options(self) -> Value {
        let version = [
            "--input",
            concat!("rheo-version=", env!("CARGO_PKG_VERSION")),
        ];
        match self {
            Role::Page => json!({"typstExtraArgs": version}),
            Role::Bundle => json!({
                "exportTarget": "bundle",
                "typstExtraArgs": [version[0], version[1],
                    "--features", "bundle", "--features", "html"],
            }),
        }
    }

    /// Merges this role's options into an `initialize` request's
    /// `initializationOptions`, keeping whatever the editor sent: arrays are
    /// extended, any other value is replaced.
    fn rewrite_initialize(self, request: &mut Value) {
        let Some(params) = request.get_mut("params").and_then(Value::as_object_mut) else {
            return;
        };
        let options = params.entry("initializationOptions").or_insert(Value::Null);
        if !options.is_object() {
            *options = json!({});
        }
        let (Some(options), Value::Object(ours)) =
            (options.as_object_mut(), self.initialize_options())
        else {
            return;
        };
        for (key, value) in ours {
            match (options.get_mut(&key), value) {
                (Some(Value::Array(theirs)), Value::Array(extra)) => theirs.extend(extra),
                (_, value) => {
                    options.insert(key, value);
                }
            }
        }
    }
}

/// One spawned `tinymist lsp` subprocess and its three pipes.
struct TinymistChild {
    role: Role,
    process: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
    stderr: ChildStderr,
}

impl TinymistChild {
    fn spawn(role: Role) -> Result<Self> {
        let mut process = Command::new("tinymist")
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => RheoError::ProjectConfig {
                    message: "`tinymist` was not found on PATH; `rheo lsp` proxies it".into(),
                },
                _ => RheoError::io(err, format!("spawning the {role:?} `tinymist lsp`")),
            })?;
        debug!(pid = process.id(), ?role, "spawned tinymist");
        let pipe = || io::Error::other("tinymist spawned without a piped stdio stream");
        let io_err = |err| RheoError::io(err, "taking tinymist's pipes");
        Ok(Self {
            role,
            stdin: process.stdin.take().ok_or_else(pipe).map_err(io_err)?,
            stdout: process.stdout.take().ok_or_else(pipe).map_err(io_err)?,
            stderr: process.stderr.take().ok_or_else(pipe).map_err(io_err)?,
            process,
        })
    }

    fn kill(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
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
            role,
            process,
            stdin,
            mut stdout,
            mut stderr,
        } = self;
        let out = editor_out.clone();
        let session = session.clone();
        let stdout_pump = thread::spawn(move || -> io::Result<()> {
            while let Some(message) = Framing::read_message(&mut stdout)? {
                if !role.speaks_to_editor() || ChildInput::is_own_reply(&message) {
                    continue;
                }
                let message = session.lock().editor_message(message);
                if let Some(message) = message {
                    out.send(&message)?;
                }
            }
            Ok(())
        });
        let mut err = editor_err.clone();
        let stderr_drain = thread::spawn(move || io::copy(&mut stderr, &mut err).map(|_| ()));
        let running = RunningChild {
            role,
            process,
            threads: [stdout_pump, stderr_drain],
        };
        let input = ChildInput {
            role,
            stdin: Arc::new(Mutex::new(stdin)),
            next_id: Arc::new(AtomicU64::new(0)),
        };
        (running, input)
    }
}

/// A child whose output threads are running.
struct RunningChild {
    role: Role,
    process: Child,
    threads: [JoinHandle<io::Result<()>>; 2],
}

impl RunningChild {
    /// Waits for the child, then joins its output threads, which end on their
    /// own once its pipes close.
    fn finish(mut self) -> Result<()> {
        let role = self.role;
        let status = self
            .process
            .wait()
            .map_err(|err| RheoError::io(err, format!("waiting for the {role:?} tinymist")))?;
        debug!(?role, %status, "tinymist exited");
        for thread in self.threads {
            thread
                .join()
                .expect("tinymist output thread panicked")
                .map_err(|err| RheoError::io(err, "proxying LSP traffic"))?;
        }
        if !status.success() {
            return Err(RheoError::ProjectConfig {
                message: format!("the {role:?} tinymist exited with {status}"),
            });
        }
        Ok(())
    }
}

/// A child's stdin, shared between the editor pump and requests the proxy
/// makes on its own behalf.
#[derive(Clone)]
struct ChildInput {
    role: Role,
    stdin: Arc<Mutex<ChildStdin>>,
    next_id: Arc<AtomicU64>,
}

impl ChildInput {
    /// Prefix of the string ids the proxy gives its own requests, so their
    /// replies are never forwarded to an editor that did not ask.
    const OWN_ID_PREFIX: &'static str = "rheo-lsp:";

    /// Forwards an editor message, giving `initialize` this child's options.
    fn send_editor(&self, message: &Value) -> io::Result<()> {
        if message.get("method").and_then(Value::as_str) == Some("initialize") {
            let mut message = message.clone();
            self.role.rewrite_initialize(&mut message);
            return self.send(&message);
        }
        self.send(message)
    }

    fn send(&self, message: &Value) -> io::Result<()> {
        let mut stdin = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
        Framing::write_message(&mut *stdin, message)
    }

    /// Pins the child's entrypoint to `main`, which must exist on disk: an
    /// overlay-only main (or import) in a failing compile sends tinymist into
    /// a continuous recompile loop (`docs/lsp/spikes/tinymist-recompile-loop.md`).
    fn pin_main(&self, main: &Path) -> io::Result<()> {
        if !main.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("refusing to pin {}: not a file on disk", main.display()),
            ));
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": format!("{}{id}", Self::OWN_ID_PREFIX),
            "method": "workspace/executeCommand",
            "params": {"command": "tinymist.pinMain", "arguments": [main]},
        }))
    }

    /// Whether `message` is a reply to one of the proxy's own requests.
    fn is_own_reply(message: &Value) -> bool {
        message.get("method").is_none()
            && message
                .get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| id.starts_with(Self::OWN_ID_PREFIX))
    }
}

/// A value several threads share. For a writer, [`Shared::send`] holds the
/// lock for a whole framed message, so two children's output never
/// interleaves inside one; plain [`Write`] locks per call, which is enough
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

/// Where every file the children are pointed at but that has no place in the
/// author's tree lives: the bundle child's pinned main, and anything rheo
/// synthesizes for it to import. tinymist must see these on disk, not as
/// overlays (see [`ChildInput::pin_main`]). Removed when dropped.
enum ShadowRoot {
    /// A rheo project, holding rheo's support files while it is open.
    Project(Box<RheoProject>),
    /// No usable rheo project: a private directory with an empty placeholder
    /// main, so the proxy behaves like bare tinymist.
    Temp(TempDir),
}

impl ShadowRoot {
    const PLACEHOLDER_MAIN: &'static str = "rheo_spine.typ";

    /// Opens the project at `project_root`, falling back to a private
    /// placeholder when there is none or it fails to load.
    fn create(project_root: Option<&Path>) -> Result<Self> {
        if let Some(root) = project_root {
            match RheoProject::open(root) {
                Ok(project) => return Ok(Self::Project(Box::new(project))),
                Err(err) => {
                    warn!(root = %root.display(), %err, "could not open the rheo project; proxying tinymist without it")
                }
            }
        }
        let ctx = |err| RheoError::io(err, "creating the language server's shadow root");
        let dir = tempfile::Builder::new()
            .prefix("rheo-lsp-")
            .tempdir()
            .map_err(ctx)?;
        std::fs::write(dir.path().join(Self::PLACEHOLDER_MAIN), "").map_err(ctx)?;
        debug!(path = %dir.path().display(), "created shadow root");
        Ok(Self::Temp(dir))
    }

    /// The bundle child's main; a real file on disk while `self` lives.
    fn bundle_main(&self) -> PathBuf {
        match self {
            Self::Project(project) => project.bundle_main(),
            Self::Temp(dir) => dir.path().join(Self::PLACEHOLDER_MAIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tinymist_on_path() -> bool {
        Command::new("tinymist").arg("--version").output().is_ok()
    }

    /// Runs a whole session (`initialize` with `init`, `initialized`,
    /// `shutdown`, `exit`) through a live proxy, calling `on_initialize` once
    /// `initialize` is answered; returns every reply the editor saw.
    fn drive_session(init: Value, on_initialize: impl FnOnce()) -> Vec<Value> {
        let proxy = TinymistProxy::spawn(None).expect("spawn proxy");
        let pids = [proxy.page.process.id(), proxy.bundle.process.id()];
        assert_ne!(pids[0], pids[1]);

        let (editor_in, mut to_proxy) = io::pipe().unwrap();
        let (mut from_proxy, editor_out) = io::pipe().unwrap();
        let (tx, incoming) = std::sync::mpsc::channel();
        thread::spawn(move || {
            while let Some(message) = Framing::read_message(&mut from_proxy).unwrap() {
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
        for pid in pids {
            assert!(
                !Path::new(&format!("/proc/{pid}")).exists(),
                "tinymist {pid} was not waited on"
            );
        }
        // Anything left over arrived after the shutdown reply.
        replies.extend(incoming.iter().filter(|m| m.get("method").is_none()));
        replies
    }

    #[test]
    fn supervises_two_children_and_answers_each_request_once() {
        if !tinymist_on_path() {
            eprintln!("skipping: `tinymist` is not on PATH");
            return;
        }
        let init = json!({"processId": null, "rootUri": null, "capabilities": {}});
        let replies = drive_session(init, || {});
        for id in [1, 2] {
            let count = replies.iter().filter(|m| m["id"] == json!(id)).count();
            assert_eq!(count, 1, "expected one reply to request {id}: {replies:?}");
        }
        assert!(
            !replies.iter().any(ChildInput::is_own_reply),
            "a reply to the proxy's own pin reached the editor: {replies:?}"
        );
    }

    #[test]
    fn initialize_opens_the_project_its_root_uri_names() {
        if !tinymist_on_path() {
            eprintln!("skipping: `tinymist` is not on PATH");
            return;
        }
        let (_tmp, root) = project_dir();
        let main = root.join(".rheo-lsp.typ");
        let init = json!({"processId": null, "rootUri": format!("file://{}", root.display()),
            "capabilities": {}});
        drive_session(init, || assert!(main.is_file(), "project not opened"));
        assert!(!main.exists(), "bundle main outlived the proxy");
        assert!(
            !root.join(".rheo").exists(),
            "support files outlived the proxy"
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
        assert!(matches!(session.shadow, Some(ShadowRoot::Temp(_))));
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
    fn project_shadow_root_pins_the_project_bundle_main() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let toml = format!(
            "version = \"{}\"\ncontent_dir = \"content\"\n",
            env!("CARGO_PKG_VERSION")
        );
        std::fs::write(root.join("rheo.toml"), toml).unwrap();
        std::fs::create_dir_all(root.join("content")).unwrap();
        std::fs::write(root.join("content/a.typ"), "= A\n").unwrap();

        let shadow = ShadowRoot::create(Some(&root)).unwrap();
        let main = shadow.bundle_main();
        assert_eq!(main, root.join(".rheo-lsp.typ"));
        assert!(main.is_file());
        drop(shadow);
        assert!(!main.exists());
        assert!(!root.join(".rheo").exists());
    }

    #[test]
    fn unloadable_project_falls_back_to_a_placeholder() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("rheo.toml"), "not = [valid").unwrap();
        let shadow = ShadowRoot::create(Some(tmp.path())).unwrap();
        assert!(matches!(shadow, ShadowRoot::Temp(_)));
        assert!(shadow.bundle_main().is_file());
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
    fn initialize_adds_version_input_for_both_roles() {
        for role in [Role::Page, Role::Bundle] {
            let mut request = initialize(Value::Null);
            role.rewrite_initialize(&mut request);
            let args = &request["params"]["initializationOptions"]["typstExtraArgs"];
            assert_eq!(args.as_array().unwrap()[..2], version_args()[..]);
            let mut bare = json!({"method": "initialize"});
            role.rewrite_initialize(&mut bare);
            assert_eq!(bare, json!({"method": "initialize"}));
        }
    }

    #[test]
    fn only_the_bundle_child_compiles_to_the_bundle_target() {
        let mut page = initialize(Value::Null);
        Role::Page.rewrite_initialize(&mut page);
        let options = &page["params"]["initializationOptions"];
        assert_eq!(options["typstExtraArgs"], json!(version_args()));
        assert!(options.get("exportTarget").is_none());

        let mut bundle = initialize(json!({"exportTarget": "html"}));
        Role::Bundle.rewrite_initialize(&mut bundle);
        let options = &bundle["params"]["initializationOptions"];
        assert_eq!(options["exportTarget"], "bundle");
        let mut expected = version_args();
        expected.extend(["--features", "bundle", "--features", "html"].map(|a| json!(a)));
        assert_eq!(options["typstExtraArgs"], json!(expected));
    }

    /// A session in a project of `content/a.typ` and `content/b.typ`, with
    /// `a.typ` open in the editor holding unsaved text.
    fn two_pages_one_edited() -> (tempfile::TempDir, PathBuf, EditorSession) {
        let (tmp, root) = project_dir();
        std::fs::write(root.join("content/b.typ"), "= B\n").unwrap();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        let mut open = did_open(&format!("file://{}", root.join("content/a.typ").display()));
        open["params"]["textDocument"]["text"] = json!("= Edited\n");
        session.page_message(&open).unwrap();
        (tmp, root, session)
    }

    /// Every message [`BundleFeed::spawn`] would send after the pin.
    fn initial_feed(session: &mut EditorSession) -> Vec<Value> {
        let mut out: Vec<Value> = session
            .bundle_pages()
            .iter()
            .filter_map(|page| session.bundle_open(page))
            .collect();
        out.extend(session.bundle_nudge());
        out
    }

    fn sent_to(messages: &[Value], method: &str, path: &Path) -> Vec<Value> {
        let uri = format!("file://{}", path.display());
        messages
            .iter()
            .filter(|m| m["method"] == method && m["params"]["textDocument"]["uri"] == uri)
            .cloned()
            .collect()
    }

    #[test]
    fn bundle_child_is_fed_every_page_with_open_pages_from_the_editor() {
        let (_tmp, root, mut session) = two_pages_one_edited();
        let feed = initial_feed(&mut session);
        let opens: Vec<_> = feed
            .iter()
            .filter(|m| m["method"] == "textDocument/didOpen")
            .collect();
        assert_eq!(opens.len(), 3, "two pages and the main: {feed:?}");

        let text = |path: &str| {
            let open = sent_to(&feed, "textDocument/didOpen", &root.join(path));
            assert_eq!(open.len(), 1, "{path}");
            open[0]["params"]["textDocument"]["text"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let a = text("content/a.typ");
        assert!(a.contains("= Edited") && !a.contains("= A\n"), "{a}");
        assert!(a.contains("rheo-context"), "{a}");
        let b = text("content/b.typ");
        assert!(b.contains("= B") && b.contains("rheo-context"), "{b}");

        let main = root.join(".rheo-lsp.typ");
        assert_eq!(
            text(".rheo-lsp.typ"),
            std::fs::read_to_string(&main).unwrap()
        );
        let nudge = sent_to(&feed, "textDocument/didChange", &main);
        assert_eq!(
            nudge.len(),
            1,
            "the main is changed once to force a compile"
        );
        assert_eq!(feed.last(), nudge.last());
        assert!(
            initial_feed(&mut session)
                .iter()
                .all(|m| m["method"] != "textDocument/didOpen")
        );
    }

    #[test]
    fn bundle_child_gets_a_page_again_on_save_not_on_change() {
        let (_tmp, root, mut session) = two_pages_one_edited();
        initial_feed(&mut session);
        let uri = format!("file://{}", root.join("content/a.typ").display());
        let change = json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {
            "textDocument": {"uri": uri, "version": 2}, "contentChanges": [{"text": "= Saved\n"}]}});
        session.page_message(&change).unwrap();
        assert_eq!(session.bundle_messages(&change), Some(Vec::new()));

        let save = json!({"jsonrpc": "2.0", "method": "textDocument/didSave",
            "params": {"textDocument": {"uri": uri}}});
        let sent = session.bundle_messages(&save).unwrap();
        let page = sent_to(&sent, "textDocument/didChange", &root.join("content/a.typ"));
        let text = page[0]["params"]["contentChanges"][0]["text"]
            .as_str()
            .unwrap();
        assert!(
            text.contains("= Saved") && text.contains("rheo-context"),
            "{text}"
        );
        assert_eq!(page[0]["params"]["textDocument"]["version"], 1);
        let main = sent_to(&sent, "textDocument/didChange", &root.join(".rheo-lsp.typ"));
        assert_eq!(main[0]["params"]["textDocument"]["version"], 2);
        assert_eq!(sent.len(), 2);

        let elsewhere = json!({"method": "textDocument/didSave",
            "params": {"textDocument": {"uri": format!("file://{}", root.join("rheo.toml").display())}}});
        assert_eq!(session.bundle_messages(&elsewhere), None);
    }

    #[test]
    fn pages_with_nothing_on_disk_are_not_fed() {
        let (_tmp, root) = project_dir();
        std::fs::create_dir_all(root.join("content/ch")).unwrap();
        std::fs::write(root.join("content/ch/b.typ"), "= B\n").unwrap();
        let mut session = EditorSession::new(None);
        let init = json!({"rootUri": format!("file://{}", root.display())});
        session.initialize(Some(&init)).unwrap();
        assert!(session.bundle_pages().contains(&"ch/index.typ".to_string()));
        let feed = initial_feed(&mut session);
        assert!(
            sent_to(
                &feed,
                "textDocument/didOpen",
                &root.join("content/ch/index.typ")
            )
            .is_empty()
        );
        assert_eq!(
            sent_to(
                &feed,
                "textDocument/didOpen",
                &root.join("content/ch/b.typ")
            )
            .len(),
            1
        );
    }

    #[test]
    fn bundle_uris_percent_encode_reserved_bytes() {
        assert_eq!(
            BundleFeed::uri(Path::new("/a b/c%é.typ")),
            "file:///a%20b/c%25%C3%A9.typ"
        );
    }

    #[test]
    fn initialize_keeps_editor_options_and_extends_extra_args() {
        let mut request = initialize(json!({"theme": "dark", "typstExtraArgs": ["--root", "/x"]}));
        Role::Page.rewrite_initialize(&mut request);
        let options = &request["params"]["initializationOptions"];
        assert_eq!(options["theme"], "dark");
        let mut expected = vec![json!("--root"), json!("/x")];
        expected.extend(version_args());
        assert_eq!(options["typstExtraArgs"], json!(expected));
        assert_eq!(request["params"]["rootUri"], Value::Null);
    }

    #[test]
    fn own_replies_are_recognized() {
        assert!(ChildInput::is_own_reply(
            &json!({"jsonrpc": "2.0", "id": "rheo-lsp:0", "result": null})
        ));
        assert!(!ChildInput::is_own_reply(
            &json!({"jsonrpc": "2.0", "id": 0, "result": null})
        ));
        assert!(!ChildInput::is_own_reply(
            &json!({"jsonrpc": "2.0", "id": "rheo-lsp:0", "method": "window/showMessage"})
        ));
    }
}
