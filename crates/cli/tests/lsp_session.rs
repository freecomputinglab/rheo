//! Integration test: a whole editor session against `rheo lsp`, driven over
//! the real binary's stdio through a reusable `Client`.

#[path = "lsp_session/framing.rs"]
mod framing;

use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use framing::{try_read_message, write_message};

const TIMEOUT: Duration = Duration::from_secs(10);

/// A scripted LSP client over a spawned `rheo lsp`. Kills the child on drop so
/// a failing assertion never strands `rheo` or its `tinymist` child.
struct Client {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    incoming: Receiver<Value>,
    next_id: i64,
    diagnostics: HashMap<String, Vec<Value>>,
}

impl Client {
    fn spawn(root: &Path) -> Self {
        Self::spawn_with_env(root, &[])
    }

    /// As [`Self::spawn`], with `env` set for `rheo` and the `tinymist` it
    /// spawns.
    fn spawn_with_env(root: &Path, env: &[(&str, &Path)]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("lsp")
            .envs(env.iter().copied())
            .current_dir(root)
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
            diagnostics: HashMap::new(),
        }
    }

    fn send(&mut self, message: &Value) {
        write_message(self.stdin.as_mut().expect("stdin open"), message);
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// Sends a request and returns the full response message whose id matches,
    /// recording diagnostics and answering server requests with null on the way.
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
            if let Some(m) = message.get("method").and_then(Value::as_str) {
                if m == "textDocument/publishDiagnostics" {
                    self.record_diagnostics(&message);
                }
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

    /// How many `tinymist` processes descend from `rheo lsp`: the router's
    /// per-project children each own one.
    fn tinymist_children(&self) -> usize {
        let stat = |dir: &Path| {
            let pid = dir.file_name()?.to_str()?.parse::<u32>().ok()?;
            let stat = std::fs::read_to_string(dir.join("stat")).ok()?;
            let rest = stat.rsplit_once(") ")?.1;
            let mut fields = rest.split(' ');
            let ppid = fields.nth(1)?.parse::<u32>().ok()?;
            Some((pid, ppid, stat.contains("(tinymist)")))
        };
        let procs: Vec<(u32, u32, bool)> = std::fs::read_dir("/proc")
            .expect("read /proc")
            .filter_map(|entry| stat(&entry.ok()?.path()))
            .collect();
        let mut tree = vec![self.child.id()];
        let mut count = 0;
        while let Some(parent) = tree.pop() {
            for (pid, _, is_tinymist) in procs.iter().filter(|(_, ppid, _)| *ppid == parent) {
                count += usize::from(*is_tinymist);
                tree.push(*pid);
            }
        }
        count
    }

    fn record_diagnostics(&mut self, message: &Value) {
        let uri = message["params"]["uri"].as_str().unwrap_or_default();
        let items = message["params"]["diagnostics"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        self.diagnostics.insert(uri.to_string(), items);
    }

    /// Reads server messages until `uri`'s diagnostics satisfy `ready`, or
    /// the timeout passes.
    fn await_diagnostics(&mut self, uri: &str, ready: impl Fn(&[Value]) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while !ready(&self.diagnostics_for(uri)) {
            let left = deadline.saturating_duration_since(Instant::now());
            let Ok(message) = self.incoming.recv_timeout(left) else {
                panic!(
                    "diagnostics for {uri} never settled: {:?}",
                    self.diagnostics_for(uri)
                );
            };
            if message.get("method").and_then(Value::as_str)
                == Some("textDocument/publishDiagnostics")
            {
                self.record_diagnostics(&message);
            }
        }
    }

    /// Latest diagnostics seen for `uri`; empty if none were published.
    fn diagnostics_for(&self, uri: &str) -> Vec<Value> {
        self.diagnostics.get(uri).cloned().unwrap_or_default()
    }

    /// `shutdown` + `exit`, then waits for the process and returns its status.
    fn shutdown(&mut self) -> std::process::ExitStatus {
        let response = self.request("shutdown", Value::Null);
        assert!(
            response.get("error").is_none(),
            "shutdown failed: {response}"
        );
        self.notify("exit", Value::Null);
        self.stdin = None;
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().expect("try_wait") {
                return status;
            }
            assert!(Instant::now() < deadline, "rheo did not exit within 10s");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lsp_session/project")
}

fn file_uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

#[test]
fn session() {
    if !cfg!(feature = "bundled-tinymist")
        && Command::new("tinymist").arg("--version").output().is_err()
    {
        eprintln!("skipping: `tinymist` is not on PATH");
        return;
    }
    let root = project_root();
    let file = root.join("content/chapters/one.typ");
    let uri = file_uri(&file);
    let text = std::fs::read_to_string(&file).expect("read fixture");
    let mut client = Client::spawn(&root);

    let init = client.request(
        "initialize",
        json!({
            "processId": null,
            "rootUri": file_uri(&root),
            "capabilities": {},
        }),
    );
    assert!(
        init["result"]["capabilities"].is_object(),
        "expected result.capabilities in {init}"
    );
    client.notify("initialized", json!({}));
    assert_eq!(client.tinymist_children(), 1, "one tinymist child");

    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": uri, "languageId": "typst", "version": 1, "text": text}}),
    );
    // Saving the page as it compiles gives rheo's check a label index.
    client.notify(
        "textDocument/didSave",
        json!({"textDocument": {"uri": uri}}),
    );

    let line_count = text.lines().count() as u32;
    let changed = format!("{text}\nSee @");
    client.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": changed}],
        }),
    );

    // "details" sits on the line `See @intro for details.` (line index 2).
    let hover = client.request(
        "textDocument/hover",
        json!({"textDocument": {"uri": uri}, "position": {"line": 2, "character": 15}}),
    );
    // Expected to tighten: hover on plain text stays free of errors.
    assert!(hover.get("error").is_none(), "hover errored: {hover}");

    // `intro` lives on another page, so only rheo's index can offer it; the
    // check runs on a worker, so ask until it has finished.
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let completion = client.request(
            "textDocument/completion",
            json!({
                "textDocument": {"uri": uri},
                "position": {"line": line_count + 1, "character": 5},
                "context": {"triggerKind": 2, "triggerCharacter": "@"},
            }),
        );
        assert!(
            completion.get("error").is_none(),
            "completion errored: {completion}"
        );
        let items = completion["result"]["items"].as_array().cloned();
        if items
            .unwrap_or_default()
            .iter()
            .any(|item| item["label"] == "intro")
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "completion never listed `intro`: {completion}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }

    // With the index in, definition on `@intro` lands on the page that wrote it.
    let definition = client.request(
        "textDocument/definition",
        json!({"textDocument": {"uri": uri}, "position": {"line": 2, "character": 6}}),
    );
    assert_eq!(
        definition["result"]["uri"],
        file_uri(&root.join("content/intro.typ")),
        "{definition}"
    );

    // A misspelled label fails rheo's own check too, so the index of the
    // earlier good check is what keeps the false `<intro>` errors out. The
    // typo goes after the page's last line.
    let typo = format!("{text}\n#link(<intrrro>)[typo]\n");
    client.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri, "version": 3},
            "contentChanges": [{"text": typo}],
        }),
    );
    client.notify(
        "textDocument/didSave",
        json!({"textDocument": {"uri": uri}}),
    );

    // The false `<intro>` errors are gone while the misspelled label is still
    // reported on its author line.
    let mentions = |d: &Value, label: &str| {
        d["message"]
            .as_str()
            .is_some_and(|m| m.contains(&format!("`<{label}>`")))
    };
    client.await_diagnostics(&uri, |ds| ds.iter().any(|d| mentions(d, "intrrro")));
    let diagnostics = client.diagnostics_for(&uri);
    assert!(
        diagnostics.iter().any(|d| mentions(d, "intrrro")
            && d["range"]["start"]["line"] == json!(text.lines().count() + 1)),
        "{diagnostics:?}"
    );
    assert!(
        !diagnostics.iter().any(|d| mentions(d, "intro")),
        "false missing-label error survived: {diagnostics:?}"
    );
    let version_errors: Vec<_> = diagnostics
        .iter()
        .filter(|d| {
            d["message"]
                .as_str()
                .is_some_and(|m| m.contains("rheo-version"))
        })
        .collect();
    assert!(
        version_errors.is_empty(),
        "rheo-version input missing in tinymist: {version_errors:?}"
    );

    let status = client.shutdown();
    assert!(status.success(), "rheo exited with {status}");
}

/// Runs git in `dir` for a fixture repository, failing the test loudly.
fn git_in(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=rheo", "-c", "user.email=rheo@example.org"])
        .args(args)
        .output()
        .expect("git should be on PATH");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
}

/// tinymist resolves a package from a repository-backed `[packages.<ns>]`
/// table the way a build does, rather than looking for it in Typst's own
/// package directories and reporting it not found.
#[test]
fn tinymist_resolves_a_repo_backed_package() {
    if !cfg!(feature = "bundled-tinymist")
        && Command::new("tinymist").arg("--version").output().is_err()
    {
        eprintln!("skipping: `tinymist` is not on PATH");
        return;
    }
    let tmp = tempfile::tempdir().expect("tempdir");
    // Both Typst package directories and rheo's checkout cache live here, so
    // nothing the user has installed or cached can stand in for the repo.
    let cache = tmp.path().join("cache");
    let data = tmp.path().join("data");

    let repo = tmp.path().join("repo");
    for version in ["0.1.0", "0.1.1"] {
        let pkg = repo.join("pkg").join(version);
        std::fs::create_dir_all(&pkg).expect("create package");
        std::fs::write(
            pkg.join("typst.toml"),
            format!(
                "[package]\nname = \"pkg\"\nversion = \"{version}\"\nentrypoint = \"lib.typ\"\n"
            ),
        )
        .expect("write manifest");
        std::fs::write(
            pkg.join("lib.typ"),
            format!("#let marker = \"loaded {version}\"\n"),
        )
        .expect("write lib");
    }
    git_in(&repo, &["init", "--quiet", "--initial-branch=dev", "."]);
    git_in(&repo, &["add", "-A"]);
    git_in(&repo, &["commit", "--quiet", "-m", "packages"]);

    let root = tmp.path().join("project");
    std::fs::create_dir_all(root.join("content")).expect("create content");
    std::fs::write(
        root.join("rheo.toml"),
        format!(
            "version = \"{}\"\n\n[packages.fx]\nrepo = \"{}\"\nbranch = \"dev\"\n",
            env!("CARGO_PKG_VERSION"),
            repo.display(),
        ),
    )
    .expect("write rheo.toml");
    let file = root.join("content/a.typ");
    // A failing assertion on the page that quotes the package's value, so a
    // package tinymist read leaves an error on the page proving which version.
    let text = "#import \"@fx/pkg:0.1.1\": marker\n= A\n#assert.eq(marker, \"unread\")\n";
    std::fs::write(&file, text).expect("write page");
    let uri = file_uri(&file);

    let mut client = Client::spawn_with_env(
        &root,
        &[("XDG_CACHE_HOME", &cache), ("XDG_DATA_HOME", &data)],
    );
    client.request(
        "initialize",
        json!({"processId": null, "rootUri": file_uri(&root), "capabilities": {}}),
    );
    client.notify("initialized", json!({}));
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": uri, "languageId": "typst", "version": 1, "text": text}}),
    );

    // tinymist's own diagnostics, not rheo's check (which resolves the
    // package through its own resolver either way).
    let tinymist = |ds: &[Value]| -> Vec<String> {
        ds.iter()
            .filter(|d| d["source"] == "typst")
            .filter_map(|d| d["message"].as_str().map(str::to_string))
            .collect()
    };
    client.await_diagnostics(&uri, |ds| {
        tinymist(ds)
            .iter()
            .any(|m| m.contains("loaded 0.1.1") || m.contains("package not found"))
    });
    let messages = tinymist(&client.diagnostics_for(&uri));
    assert!(
        messages.iter().any(|m| m.contains("loaded 0.1.1")),
        "tinymist did not read @fx/pkg:0.1.1 from the repository: {messages:?}"
    );

    let status = client.shutdown();
    assert!(status.success(), "rheo exited with {status}");
}

/// The project's `[inputs]` reach tinymist, so a page reading `sys.inputs`
/// compiles there as it does in a build.
#[test]
fn tinymist_receives_project_inputs() {
    if !cfg!(feature = "bundled-tinymist")
        && Command::new("tinymist").arg("--version").output().is_err()
    {
        eprintln!("skipping: `tinymist` is not on PATH");
        return;
    }
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().join("project");
    std::fs::create_dir_all(root.join("content")).expect("create content");
    std::fs::write(
        root.join("rheo.toml"),
        format!(
            "version = \"{}\"\n\n[inputs]\ngreeting = \"hi\"\n",
            env!("CARGO_PKG_VERSION"),
        ),
    )
    .expect("write rheo.toml");
    let file = root.join("content/a.typ");
    // Fires on purpose, so the diagnostic text proves the value arrived.
    let text = "= A\n#assert(sys.inputs.at(\"greeting\", default: none) == \"nope\", message: \"greeting is \" + repr(sys.inputs.at(\"greeting\", default: none)))\n";
    std::fs::write(&file, text).expect("write page");
    let uri = file_uri(&file);

    let mut client = Client::spawn(&root);
    client.request(
        "initialize",
        json!({"processId": null, "rootUri": file_uri(&root), "capabilities": {}}),
    );
    client.notify("initialized", json!({}));
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": uri, "languageId": "typst", "version": 1, "text": text}}),
    );

    let tinymist = |ds: &[Value]| -> Vec<String> {
        ds.iter()
            .filter(|d| d["source"] == "typst")
            .filter_map(|d| d["message"].as_str().map(str::to_string))
            .collect()
    };
    client.await_diagnostics(&uri, |ds| {
        tinymist(ds).iter().any(|m| m.contains("greeting is"))
    });
    let messages = tinymist(&client.diagnostics_for(&uri));
    assert!(
        messages.iter().any(|m| m.contains("greeting is \"hi\"")),
        "tinymist did not receive the input: {messages:?}"
    );

    let status = client.shutdown();
    assert!(status.success(), "rheo exited with {status}");
}
