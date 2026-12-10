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
Filed in the old rheo-tests repo; its paths are now under `tests/` in rheo.

# Shows rheo's project errors next to tinymist's

Goal: on save, `rheo lsp` adds rheo's whole-project errors to tinymist's page diagnostics, merged per file, and clears them when fixed.

Touches: tests/lsp_diagnostics.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  src/helpers/lsp.rs (`rg -n 'pub struct LspSession' src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo change(s) in the other tracker, which must have landed in ../rheo first — check each with
  `bd --root ../rheo status <id>` (must print `status: retired`; if not, stop and report):
  - `rh-lsp-diagnostics-fec62aaf`
  - `rh-check-with-buffers-7e50baab`
  Read each with `bd --root ../rheo show <id>` for the behaviour this test pins down.

## Fixture

An inline `TempProject` with two pages: a.typ (being edited) and b.typ, which references a label that a.typ defines (`@alpha` in b.typ, `= A <alpha>` in a.typ).

## Steps

1. Open a.typ; change it so it no longer defines `<alpha>`; send didSave.
2. Wait for `publishDiagnostics` for b.typ and assert it holds an error mentioning `alpha` with `source` `rheo` (b.typ is not open, so only rheo's whole-project check can see it).
3. Restore `<alpha>` in a.typ and save; assert b.typ's diagnostics become empty.
4. Put a Typst syntax error in a.typ (unsaved change) and assert a.typ's diagnostics include tinymist's error; save and assert tinymist's error is still there alongside any rheo one (neither source erases the other).

## Non-goals

- No changes in ../rheo, and no edits to src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. `RHEO_BIN=../rheo/target/debug/rheo cargo test --test lsp_diagnostics` passes inside the devShell
   (after `cargo build` in ../rheo).
2. `cargo fmt --check && cargo clippy --tests -- -D warnings` pass.


## Project rules (from `CLAUDE.md` and `README.md` in the repo root; read both)

- Run tests as `RHEO_MANIFEST=../rheo/Cargo.toml TYPST_IGNORE_SYSTEM_FONTS=1 cargo test ...`, or with
  `RHEO_BIN=<path to a built rheo>` (preferred for LSP tests: `cargo run` mixes cargo's output and build
  time into the spawned process). In a bd flight, run `scripts/flight-setup.sh <flight-path>` first.
- `cargo fmt --check && cargo clippy --tests -- -D warnings` must pass.
- rheo-tests tests rheo from outside, as a subprocess; it depends on rheo's crates by path
  (`../rheo/crates/*`). A rheo change and its tests pair by branch name: the rheo-tests branch is
  `rheo/<rheo-branch>` (README "Branch naming convention").