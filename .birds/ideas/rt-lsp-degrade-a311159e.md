---
id: rt-lsp-degrade-a311159e
short-id: a3
title: lsp degrade
created-at: 2026-11-22T10:43:01+01:00
priority: 3
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
# Keeps answering when the project cannot load

Goal: when rheo cannot load the project (for example an invalid `rheo.toml`), `rheo lsp` falls back to passing messages straight to tinymist instead of failing, so ordinary Typst features keep working.

Touches: tests/tests/lsp_degrade.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): the failure policy "fail open to
  passthrough, never closed to silence". Read the doc comment above `pub struct TinymistProxy` in
  `crates/cli/src/lsp/proxy.rs` (anchor: `rg -n 'fail open to passthrough' crates/cli/src/lsp`, one hit): a
  project that cannot open proxies bare for the session with one `window/showMessage` warning. Its own unit test
  is the one asserting `dropped to passthrough` in the same file.

## Fixture

An inline `TempProject` whose `rheo.toml` is invalid TOML, with one page that has `#let x = 1` and a use of `x`.

## Steps

1. Start and initialize; assert initialize succeeds.
2. Open the page and request hover on the use of `x`; assert a response arrives (not an error, not a timeout).
3. Assert the server process is still running.

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_degrade`
   passes inside the devShell.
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
