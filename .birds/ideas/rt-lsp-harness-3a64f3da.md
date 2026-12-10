---
id: rt-lsp-harness-3a64f3da
short-id: 3a6
title: lsp harness
created-at: 2026-11-22T10:35:51+01:00
priority: 4
labels:
- feat-rheo-lsp
- parked
deps: []
closed: false
---
Filed in the old rheo-tests repo; its paths are now under `tests/` in rheo.

# Drives `rheo lsp` over stdio from a test

Goal: rheo-tests can start `rheo lsp` (rheo's new language server, which proxies a `tinymist lsp`
child), send it LSP requests and notifications, and read its responses and notifications with
timeouts — the shared helper every later LSP test in this tracker uses. Includes one smoke test.

Touches: src/helpers/lsp.rs, src/helpers/mod.rs, tests/lsp.rs, flake.nix

**Depends on a rheo change that lives in another tracker:** rheo bird `rh-move-analyzer-in-cc599d8f`
("Moves rheo-analyzer's tinymist proxy into rheo as `rheo lsp`") must have landed in ../rheo. Check
with `rg -n 'build_lsp_command' ../rheo/crates/cli/src/lib.rs`; if it prints nothing, stop and report.
Until then `rheo lsp` passes every message through to tinymist unchanged.

## Facts (verified at filing)

- `rg -n -F 'pub fn rheo_cli_command' src` — src/helpers/cli.rs (~10): builds the `Command` for rheo
  (`RHEO_BIN` if set, else `cargo run [--manifest-path $RHEO_MANIFEST] -p rheo --`); callers append args.
- The closest existing driver is `StdinWatch` in src/helpers/devserver.rs
  (`rg -n -F 'struct StdinWatch' src`, ~237): spawns a long-running rheo with piped stdin, its own
  process group (`set_own_process_group`, `cmd.process_group(0)`), hand-rolled deadline loops, and
  `impl Drop` killing the group (`kill_group`, `libc::kill(-pid, SIGKILL)`), which also runs on panic.
  Copy those patterns. Do NOT reuse its `spawn_reader` for stdout: LSP stdout is Content-Length framed,
  not lines (stderr can still go through a line reader into a log for failure messages).
- `serde_json` is already a dependency (Cargo.toml). There is no JSON-RPC crate; hand-roll framing
  (`Content-Length: N\r\n\r\n` + N bytes of JSON).
- New files under tests/ are their own cargo test targets; no Cargo.toml edit is needed for tests/lsp.rs.
- flake.nix devShell (`rg -n 'buildInputs' flake.nix`, ~25-28) has no `tinymist`; `rheo lsp` needs it
  on PATH.
- Fixture projects: `TestCase::new("cases/<name>")` + `copy_project_to_test_store(...)` (see
  tests/watch.rs) gives a mutable copy; `TempProject::new(..).file(..)` builds one inline
  (src/helpers/project.rs).

## Steps

1. Add `tinymist` to the devShell buildInputs in flake.nix.
2. Create src/helpers/lsp.rs with `pub struct LspSession`:
   - `LspSession::start(project_root: &Path) -> LspSession` spawns `rheo_cli_command()` + `lsp` with
     cwd = project root, piped stdio, own process group; a reader thread decodes framed messages from
     stdout into a channel; stderr goes into a log string.
   - `request(method, params) -> serde_json::Value` (assigns ids, waits for the matching response with a
     timeout, panics with the stderr log on timeout or error), `notify(method, params)`,
     `wait_for_notification(method, predicate, timeout) -> Value` (buffering others), and
     `initialize(root_uri)` doing `initialize` + `initialized`.
   - `open(path, text)`, `change(path, text)`, `save(path)` helpers for `textDocument/did*`.
   - `Drop` sends `shutdown` + `exit` best-effort, then kills the process group.
   - `pub fn tinymist_available() -> bool` (PATH lookup). Tests that need it return early with an
     `eprintln!("skipping: tinymist not on PATH")` when it is missing.
   Register the module in src/helpers/mod.rs.
3. tests/lsp.rs: `initialize_round_trips` — start on a copy of a small case (e.g. cases/math), initialize,
   assert the result has `capabilities`, then shut down cleanly (process exits within the timeout).

## Non-goals

- No feature tests beyond the smoke test (later birds in this tracker add them, one per rheo feature).
- No changes in ../rheo.

## VERIFY

1. `RHEO_BIN=../rheo/target/debug/rheo cargo test --test lsp` passes after `cargo build` in ../rheo
   (or with `RHEO_MANIFEST=../rheo/Cargo.toml`), inside the devShell.
2. `cargo fmt --check && cargo clippy --tests -- -D warnings` pass.

## Project rules (from `CLAUDE.md` and `README.md` in the repo root; read both)

- Run tests as `RHEO_MANIFEST=../rheo/Cargo.toml TYPST_IGNORE_SYSTEM_FONTS=1 cargo test ...`, or with
  `RHEO_BIN=<path to a built rheo>` (preferred for LSP tests: `cargo run` mixes cargo's output and build
  time into the spawned process). In a bd flight, run `scripts/flight-setup.sh <flight-path>` first.
- `cargo fmt --check && cargo clippy --tests -- -D warnings` must pass.
- rheo-tests tests rheo from outside, as a subprocess; it depends on rheo's crates by path
  (`../rheo/crates/*`). A rheo change and its tests pair by branch name: the rheo-tests branch is
  `rheo/<rheo-branch>` (README "Branch naming convention").