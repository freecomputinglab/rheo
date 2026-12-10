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
# Completes labels from other pages

Goal: typing a reference to a label in one page offers labels defined on other pages of the project, ranked against what was typed, and never rheo's internal labels (`rheo-meta:`, `rheo-ligament:`).

Touches: tests/tests/lsp_completion.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): label completion merges every label rheo
  compiled with the page child's own, ranks them against the typed text, and drops rheo's reserved labels. Read
  `crates/cli/src/lsp/proxy/completion.rs` and `crates/cli/src/lsp/proxy/labels.rs` (the latter filters the
  `rheo-meta:` and `rheo-ligament:` prefixes; anchor: `rg -n 'RESERVED_META_LABEL_PREFIX' crates/cli/src/lsp`).

## Fixture

An inline `TempProject` with two pages: b.typ defines `= Beta <beta-section>` and `= Bravo <bravo-section>`; a.typ is being edited.

## Steps

1. Open both pages; change a.typ's text to end in `@b` and request `textDocument/completion` at the end.
2. Assert the items include `beta-section` and `bravo-section`.
3. Assert no item label starts with `rheo-meta:` or `rheo-ligament:`.
4. Change the text to end in `@bra`; assert `bravo-section` ranks above `beta-section`.

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_completion`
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
