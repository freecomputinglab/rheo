//! The router `rheo lsp` runs for the editor: one child `rheo lsp` per rheo
//! project under the workspace, started the first time a document in that
//! project is seen, with every message forwarded to the child its document
//! belongs to. Each child is the single-project proxy, unchanged.
//!
//! The child started first, for the editor's own `initialize`, is the
//! default child: it answers that `initialize`, and gets every message that
//! names no document or a document outside any project. Ids and progress
//! tokens the children originate are made unique per child on their way to
//! the editor, and restored on the way back.

use super::framing::{Frame, Framing};
use super::root::ProjectRoot;
use super::uri::FileUri;
use rheo_core::{Result, RheoError};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{self, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

/// Set in a child's environment: that `rheo lsp` serves one project instead
/// of routing, which keeps the router from starting itself recursively.
pub const CHILD_ENV: &str = "RHEO_LSP_CHILD";

/// The id of the `initialize` the router sends a project child itself.
const INIT_ID: &str = "rheo-router-init";
/// Prefix of the ids of requests the router sends every child at once.
const FAN_PREFIX: &str = "rheo-router-fan:";
/// The index of the default child, always the first started.
const DEFAULT: usize = 0;
/// How long the children get to exit on their own before they are killed.
const CHILD_GRACE: Duration = Duration::from_secs(5);
/// JSON-RPC `InternalError`, for requests whose child exited unanswered.
const INTERNAL_ERROR: i64 = -32603;

/// One input to the router's loop, from the editor or a child's stdout.
enum Event {
    Editor(Frame),
    EditorGone,
    Child(usize, Frame),
    ChildGone(usize),
}

/// Whether the router's loop goes on after an event.
enum Flow {
    Continue,
    Stop,
}

/// Runs the router on this process's stdio until the editor sends `exit` or
/// closes its input; every child is ended before it returns.
pub fn run() -> Result<()> {
    info!("starting the rheo language server router");
    let (events, inbox) = mpsc::channel();
    let editor = events.clone();
    // Blocks on stdin until EOF; the process exiting ends it otherwise.
    thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        loop {
            match Framing::read_frame(&mut stdin) {
                Ok(Some(frame)) => {
                    if editor.send(Event::Editor(frame)).is_err() {
                        return;
                    }
                }
                Ok(None) => break,
                Err(err) => {
                    warn!(%err, "could not read from the editor");
                    break;
                }
            }
        }
        let _ = editor.send(Event::EditorGone);
    });
    let mut router = Router::new(io::stdout(), events);
    // The router holds a sender itself, so the loop ends on `Flow::Stop`
    // rather than on a disconnected channel.
    while let Ok(event) = inbox.recv() {
        match router.handle(event) {
            Ok(Flow::Continue) => {}
            Ok(Flow::Stop) => break,
            Err(err) => return Err(RheoError::io(err, "routing LSP traffic")),
        }
    }
    Ok(())
}

/// The project key of a document: the root of the rheo project holding it,
/// or `None` outside any project or for a URI that is not `file://`.
fn document_key(uri: &str) -> Option<PathBuf> {
    FileUri::to_path(uri).and_then(|path| ProjectRoot::find(&path))
}

/// The workspace an `initialize` names: `rootUri`, else `rootPath`, else the
/// first workspace folder — the order a child reads them in.
fn editor_workspace(params: &Value) -> Option<PathBuf> {
    let field = |key| params.pointer(key).and_then(Value::as_str);
    field("/rootUri")
        .and_then(FileUri::to_path)
        .or_else(|| field("/rootPath").map(PathBuf::from))
        .or_else(|| field("/workspaceFolders/0/uri").and_then(FileUri::to_path))
}

/// The `file://` URI of `path`, percent-encoding all but unreserved bytes and `/`.
fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// The editor's `initialize` params with every workspace field naming `root`,
/// for a project child.
fn project_initialize(params: &Value, root: &Path) -> Value {
    let mut params = match params {
        Value::Object(map) => map.clone(),
        _ => serde_json::Map::new(),
    };
    let uri = file_uri(root);
    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| uri.clone());
    params.insert("rootUri".into(), json!(uri));
    params.insert("rootPath".into(), json!(root.to_string_lossy()));
    params.insert(
        "workspaceFolders".into(),
        json!([{"uri": uri, "name": name}]),
    );
    Value::Object(params)
}

/// `value` made unique to `child`: `"<child>:<value>"`, numbers stringified.
fn prefixed(child: usize, value: &Value) -> Value {
    match value {
        Value::String(s) => json!(format!("{child}:{s}")),
        other => json!(format!("{child}:{other}")),
    }
}

/// Prefixes the registration ids of a `client/registerCapability` or
/// `client/unregisterCapability` request from `child`, so two children's
/// registrations of the same id do not replace each other in the editor.
fn prefix_registrations(child: usize, message: &mut Value) {
    // `unregisterations` is the LSP spec's own spelling.
    for key in ["/params/registrations", "/params/unregisterations"] {
        let Some(list) = message.pointer_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        for registration in list {
            if let Some(id) = registration.get_mut("id") {
                *id = prefixed(child, id);
            }
        }
    }
}

/// The work-done progress tokens children created with
/// `window/workDoneProgress/create`, prefixed per child. Tokens a child did
/// not create — the editor's own `workDoneToken`s — pass through unchanged.
#[derive(Default)]
struct Tokens {
    /// `(child, serialized original)` to the prefixed token.
    outgoing: HashMap<(usize, String), Value>,
    /// Serialized prefixed token to `(child, original)`.
    incoming: HashMap<String, (usize, Value)>,
}

impl Tokens {
    /// Records `token`, created by `child`, and returns its prefixed form.
    fn create(&mut self, child: usize, token: &Value) -> Value {
        let unique = prefixed(child, token);
        self.outgoing
            .insert((child, token.to_string()), unique.clone());
        self.incoming
            .insert(unique.to_string(), (child, token.clone()));
        unique
    }

    /// The prefixed form of `token` from `child`, if `child` created it.
    fn outgoing(&self, child: usize, token: &Value) -> Option<Value> {
        self.outgoing.get(&(child, token.to_string())).cloned()
    }

    /// The child and original token behind a prefixed token from the editor.
    fn incoming(&self, token: &Value) -> Option<(usize, Value)> {
        self.incoming.get(&token.to_string()).cloned()
    }

    /// Forgets every token of `child`.
    fn forget(&mut self, child: usize) {
        self.outgoing.retain(|(owner, _), _| *owner != child);
        self.incoming.retain(|_, (owner, _)| *owner != child);
    }
}

/// What a request sent to every child at once is for.
enum FanKind {
    Symbols,
    Shutdown,
}

/// A request sent to every live child, answered to the editor once each has
/// answered or exited.
struct FanOut {
    editor_id: Value,
    kind: FanKind,
    waiting: HashSet<usize>,
    results: Vec<Value>,
    answered: bool,
}

impl FanOut {
    /// The editor's response: symbol arrays concatenated (`null` if no child
    /// returned one), or `null` for `shutdown`.
    fn response(&self) -> Value {
        let result = match self.kind {
            FanKind::Symbols if self.answered => json!(self.results),
            _ => Value::Null,
        };
        json!({"jsonrpc": "2.0", "id": self.editor_id, "result": result})
    }
}

/// One child `rheo lsp`. Dead once `process` is `None`.
struct Slot {
    /// The project root it serves, or `None` for a default child outside
    /// any project.
    key: Option<PathBuf>,
    process: Option<Child>,
    stdin: Option<ChildStdin>,
    /// Whether its `initialize` has been answered; until then messages for
    /// it wait in `queue`.
    ready: bool,
    queue: Vec<Frame>,
}

impl Slot {
    fn is_alive(&self) -> bool {
        self.process.is_some()
    }

    /// Sends `frame` once the child is initialized; dropped if it is dead.
    fn send(&mut self, frame: Frame) {
        if !self.is_alive() {
            return;
        }
        if self.ready {
            self.write(&frame);
        } else {
            self.queue.push(frame);
        }
    }

    /// Writes `frame` now. A write error means the child is going; its
    /// stdout pump reports that.
    fn write(&mut self, frame: &Frame) {
        let Some(stdin) = self.stdin.as_mut() else {
            return;
        };
        let written = match frame {
            Frame::Message(message) => Framing::write_message(stdin, message),
            Frame::Raw(body) => Framing::write_raw(stdin, body),
        };
        if let Err(err) = written {
            debug!(%err, "could not write to a rheo lsp child");
        }
    }

    /// Marks the child initialized: sends `initialized`, then everything queued.
    fn mark_ready(&mut self) {
        self.ready = true;
        self.write(&Frame::Message(
            json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        ));
        for frame in std::mem::take(&mut self.queue) {
            self.write(&frame);
        }
    }

    /// Kills and reaps the child, if alive, and closes its stdin.
    fn end(&mut self) {
        self.stdin = None;
        self.queue.clear();
        if let Some(mut process) = self.process.take() {
            let _ = process.kill();
            let _ = process.wait();
        }
    }
}

/// The router's state, owned by its loop. Ends every child when dropped.
struct Router<W: Write> {
    editor: W,
    /// Cloned into each child's stdout pump.
    events: Sender<Event>,
    children: Vec<Slot>,
    /// The editor's `initialize` params, copied into each project child's.
    init: Option<Value>,
    /// Project roots whose child could not be started; not retried.
    failed: HashSet<PathBuf>,
    /// The child each pending editor request went to, by serialized id.
    pending: HashMap<String, usize>,
    /// Router id of each pending child request to the editor, to the child
    /// and its own id.
    server_requests: HashMap<String, (usize, Value)>,
    next_server_request: u64,
    tokens: Tokens,
    fans: HashMap<String, FanOut>,
    next_fan: u64,
    /// The child the last document request went to: `*/resolve` and
    /// `workspace/executeCommand` follow on from what it answered.
    last_document_child: usize,
}

impl<W: Write> Router<W> {
    fn new(editor: W, events: Sender<Event>) -> Self {
        Self {
            editor,
            events,
            children: Vec::new(),
            init: None,
            failed: HashSet::new(),
            pending: HashMap::new(),
            server_requests: HashMap::new(),
            next_server_request: 0,
            tokens: Tokens::default(),
            fans: HashMap::new(),
            next_fan: 0,
            last_document_child: DEFAULT,
        }
    }

    fn handle(&mut self, event: Event) -> io::Result<Flow> {
        match event {
            Event::Editor(frame) => self.editor_frame(frame),
            Event::EditorGone => Ok(Flow::Stop),
            Event::Child(child, frame) => {
                self.child_frame(child, frame)?;
                Ok(Flow::Continue)
            }
            Event::ChildGone(child) => {
                self.child_gone(child)?;
                Ok(Flow::Continue)
            }
        }
    }

    fn send_editor(&mut self, message: &Value) -> io::Result<()> {
        Framing::write_message(&mut self.editor, message)
    }

    /// Starts a child serving `key` in `dir`, with a pump forwarding its
    /// stdout into the router's loop.
    fn spawn_child(&mut self, key: Option<PathBuf>, dir: &Path) -> io::Result<usize> {
        let mut process = Command::new(std::env::current_exe()?)
            .arg("lsp")
            .env(CHILD_ENV, "1")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let pipe = || io::Error::other("rheo lsp child spawned without piped stdio");
        let stdin = process.stdin.take().ok_or_else(pipe)?;
        let stdout = process.stdout.take().ok_or_else(pipe)?;
        let index = self.children.len();
        info!(child = index, pid = process.id(), dir = %dir.display(), "started a rheo lsp child");
        let events = self.events.clone();
        thread::spawn(move || pump(index, stdout, events));
        self.children.push(Slot {
            key,
            process: Some(process),
            stdin: Some(stdin),
            ready: true,
            queue: Vec::new(),
        });
        Ok(index)
    }

    /// Starts the default child for the editor's first message, keyed by the
    /// project at or above the workspace it names, else the working directory.
    fn start(&mut self, first: &Frame) -> io::Result<()> {
        if let Frame::Message(message) = first
            && message.get("method").and_then(Value::as_str) == Some("initialize")
        {
            self.init = message.get("params").cloned();
        }
        let workspace = self.init.as_ref().and_then(editor_workspace);
        let cwd = std::env::current_dir()?;
        let key = ProjectRoot::find(workspace.as_deref().unwrap_or(&cwd));
        let dir = workspace.filter(|dir| dir.is_dir()).unwrap_or(cwd);
        self.spawn_child(key, &dir)?;
        Ok(())
    }

    /// Starts the child for the project at `root` and sends it its own
    /// `initialize`; it is ready once that is answered.
    fn spawn_project(&mut self, root: PathBuf) -> io::Result<usize> {
        let index = self.spawn_child(Some(root.clone()), &root)?;
        let params = project_initialize(self.init.as_ref().unwrap_or(&json!({})), &root);
        let slot = &mut self.children[index];
        slot.ready = false;
        slot.write(&Frame::Message(json!({"jsonrpc": "2.0", "id": INIT_ID,
            "method": "initialize", "params": params})));
        Ok(index)
    }

    /// The live child for the document at `uri`, started if its project has
    /// none yet; the default child outside any project.
    fn child_for_uri(&mut self, uri: &str) -> usize {
        let Some(root) = document_key(uri) else {
            return DEFAULT;
        };
        if let Some(index) = self.live_child(&root) {
            return index;
        }
        if self.failed.contains(&root) {
            return DEFAULT;
        }
        match self.spawn_project(root.clone()) {
            Ok(index) => index,
            Err(err) => {
                warn!(root = %root.display(), %err, "could not start a rheo lsp child; using the default one");
                self.failed.insert(root);
                DEFAULT
            }
        }
    }

    /// The live child serving `root`, the default child first.
    fn live_child(&self, root: &Path) -> Option<usize> {
        self.children
            .iter()
            .position(|slot| slot.is_alive() && slot.key.as_deref() == Some(root))
    }

    fn live_children(&self) -> Vec<usize> {
        (0..self.children.len())
            .filter(|&index| self.children[index].is_alive())
            .collect()
    }

    /// Sends `message` to `child`, remembering it as the owner of the
    /// request if `message` is one.
    fn send_to(&mut self, child: usize, message: Value) {
        if let (Some(id), Some(_)) = (message.get("id"), message.get("method")) {
            self.pending.insert(id.to_string(), child);
        }
        self.children[child].send(Frame::Message(message));
    }

    fn send_to_all(&mut self, message: &Value) {
        for child in self.live_children() {
            self.children[child].send(Frame::Message(message.clone()));
        }
    }

    fn editor_frame(&mut self, frame: Frame) -> io::Result<Flow> {
        if self.children.is_empty() {
            self.start(&frame)?;
        }
        let Frame::Message(message) = frame else {
            self.children[DEFAULT].send(frame);
            return Ok(Flow::Continue);
        };
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            if let Some(id) = message.get("id") {
                let id = id.clone();
                self.editor_response(&id, message);
            } else {
                self.children[DEFAULT].send(Frame::Message(message));
            }
            return Ok(Flow::Continue);
        };
        match method {
            "exit" => {
                self.send_to_all(&message);
                return Ok(Flow::Stop);
            }
            "shutdown" => self.fan_out(message, FanKind::Shutdown)?,
            "workspace/symbol" => self.fan_out(message, FanKind::Symbols)?,
            "workspace/didChangeConfiguration" => self.send_to_all(&message),
            "workspace/didChangeWatchedFiles" => self.split_watched_files(&message),
            "$/cancelRequest" => {
                let owner = message
                    .pointer("/params/id")
                    .and_then(|id| self.pending.get(&id.to_string()).copied());
                if let Some(child) = owner {
                    self.children[child].send(Frame::Message(message));
                }
            }
            "window/workDoneProgress/cancel" => {
                let owner = message
                    .pointer("/params/token")
                    .and_then(|token| self.tokens.incoming(token));
                if let Some((child, token)) = owner {
                    let mut message = message;
                    message["params"]["token"] = token;
                    self.children[child].send(Frame::Message(message));
                }
            }
            _ if method.ends_with("/resolve") || method == "workspace/executeCommand" => {
                let child = if self.children[self.last_document_child].is_alive() {
                    self.last_document_child
                } else {
                    DEFAULT
                };
                self.send_to(child, message);
            }
            _ => {
                let uri = message
                    .pointer("/params/textDocument/uri")
                    .and_then(Value::as_str);
                let child = match uri {
                    Some(uri) => self.child_for_uri(uri),
                    None => DEFAULT,
                };
                if uri.is_some() && message.get("id").is_some() {
                    self.last_document_child = child;
                }
                self.send_to(child, message);
            }
        }
        Ok(Flow::Continue)
    }

    /// Hands the editor's answer to a child's request back to that child,
    /// under the child's own id.
    fn editor_response(&mut self, id: &Value, mut message: Value) {
        let Some(id) = id.as_str() else {
            debug!(%id, "dropping an editor response to no child request");
            return;
        };
        let Some((child, original)) = self.server_requests.remove(id) else {
            debug!(%id, "dropping an editor response to no child request");
            return;
        };
        message["id"] = original;
        self.children[child].send(Frame::Message(message));
    }

    /// Sends a request to every live child under one router id; the editor
    /// is answered once all have answered.
    fn fan_out(&mut self, message: Value, kind: FanKind) -> io::Result<()> {
        let live = self.live_children();
        let fan = FanOut {
            editor_id: message.get("id").cloned().unwrap_or(Value::Null),
            kind,
            waiting: live.iter().copied().collect(),
            results: Vec::new(),
            answered: false,
        };
        if fan.waiting.is_empty() {
            return self.send_editor(&fan.response());
        }
        let id = format!("{FAN_PREFIX}{}", self.next_fan);
        self.next_fan += 1;
        let mut request = message;
        request["id"] = json!(id);
        for child in live {
            self.children[child].send(Frame::Message(request.clone()));
        }
        self.fans.insert(id, fan);
        Ok(())
    }

    /// Sends each child only the watched-file changes inside its project;
    /// changes outside any project go to the default child, and changes in a
    /// project with no child yet are dropped (it reads the disk when it starts).
    fn split_watched_files(&mut self, message: &Value) {
        let Some(changes) = message.pointer("/params/changes").and_then(Value::as_array) else {
            self.children[DEFAULT].send(Frame::Message(message.clone()));
            return;
        };
        let mut by_child: HashMap<usize, Vec<Value>> = HashMap::new();
        for change in changes {
            let key = change
                .get("uri")
                .and_then(Value::as_str)
                .and_then(document_key);
            let child = match key {
                None => Some(DEFAULT),
                Some(root) => self.live_child(&root),
            };
            if let Some(child) = child {
                by_child.entry(child).or_default().push(change.clone());
            }
        }
        for (child, changes) in by_child {
            let mut message = message.clone();
            message["params"]["changes"] = Value::Array(changes);
            self.children[child].send(Frame::Message(message));
        }
    }

    fn child_frame(&mut self, child: usize, frame: Frame) -> io::Result<()> {
        let mut message = match frame {
            Frame::Message(message) => message,
            Frame::Raw(body) => return Framing::write_raw(&mut self.editor, &body),
        };
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let id = message.get("id").cloned();
        match (method, id) {
            (Some(method), Some(id)) => {
                let router_id = format!("c{child}:{}", self.next_server_request);
                self.next_server_request += 1;
                self.server_requests.insert(router_id.clone(), (child, id));
                message["id"] = json!(router_id);
                match method.as_str() {
                    "window/workDoneProgress/create" => {
                        if let Some(token) = message.pointer("/params/token").cloned() {
                            message["params"]["token"] = self.tokens.create(child, &token);
                        }
                    }
                    "client/registerCapability" | "client/unregisterCapability" => {
                        prefix_registrations(child, &mut message);
                    }
                    _ => {}
                }
                self.send_editor(&message)
            }
            (Some(method), None) => {
                if method == "$/progress"
                    && let Some(unique) = message
                        .pointer("/params/token")
                        .and_then(|token| self.tokens.outgoing(child, token))
                {
                    message["params"]["token"] = unique;
                }
                self.send_editor(&message)
            }
            (None, Some(id)) => self.child_response(child, &id, message),
            (None, None) => self.send_editor(&message),
        }
    }

    /// Routes a child's response: its own `initialize` is swallowed, a
    /// fan-out's is collected, and any other goes to the editor.
    fn child_response(&mut self, child: usize, id: &Value, message: Value) -> io::Result<()> {
        if child != DEFAULT && id.as_str() == Some(INIT_ID) && !self.children[child].ready {
            self.children[child].mark_ready();
            return Ok(());
        }
        if let Some(fan_id) = id.as_str().filter(|id| self.fans.contains_key(*id)) {
            let fan_id = fan_id.to_string();
            if let Some(fan) = self.fans.get_mut(&fan_id)
                && fan.waiting.remove(&child)
                && let Some(results) = message.get("result").and_then(Value::as_array)
            {
                fan.answered = true;
                fan.results.extend(results.iter().cloned());
            }
            return self.finish_fan(&fan_id);
        }
        self.pending.remove(&id.to_string());
        self.send_editor(&message)
    }

    /// Answers the editor for the fan-out `id` if no child is still owed.
    fn finish_fan(&mut self, id: &str) -> io::Result<()> {
        if self.fans.get(id).is_some_and(|fan| fan.waiting.is_empty())
            && let Some(fan) = self.fans.remove(id)
        {
            return self.send_editor(&fan.response());
        }
        Ok(())
    }

    /// Retires a child whose stdout closed: fan-outs stop waiting on it, its
    /// pending editor requests are answered with an error, and its requests
    /// to the editor are forgotten. A project child is started again on the
    /// next document in its project; losing the default child ends the router.
    fn child_gone(&mut self, child: usize) -> io::Result<()> {
        let Some(slot) = self.children.get_mut(child) else {
            return Ok(());
        };
        warn!(child, root = ?slot.key, "a rheo lsp child exited");
        slot.end();
        if child == DEFAULT {
            return Err(io::Error::other("the default rheo lsp child exited"));
        }
        if self.last_document_child == child {
            self.last_document_child = DEFAULT;
        }
        self.server_requests.retain(|_, (owner, _)| *owner != child);
        self.tokens.forget(child);
        let owed: Vec<String> = self
            .fans
            .iter_mut()
            .filter_map(|(id, fan)| fan.waiting.remove(&child).then(|| id.clone()))
            .collect();
        for id in owed {
            self.finish_fan(&id)?;
        }
        let orphaned: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, owner)| **owner == child)
            .map(|(id, _)| id.clone())
            .collect();
        for id in orphaned {
            self.pending.remove(&id);
            let Ok(id) = serde_json::from_str::<Value>(&id) else {
                continue;
            };
            self.send_editor(&json!({"jsonrpc": "2.0", "id": id, "error": {
                "code": INTERNAL_ERROR,
                "message": "the rheo language server for this project exited"}}))?;
        }
        Ok(())
    }
}

impl<W: Write> Drop for Router<W> {
    /// Closes every child's stdin, gives them [`CHILD_GRACE`] to exit (so a
    /// child can remove its support files), then kills any still running.
    fn drop(&mut self) {
        for slot in &mut self.children {
            slot.stdin = None;
        }
        let deadline = Instant::now() + CHILD_GRACE;
        for slot in &mut self.children {
            let Some(process) = slot.process.as_mut() else {
                continue;
            };
            while Instant::now() < deadline {
                match process.try_wait() {
                    Ok(Some(_)) | Err(_) => break,
                    Ok(None) => thread::sleep(Duration::from_millis(10)),
                }
            }
            slot.end();
        }
    }
}

/// Forwards a child's stdout into the router's loop until it closes, then
/// reports the child gone. Ends with the child, or once the router is gone.
fn pump(child: usize, stdout: ChildStdout, events: Sender<Event>) {
    let mut stdout = BufReader::new(stdout);
    loop {
        match Framing::read_frame(&mut stdout) {
            Ok(Some(frame)) => {
                if events.send(Event::Child(child, frame)).is_err() {
                    return;
                }
            }
            Ok(None) => break,
            Err(err) => {
                debug!(child, %err, "could not read from a rheo lsp child");
                break;
            }
        }
    }
    let _ = events.send(Event::ChildGone(child));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(dir: &Path) -> PathBuf {
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("rheo.toml"), "").unwrap();
        dir.canonicalize().unwrap()
    }

    #[test]
    fn document_in_a_nested_project_keys_to_its_root() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp.path().join("sites/a"));
        let page = root.join("content/page.typ");
        std::fs::write(&page, "").unwrap();
        assert_eq!(document_key(&file_uri(&page)), Some(root));
    }

    #[test]
    fn document_outside_any_project_keys_to_none() {
        let tmp = tempfile::tempdir().unwrap();
        project(&tmp.path().join("a"));
        let loose = tmp.path().join("loose.typ");
        std::fs::write(&loose, "").unwrap();
        // Assumes no rheo.toml above the system temp dir.
        assert_eq!(document_key(&file_uri(&loose)), None);
        assert_eq!(document_key("untitled:Untitled-1"), None);
    }

    #[test]
    fn manifest_two_levels_down_keys_only_its_own_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = project(&tmp.path().join("x/y"));
        let inside = root.join("content/a.typ");
        std::fs::write(&inside, "").unwrap();
        let beside = tmp.path().join("x/z.typ");
        std::fs::write(&beside, "").unwrap();
        assert_eq!(document_key(&file_uri(&inside)), Some(root));
        assert_eq!(document_key(&file_uri(&beside)), None);
    }

    #[test]
    fn file_uri_round_trips_through_percent_decoding() {
        let path = Path::new("/tmp/a dir/100%/é.typ");
        let uri = file_uri(path);
        assert_eq!(uri, "file:///tmp/a%20dir/100%25/%C3%A9.typ");
        assert_eq!(FileUri::to_path(&uri).as_deref(), Some(path));
    }

    #[test]
    fn project_initialize_names_the_root_in_every_workspace_field() {
        let params = json!({"processId": 7, "rootUri": "file:///ws", "rootPath": "/ws",
            "workspaceFolders": [{"uri": "file:///ws", "name": "ws"}],
            "capabilities": {"window": {"workDoneProgress": true}}});
        let rewritten = project_initialize(&params, Path::new("/ws/sites/a"));
        assert_eq!(rewritten["rootUri"], "file:///ws/sites/a");
        assert_eq!(rewritten["rootPath"], "/ws/sites/a");
        assert_eq!(
            rewritten["workspaceFolders"],
            json!([{"uri": "file:///ws/sites/a", "name": "a"}])
        );
        assert_eq!(rewritten["processId"], 7);
        assert_eq!(rewritten["capabilities"], params["capabilities"]);
        assert_eq!(
            editor_workspace(&rewritten).as_deref(),
            Some(Path::new("/ws/sites/a"))
        );
    }

    #[test]
    fn project_initialize_fills_absent_fields() {
        let rewritten = project_initialize(&json!({"rootUri": null}), Path::new("/p"));
        assert_eq!(rewritten["rootUri"], "file:///p");
        assert_eq!(rewritten["rootPath"], "/p");
        assert_eq!(rewritten["workspaceFolders"][0]["uri"], "file:///p");
    }

    #[test]
    fn created_tokens_are_prefixed_and_restored() {
        let mut tokens = Tokens::default();
        assert_eq!(
            tokens.create(2, &json!("rheo-check")),
            json!("2:rheo-check")
        );
        assert_eq!(tokens.create(3, &json!(5)), json!("3:5"));
        assert_eq!(
            tokens.outgoing(2, &json!("rheo-check")),
            Some(json!("2:rheo-check"))
        );
        assert_eq!(tokens.outgoing(3, &json!(5)), Some(json!("3:5")));
        // Another child's token of the same name, or the editor's own, passes as is.
        assert_eq!(tokens.outgoing(1, &json!("rheo-check")), None);
        assert_eq!(tokens.outgoing(3, &json!("5")), None);
        assert_eq!(
            tokens.incoming(&json!("2:rheo-check")),
            Some((2, json!("rheo-check")))
        );
        assert_eq!(tokens.incoming(&json!("3:5")), Some((3, json!(5))));
        tokens.forget(2);
        assert_eq!(tokens.incoming(&json!("2:rheo-check")), None);
        assert_eq!(tokens.outgoing(2, &json!("rheo-check")), None);
    }

    #[test]
    fn registration_ids_are_prefixed_per_child() {
        let mut register = json!({"method": "client/registerCapability", "params": {
            "registrations": [{"id": "rheo-watch-pages", "method": "x"}, {"id": 4, "method": "y"}]}});
        prefix_registrations(1, &mut register);
        assert_eq!(
            register["params"]["registrations"][0]["id"],
            "1:rheo-watch-pages"
        );
        assert_eq!(register["params"]["registrations"][1]["id"], "1:4");
        let mut unregister = json!({"method": "client/unregisterCapability", "params": {
            "unregisterations": [{"id": "rheo-watch-pages", "method": "x"}]}});
        prefix_registrations(0, &mut unregister);
        assert_eq!(
            unregister["params"]["unregisterations"][0]["id"],
            "0:rheo-watch-pages"
        );
    }

    #[test]
    fn symbol_fan_out_concatenates_arrays_and_is_null_without_any() {
        let mut fan = FanOut {
            editor_id: json!(9),
            kind: FanKind::Symbols,
            waiting: HashSet::new(),
            results: Vec::new(),
            answered: false,
        };
        assert_eq!(fan.response()["result"], Value::Null);
        fan.answered = true;
        fan.results = vec![json!({"name": "a"}), json!({"name": "b"})];
        assert_eq!(fan.response()["id"], 9);
        assert_eq!(fan.response()["result"].as_array().map(Vec::len), Some(2));
    }
}
