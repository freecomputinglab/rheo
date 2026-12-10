---
id: rt-lsp-positions-f19de0de
short-id: f19
title: lsp positions
created-at: 2026-11-22T10:43:00+01:00
priority: 3
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
Filed in the old rheo-tests repo; its paths are now under `tests/` in rheo.

# Pins definitions to the author's lines through the proxy

Goal: with the proxy rewriting each open page into rheo's injected Typst, every position the editor sends and receives still refers to the author's own lines, and a page that reads rheo's context produces no spurious errors.

Touches: tests/lsp_positions.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  src/helpers/lsp.rs (`rg -n 'pub struct LspSession' src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo change(s) in the other tracker, which must have landed in ../rheo first — check each with
  `bd --root ../rheo status <id>` (must print `status: retired`; if not, stop and report):
  - `rh-rewrite-open-documents-through-synthesis-7ac6fb7d`
  - `rh-wire-position-translation-into-the-proxy-5bfcb5c8`
  - `rh-core-lsp-mode-9af3f402`
  Read each with `bd --root ../rheo show <id>` for the behaviour this test pins down.

## Fixture

An inline `TempProject` (src/helpers/project.rs) with a `rheo.toml` and one page whose line 3 is `#let greet = [hi]` and line 6 uses `#greet`; a second page with a Typst error on a known line.

## Steps

1. Open the first page, request `textDocument/definition` at the `greet` use on line 6 (0-based 5), and assert the result points to line 3 (0-based 2) of the same file — not a line shifted by the injected prefix.
2. Request `textDocument/hover` at the same spot and assert it returns content (any).
3. Wait for `publishDiagnostics` for the first page and assert it has no errors (rheo's context is inlined, so `sys.inputs` reads do not fail).
4. Open the second page; assert its error diagnostic is on the authored line.

## Non-goals

- No changes in ../rheo, and no edits to src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. `RHEO_BIN=../rheo/target/debug/rheo cargo test --test lsp_positions` passes inside the devShell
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