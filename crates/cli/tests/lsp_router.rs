//! Integration test: `rheo lsp` opened on a folder holding two rheo projects
//! routes each document to its own project's child server.

#[path = "lsp_session/framing.rs"]
mod framing;

use serde_json::{Value, json};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use framing::{try_read_message, write_message};

const TIMEOUT: Duration = Duration::from_secs(10);

/// A scripted LSP client over a spawned `rheo lsp`. Kills the child on drop so
/// a failing assertion never strands `rheo` or its children.
struct Client {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    incoming: Receiver<Value>,
    next_id: i64,
}

impl Client {
    fn spawn(dir: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("lsp")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn rheo");
        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take().expect("piped stdout");
        let (tx, incoming) = mpsc::channel();
        std::thread::spawn(move || {
            while let Some(message) = try_read_message(&mut stdout) {
                if tx.send(message).is_err() {
                    break;
                }
            }
        });
        Client {
            child,
            stdin,
            incoming,
            next_id: 0,
        }
    }

    fn send(&mut self, message: &Value) {
        write_message(self.stdin.as_mut().expect("stdin open"), message);
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Sends a request and returns the response whose id matches, answering
    /// server requests with null on the way.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let message = match self.incoming.recv_timeout(left) {
                Ok(m) => m,
                Err(RecvTimeoutError::Timeout) => panic!("no response to {method} within 10s"),
                Err(RecvTimeoutError::Disconnected) => panic!("rheo closed stdout during {method}"),
            };
            if message.get("method").is_some() {
                if let Some(server_id) = message.get("id") {
                    let reply = json!({"jsonrpc": "2.0", "id": server_id, "result": null});
                    self.send(&reply);
                }
                continue;
            }
            if message.get("id") == Some(&json!(id)) {
                return message;
            }
        }
    }

    /// Repeats `method` until `done` accepts its response, or panics after
    /// the timeout: rheo's label index fills on a worker thread.
    fn request_until(&mut self, method: &str, params: Value, done: impl Fn(&Value) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let response = self.request(method, params.clone());
            assert!(
                response.get("error").is_none(),
                "{method} errored: {response}"
            );
            if done(&response) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{method} never settled: {response}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The pids descending from `rheo lsp`, each with whether it is tinymist.
    fn descendants(&self) -> Vec<(u32, bool)> {
        let stat = |dir: &Path| {
            let pid = dir.file_name()?.to_str()?.parse::<u32>().ok()?;
            let stat = std::fs::read_to_string(dir.join("stat")).ok()?;
            let rest = stat.rsplit_once(") ")?.1;
            let ppid = rest.split(' ').nth(1)?.parse::<u32>().ok()?;
            Some((pid, ppid, stat.contains("(tinymist)")))
        };
        let procs: Vec<(u32, u32, bool)> = std::fs::read_dir("/proc")
            .expect("read /proc")
            .filter_map(|entry| stat(&entry.ok()?.path()))
            .collect();
        let mut tree = vec![self.child.id()];
        let mut found = Vec::new();
        while let Some(parent) = tree.pop() {
            for (pid, _, is_tinymist) in procs.iter().filter(|(_, ppid, _)| *ppid == parent) {
                found.push((*pid, *is_tinymist));
                tree.push(*pid);
            }
        }
        found
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Whether `pid` is still a running (not zombie) process.
fn running(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|stat| Some(stat.rsplit_once(") ")?.1.starts_with('Z')))
        .is_some_and(|zombie| !zombie)
}

fn file_uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// Writes a project at `dir` whose `one.typ` references `<intro>` on `intro.typ`.
fn write_project(dir: &Path, title: &str) {
    std::fs::create_dir_all(dir.join("content")).expect("create content");
    std::fs::write(
        dir.join("rheo.toml"),
        format!("version = \"{}\"\n", env!("CARGO_PKG_VERSION")),
    )
    .expect("write rheo.toml");
    std::fs::write(
        dir.join("content/intro.typ"),
        format!("= {title} <intro>\n\nA plain paragraph.\n"),
    )
    .expect("write intro");
    std::fs::write(
        dir.join("content/one.typ"),
        "#link(<intro>)[back]\n\nSee @intro for details.\n",
    )
    .expect("write one");
}

#[test]
fn routes_each_project_to_its_own_child() {
    if !cfg!(feature = "bundled-tinymist")
        && Command::new("tinymist").arg("--version").output().is_err()
    {
        eprintln!("skipping: `tinymist` is not on PATH");
        return;
    }
    let tmp = tempfile::tempdir().expect("tempdir");
    let workspace = tmp.path().canonicalize().expect("canonical tempdir");
    write_project(&workspace.join("a"), "Intro A");
    write_project(&workspace.join("b"), "Intro B");
    let mut client = Client::spawn(&workspace);

    let init = client.request(
        "initialize",
        json!({
            "processId": null,
            "rootUri": file_uri(&workspace),
            "capabilities": {"window": {"workDoneProgress": true},
                "workspace": {"didChangeWatchedFiles": {"dynamicRegistration": true}}},
        }),
    );
    assert!(
        init["result"]["capabilities"].is_object(),
        "expected result.capabilities in {init}"
    );
    client.notify("initialized", json!({}));

    for project in ["a", "b"] {
        let page = workspace.join(project).join("content/one.typ");
        let text = std::fs::read_to_string(&page).expect("read page");
        let uri = file_uri(&page);
        client.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": uri, "languageId": "typst", "version": 1, "text": text}}),
        );
        client.notify(
            "textDocument/didSave",
            json!({"textDocument": {"uri": uri}}),
        );
    }

    // Both projects define `<intro>`; each definition lands in its own project.
    for project in ["a", "b"] {
        let uri = file_uri(&workspace.join(project).join("content/one.typ"));
        let expected = file_uri(&workspace.join(project).join("content/intro.typ"));
        client.request_until(
            "textDocument/definition",
            json!({"textDocument": {"uri": uri}, "position": {"line": 2, "character": 6}}),
            |response| response["result"]["uri"] == json!(expected),
        );
    }

    // The default child (no project) plus one per project.
    let tinymists = client.descendants().iter().filter(|(_, t)| *t).count();
    assert_eq!(tinymists, 3, "one tinymist per child");

    let in_project = |response: &Value, project: &str| {
        let prefix = file_uri(&workspace.join(project));
        response["result"].as_array().is_some_and(|symbols| {
            symbols.iter().any(|s| {
                s["location"]["uri"]
                    .as_str()
                    .is_some_and(|u| u.starts_with(&format!("{prefix}/")))
            })
        })
    };
    client.request_until("workspace/symbol", json!({"query": ""}), |response| {
        in_project(response, "a") && in_project(response, "b")
    });

    let children = client.descendants();
    let response = client.request("shutdown", Value::Null);
    assert!(
        response.get("error").is_none(),
        "shutdown failed: {response}"
    );
    assert_eq!(response["result"], Value::Null);
    client.notify("exit", Value::Null);
    client.stdin = None;
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = client.child.try_wait().expect("try_wait") {
            break status;
        }
        assert!(Instant::now() < deadline, "rheo did not exit within 10s");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "rheo exited with {status}");
    while children.iter().any(|(pid, _)| running(*pid)) {
        assert!(
            Instant::now() < deadline,
            "children outlived rheo: {children:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}
