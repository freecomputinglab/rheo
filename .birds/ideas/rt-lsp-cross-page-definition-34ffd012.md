---
id: rt-lsp-cross-page-definition-34ffd012
short-id: '34'
title: lsp cross-page definition
created-at: 2026-11-22T10:43:00+01:00
priority: 3
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
Filed in the old rheo-tests repo; its paths are now under `tests/` in rheo.

# Jumps from a reference to the page it names

Goal: go-to-definition on a label that names another page (rheo's page handles such as `<chapters:intro>`) lands in that page's file, answered by the tinymist child compiling the bundle root.

Touches: tests/lsp_cross_page.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  src/helpers/lsp.rs (`rg -n 'pub struct LspSession' src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo change(s) in the other tracker, which must have landed in ../rheo first — check each with
  `bd --root ../rheo status <id>` (must print `status: retired`; if not, stop and report):
  - `rh-feed-the-bundle-child-its-documents-ba227fb8`
  - `rh-route-label-queries-to-the-bundle-child-ff5edcae`
  Read each with `bd --root ../rheo show <id>` for the behaviour this test pins down.

## Fixture

A copy of `cases/bundle_ref_cross_directory` (`TestCase::new` + `copy_project_to_test_store`, as in tests/watch.rs). Its intro.typ contains `#link(<chapters:intro>)[the nested introduction]` (`rg -n -F '<chapters:intro>' cases/bundle_ref_cross_directory`).

## Steps

1. Open intro.typ and request `textDocument/definition` with the cursor inside `chapters:intro`.
2. Assert the result's URI is the copy's chapters/intro.typ.
3. Same for `<intro>` from chapters/intro.typ back to the root intro.typ.

## Non-goals

- No changes in ../rheo, and no edits to src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. `RHEO_BIN=../rheo/target/debug/rheo cargo test --test lsp_cross_page` passes inside the devShell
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