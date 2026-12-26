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

> Parked 2026-12-26 by the operator: not to be implemented yet.

# Drives `rheo lsp` over stdio from a test

Goal: the `tests/` suite can start `rheo lsp` (rheo's new language server, which proxies a `tinymist lsp`
child), send it LSP requests and notifications, and read its responses and notifications with
timeouts — the shared helper every later LSP test in this tracker uses. Includes one smoke test.

Touches: tests/src/helpers/lsp.rs, tests/src/helpers/mod.rs, tests/tests/lsp.rs

**`rheo lsp` already exists in the code**, so there is no prerequisite bird. Confirm with
`rg -n 'build_lsp_command' crates/cli/src/lib.rs` (matches in `lib.rs`); if it prints nothing, stop and report.
The server lives in `crates/cli/src/lsp/` (start from `mod.rs` and `router.rs`): the process an editor starts is a
router that starts one child `rheo lsp` per project, and each child is the single-project proxy over a `tinymist`
child. The tests talk to that process over stdio exactly as an editor would. The root `flake.nix` devShell
already has `tinymist` (`rg -n 'tinymist' flake.nix`), so there is no flake edit.

## Facts (verified at filing)

- `rg -n -F 'pub fn rheo_cli_command' tests/src` — tests/src/helpers/cli.rs (~10): builds the `Command` for rheo
  (`RHEO_BIN` if set, else `cargo run --manifest-path ${RHEO_MANIFEST:-../Cargo.toml} -p rheo --`: it defaults to the
  repo's root manifest); callers append args.
- The closest existing driver is `StdinWatch` in tests/src/helpers/devserver.rs
  (`rg -n -F 'struct StdinWatch' tests/src`, ~237): spawns a long-running rheo with piped stdin, its own
  process group (`set_own_process_group`, `cmd.process_group(0)`), hand-rolled deadline loops, and
  `impl Drop` killing the group (`kill_group`, `libc::kill(-pid, SIGKILL)`), which also runs on panic.
  Copy those patterns. Do NOT reuse its `spawn_reader` for stdout: LSP stdout is Content-Length framed,
  not lines (stderr can still go through a line reader into a log for failure messages).
- `serde_json` is already a dependency (tests/Cargo.toml). There is no JSON-RPC crate; hand-roll framing
  (`Content-Length: N\r\n\r\n` + N bytes of JSON).
- New files under tests/tests/ are their own cargo test targets; no Cargo.toml edit is needed for
  tests/tests/lsp.rs.
- `rheo lsp` needs `tinymist` on PATH; the root flake devShell already provides it.
- Fixture projects: `TestCase::new("cases/<name>")` + `copy_project_to_test_store(...)` (see
  tests/tests/watch.rs) gives a mutable copy; `TempProject::new(..).file(..)` builds one inline
  (tests/src/helpers/project.rs).

## Steps

1. Create tests/src/helpers/lsp.rs with `pub struct LspSession`:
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
   Register the module in tests/src/helpers/mod.rs.
2. tests/tests/lsp.rs: `initialize_round_trips` — start on a copy of a small case (e.g. tests/cases/math), initialize,
   assert the result has `capabilities`, then shut down cleanly (process exits within the timeout).

## Non-goals

- No feature tests beyond the smoke test (later birds in this tracker add them, one per rheo feature).
- No changes outside `tests/`.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp` passes
   inside the devShell.
2. `cd tests && cargo fmt --check && cargo clippy --tests -- -D warnings` pass.

## Project rules (see `TESTING.md` at the repo root and `tests/CLAUDE.md`; read both)

- Run tests from `tests/` (its own Cargo workspace inside this repo, with path dependencies `../crates/*`).
  The harness sets `TYPST_IGNORE_SYSTEM_FONTS=1` itself. For LSP tests prefer a prebuilt binary: run
  `cargo build` at the repo root, then `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test <name>`
  (`cargo run` mixes cargo's output and build time into the spawned process). Without `RHEO_BIN`, the helpers
  fall back to `cargo run -p rheo` against the repo's root `Cargo.toml` (`tests/src/helpers/cli.rs` defaults
  `RHEO_MANIFEST` to `../Cargo.toml`), so `RHEO_MANIFEST` is not needed.
- `cd tests && cargo fmt --check && cargo clippy --tests -- -D warnings` must pass.
- `tests/` tests rheo from outside, as a subprocess. Tests and the code they pin change in one commit, so there
  is no branch pairing.
