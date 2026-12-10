---
id: rt-lsp-rheo-diagnostics-118bc54f
short-id: '11'
title: lsp rheo diagnostics
created-at: 2026-11-22T10:43:01+01:00
priority: 3
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
# Shows rheo's project errors next to tinymist's

Goal: on save, `rheo lsp` adds rheo's whole-project errors to tinymist's page diagnostics, merged per file, and clears them when fixed.

Touches: tests/tests/lsp_diagnostics.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): rheo's own project-wide check runs beside
  tinymist's per-page diagnostics and both are merged into one list per file (`"source": "rheo"` marks rheo's).
  Read `crates/cli/src/lsp/diagnostics.rs`, starting from its module doc comment.

## Fixture

An inline `TempProject` with two pages: a.typ (being edited) and b.typ, which references a label that a.typ defines (`@alpha` in b.typ, `= A <alpha>` in a.typ).

## Steps

1. Open a.typ; change it so it no longer defines `<alpha>`; send didSave.
2. Wait for `publishDiagnostics` for b.typ and assert it holds an error mentioning `alpha` with `source` `rheo` (b.typ is not open, so only rheo's whole-project check can see it).
3. Restore `<alpha>` in a.typ and save; assert b.typ's diagnostics become empty.
4. Put a Typst syntax error in a.typ (unsaved change) and assert a.typ's diagnostics include tinymist's error; save and assert tinymist's error is still there alongside any rheo one (neither source erases the other).

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_diagnostics`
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
