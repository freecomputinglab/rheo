---
id: rt-lsp-recompile-storm-fe8e6b20
short-id: fe
title: lsp recompile storm
created-at: 2026-11-22T10:43:00+01:00
priority: 3
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
# Keeps a broken page from recompiling in a loop

Goal: a page with a compile error does not make `rheo lsp` republish diagnostics continuously. rheo-analyzer's spike measured ~195 `publishDiagnostics` in 10 s when tinymist's pinned main existed only in memory; the fix gives it a file on disk.

Touches: tests/tests/lsp_recompile.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): `crates/cli/src/lsp/proxy.rs` supervises
  the `tinymist` child that compiles the page being edited (anchor: `rg -n 'Supervises the .tinymist. child' crates/cli/src/lsp`,
  one hit). The measurement and the fix are in `docs/lsp/spikes/tinymist-recompile-loop.md` (a disk-backed pinned
  main file stops the loop).

## Fixture

An inline `TempProject` with one page containing an error (e.g. `#undefined-function()`).

## Steps

1. Open the page and wait for its first `publishDiagnostics` with an error.
2. Then count every `publishDiagnostics` notification for 10 seconds without sending anything.
3. Assert the count is at most 5 (healthy behaviour is about 2; the loop gives about 195).

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_recompile`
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
