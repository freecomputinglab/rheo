---
id: rt-lsp-label-completion-bb7d4f2e
short-id: bb
title: lsp label completion
created-at: 2026-11-22T10:43:00+01:00
priority: 3
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
Filed in the old rheo-tests repo; its paths are now under `tests/` in rheo.

# Completes labels from other pages

Goal: typing a reference to a label in one page offers labels defined on other pages of the project, ranked against what was typed, and never rheo's internal labels (`rheo-meta:`, `rheo-ligament:`).

Touches: tests/lsp_completion.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  src/helpers/lsp.rs (`rg -n 'pub struct LspSession' src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo change(s) in the other tracker, which must have landed in ../rheo first — check each with
  `bd --root ../rheo status <id>` (must print `status: retired`; if not, stop and report):
  - `rh-rank-label-completions-from-the-bundle-0e0c1f6f`
  Read each with `bd --root ../rheo show <id>` for the behaviour this test pins down.

## Fixture

An inline `TempProject` with two pages: b.typ defines `= Beta <beta-section>` and `= Bravo <bravo-section>`; a.typ is being edited.

## Steps

1. Open both pages; change a.typ's text to end in `@b` and request `textDocument/completion` at the end.
2. Assert the items include `beta-section` and `bravo-section`.
3. Assert no item label starts with `rheo-meta:` or `rheo-ligament:`.
4. Change the text to end in `@bra`; assert `bravo-section` ranks above `beta-section`.

## Non-goals

- No changes in ../rheo, and no edits to src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. `RHEO_BIN=../rheo/target/debug/rheo cargo test --test lsp_completion` passes inside the devShell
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