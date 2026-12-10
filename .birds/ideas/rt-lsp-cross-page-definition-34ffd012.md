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
# Jumps from a reference to the page it names

Goal: go-to-definition on a label that names another page (rheo's page handles such as `<chapters:intro>`) lands in that page's file, answered from rheo's own label index rather than by tinymist.

Touches: tests/tests/lsp_cross_page.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): go-to-definition on a label is answered
  from rheo's own label index, which places every label where an author wrote it. Read
  `crates/cli/src/lsp/proxy/definition.rs` (anchor: `rg -n 'struct LabelQuery' crates/cli/src/lsp`, one hit) and
  the cursor-to-label parsing in `crates/cli/src/lsp/proxy/cursor.rs` for what this test pins down.

## Fixture

A copy of `tests/cases/bundle_ref_cross_directory` (`TestCase::new` + `copy_project_to_test_store`, as in tests/tests/watch.rs). Its intro.typ contains `#link(<chapters:intro>)[the nested introduction]` (`rg -n -F '<chapters:intro>' tests/cases/bundle_ref_cross_directory`).

## Steps

1. Open intro.typ and request `textDocument/definition` with the cursor inside `chapters:intro`.
2. Assert the result's URI is the copy's chapters/intro.typ.
3. Same for `<intro>` from chapters/intro.typ back to the root intro.typ.

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_cross_page`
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
