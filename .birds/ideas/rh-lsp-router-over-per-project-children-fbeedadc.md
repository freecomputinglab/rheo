---
id: rh-lsp-router-over-per-project-children-fbeedadc
short-id: fb
title: lsp router over per-project children
created-at: 2026-12-10T11:49:05+01:00
priority: 4
labels:
- feat-lsp-multi-project
deps: []
closed: true
closed-at: 2026-12-10T12:04:17+01:00
---
## Problem

`rheo lsp` serves exactly one rheo project: the one at or above the editor's workspace folder (`rootUri`), found by searching *upward* with `ProjectRoot::find`. Editors such as Zed start one language server per workspace folder, so opening a folder that *contains* several rheo projects gives no rheo support at all. Example: `~/code/waterline` has no `rheo.toml` itself, but has these projects below it:

```
rookery/rheo.toml
sites/cs3.ohrg.org/rheo.toml
sites/freecomputinglab.ohrg.org/rheo.toml
sites/lolm.ohrg.org/rheo.toml
sites/maths.ohrg.org/rheo.toml
sites/scale.ohrg.org/rheo.toml
.birds/rheo.toml          (not content; harmless, never opened as .typ)
```

Opening `~/code/waterline` in Zed today runs `rheo lsp` as a plain tinymist passthrough, so `@idea:…` / `<label>` go-to-definition, references, workspace symbols and label completion are all missing in every one of those projects.

## Solution: `rheo lsp` becomes a router over per-project children

Do NOT restructure `TinymistProxy` / `EditorSession` to hold several projects. Instead `rheo lsp` runs a thin **router** that starts one ordinary `rheo lsp` **child process per project**, lazily, the first time a document in that project is seen, and forwards each message to the right child by document URI. Each child is exactly today's server (unchanged code path), so everything already working keeps working.

The child is the same binary: `std::env::current_exe()` with args `["lsp"]` and environment variable `RHEO_LSP_CHILD=1`. When that variable is set, `rheo lsp` runs today's path (`proxy::TinymistProxy::spawn(root.as_deref())?.run()`); otherwise it runs the router. That is the recursion guard.

## Locate

All paths relative to the rheo project root (the flight path). Anchors confirmed with one hit each at filing time:

- Entry point, `crates/cli/src/lsp/mod.rs`, fn `run`:
  `rg -n 'pub fn run\(\) -> Result<\(\)>' crates/cli/src/lsp` → one hit in `mod.rs` (~line 21). Body today:
  ```rust
  let root = ProjectRoot::find(&cwd);
  proxy::TinymistProxy::spawn(root.as_deref())?.run()
  ```
- Message framing to reuse, `crates/cli/src/lsp/framing.rs`: `rg -n 'pub fn read_frame|pub fn write_message|pub fn write_raw|pub enum Frame' crates/cli/src/lsp`. `Framing::read_frame(&mut reader) -> io::Result<Option<Frame>>`, where `Frame` is `Message(Value)` or `Raw(body)` (a body that did not parse as JSON); `Framing::write_message(&mut w, &Value)`, `Framing::write_raw(&mut w, body)`.
- Project lookup, `crates/cli/src/lsp/root.rs`: `rg -n 'pub fn find\(path: &Path\)' crates/cli/src/lsp` → `ProjectRoot::find(path) -> Option<PathBuf>` (nearest ancestor holding `rheo.toml`, canonicalised).
- How a child reads its workspace, `crates/cli/src/lsp/proxy.rs`: `rg -n 'or_else\(\|\| uri\("/rootPath"\)' crates/cli/src/lsp` — the child takes `rootUri`, else `rootPath`, else `workspaceFolders/0/uri`. So the router must rewrite **all three** in the `initialize` it sends a project child.
- Proxy-originated ids that collide across children, `proxy.rs`: `rg -n 'WATCH_REGISTRATION_ID|PROGRESS_CREATE_ID|PROGRESS_TOKEN' crates/cli/src/lsp/proxy.rs` — `"rheo-watch-pages"` (a `client/registerCapability` request id **and** registration id), `"rheo-progress-create"` (a `window/workDoneProgress/create` request id), `"rheo-check"` (a progress token). tinymist's own server requests may also collide (numeric ids starting at 0 in every child).
- Dispatch, `crates/cli/src/lib.rs`: `rg -n '_ => lsp::run\(\)' crates/cli/src` → one hit. Leave it calling `lsp::run()`.
- Existing integration-test client to copy, `crates/cli/tests/lsp_session.rs` (struct `Client`, spawns `env!("CARGO_BIN_EXE_rheo")` with `lsp`), framing helper `crates/cli/tests/lsp_session/framing.rs`, fixture `crates/cli/tests/lsp_session/project/`. `crates/cli/tests/lsp_passthrough.rs` shows the skip-if-no-tinymist guard (`Command::new("tinymist").arg("--version")`).

## Steps

1. **Guard.** In `mod.rs`, rename today's `run` body into `fn run_project() -> Result<()>` (unchanged behaviour). New `pub fn run()`: if `std::env::var_os("RHEO_LSP_CHILD").is_some()` call `run_project()`, else `router::run()`. Add `mod router;`.

2. **New module `crates/cli/src/lsp/router.rs`.** Single-threaded state owned by a main loop; one reader thread for editor stdin and one per child stdout, all sending into one `std::sync::mpsc` channel of an enum like `Event::Editor(Frame)` / `Event::Child(usize, Frame)` / `Event::ChildGone(usize)` / `Event::EditorGone`. Writes to the editor go through one locked stdout writer; writes to a child go to its `ChildStdin`. Child stderr: inherit (it is the editor's log).

3. **Children.** A `Child` record holds: the process, its stdin, its key `Option<PathBuf>` (project root, or `None` for the passthrough/default child), and whether its own `initialize` has been answered. Spawn with `Command::new(std::env::current_exe()?)`, `.arg("lsp")`, `.env("RHEO_LSP_CHILD", "1")`, `.current_dir(root or editor workspace or cwd)`, piped stdin/stdout.

4. **Startup.** The first editor message is `initialize`. Remember its params. Spawn the **default child** keyed by `ProjectRoot::find(<editor workspace>)` (which is `None` for `~/code/waterline`) and forward the editor's `initialize` to it unchanged. Its response goes to the editor as the router's own answer (its capabilities already include rheo's additions). Forward the editor's `initialized` to the default child. Kill every child on router exit (wrap in a guard whose `Drop` kills and waits, like the test `Client` does).

5. **Routing.** For each editor message:
   - It has `params.textDocument.uri` (every `textDocument/*` request and notification): convert the `file://` URI to a path, `ProjectRoot::find(path)` gives the key. Key matches an existing child → send there. Key is `Some(root)` and no child yet → spawn one (step 6), then send. Key is `None` → default child.
   - `workspace/symbol`: fan out (step 7).
   - `shutdown`: fan out, answer the editor once every live child answered (result `null`).
   - `exit`, `workspace/didChangeConfiguration`: send to every child.
   - `workspace/didChangeWatchedFiles`: split `params.changes` by each change's URI key, send each child only its changes (drop changes for projects with no child yet; a later spawn reads from disk anyway).
   - `$/cancelRequest`: send to the child that owns that request id (look it up in the pending-request table); unknown → drop.
   - A response from the editor (has `id`, has `result` or `error`, no `method`) answers a child's server-to-client request: look up the router-assigned id (step 8), restore the child's original id, send to that child.
   - Anything else (including `Frame::Raw`): default child.

6. **Lazy project child.** Spawn as in step 3 with `current_dir(root)`. Send it a copy of the editor's `initialize` with a fresh id (e.g. string `"rheo-router-init"`), and with `rootUri` = `file://<root>`, `rootPath` = `<root>`, `workspaceFolders` = `[{"uri": "file://<root>", "name": <dir name>}]`. **Wait** for that response before sending anything else to the child: queue messages for it in the `Child` record and flush them, after sending `{"jsonrpc":"2.0","method":"initialized","params":{}}`, when the response arrives. Swallow that response (never forward it to the editor).

7. **`workspace/symbol` fan-out.** Give each child its own router id for the request, record `(editor_id, outstanding set, accumulated results)`, and when every child that was live at send time has answered (or gone), answer the editor with the concatenation of all non-null array results (`null` if none). A child answering with an error contributes nothing.

8. **Server-to-client requests and id collisions.** A child message with both `method` and `id` is a request to the editor (`client/registerCapability`, `client/unregisterCapability`, `window/workDoneProgress/create`, `workspace/configuration`, …). Replace its id with a router-unique string `"c<child index>:<n>"`, store `router id → (child index, original id Value)`, forward. When rewriting:
   - `window/workDoneProgress/create`: prefix `params.token` as `"<child index>:<token>"` (stringify numeric tokens).
   - `client/registerCapability` / `client/unregisterCapability`: prefix every `params.registrations[].id` / `params.unregisterations[].id` the same way (the second spelling is the LSP spec's own misspelling).
   Child **notifications** `$/progress`: prefix `params.token` the same way so it matches. Editor notification `window/workDoneProgress/cancel`: strip the prefix and send to that child. All other child notifications (`textDocument/publishDiagnostics`, `window/logMessage`, …) forward unchanged.
   Responses from a child (has `id`, no `method`) to an editor request forward unchanged (editor ids are unique and each editor request went to exactly one child), except fan-out ids from step 7 / shutdown, which are collected.

9. **Child gone.** If a child's stdout closes: log at `warn`, mark it dead, answer any fan-out still waiting on it as if it returned nothing, and drop its pending server-request ids. A dead project child is respawned on the next document for that project. If the default child dies, end the router (return an error). End the router when the editor's stdin closes or after forwarding `exit`.

10. **Unit tests in `router.rs`** for the pure parts: URI→key routing (file in a nested project, file outside any project, `rheo.toml` nested two levels down using `tempfile::tempdir`), the `initialize` rewrite (all three root fields), token/registration-id prefixing and its reverse.

11. **Integration test `crates/cli/tests/lsp_router.rs`** (copy the `Client` from `lsp_session.rs` and its framing via `#[path = "lsp_session/framing.rs"] mod framing;`; skip if `tinymist` is not on PATH as `lsp_passthrough.rs` does). In a tempdir with **no** `rheo.toml` at its top, create two projects `a/` and `b/` (copy the shape of `crates/cli/tests/lsp_session/project/`, or write a minimal `rheo.toml` with `version = "<CARGO_PKG_VERSION>"` plus a `content/` with two pages where one references a label in the other). Spawn `rheo lsp` with `current_dir` = the tempdir and `rootUri` = the tempdir. Open a page in `a/` and one in `b/`; assert `textDocument/definition` on a cross-page label reference in each resolves to the other page **of the same project**; assert `workspace/symbol` with an empty query returns symbols from both projects; send `shutdown` and get a response; send `exit` and the process exits within the timeout.

12. Update the module doc comment in `mod.rs` and the `rheo lsp` docs under `docs/lsp/` if a page describes how the root is chosen (`rg -n 'rootUri|project root' docs/lsp`) — one short paragraph: a router serves every project under the workspace; each project gets its own child.

## Non-goals

- Do not change `TinymistProxy`, `EditorSession`, `positions.rs`, or any existing feature; children run today's code unmodified.
- Do not scan the workspace for projects eagerly at startup; spawn only on first document.
- Do not merge `textDocument/references` across projects — labels are per project.
- Do not change `print_root` or the `rheo lsp --root` behaviour.
- Do not add a config flag to disable the router.

## VERIFY

Run inside the flight via the project devShell: `direnv exec /home/lox/code/_fcl/rheo <cmd>` from the flight directory.

1. `cargo test -p rheo --lib lsp::` passes, including the new `router` unit tests.
2. `cargo test -p rheo --test lsp_router` passes (and is not skipped: tinymist is in the devShell).
3. `cargo test -p rheo --test lsp_session --test lsp_passthrough` still pass (a session rooted inside one project goes through the router to one child and behaves as before).
4. `just lint` clean and `just test` passes.

Touches: crates/cli/src/lsp/mod.rs, crates/cli/src/lsp/router.rs, crates/cli/tests/lsp_router.rs, docs/lsp/