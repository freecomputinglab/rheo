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
# Pins definitions to the author's lines through the proxy

Goal: with the proxy rewriting each open page into rheo's injected Typst, every position the editor sends and receives still refers to the author's own lines, and a page that reads rheo's context produces no spurious errors.

Touches: tests/tests/lsp_positions.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): the proxy rewrites each open page into
  the Typst rheo would compile and translates positions both ways. Read `crates/cli/src/lsp/synth.rs` (the
  prefix and the line delta), `crates/cli/src/lsp/proxy/documents.rs` (the rewrite) and
  `crates/cli/src/lsp/proxy/positions.rs` (the translation).

## Fixture

An inline `TempProject` (tests/src/helpers/project.rs) with a `rheo.toml` and one page whose line 3 is `#let greet = [hi]` and line 6 uses `#greet`; a second page with a Typst error on a known line.

## Steps

1. Open the first page, request `textDocument/definition` at the `greet` use on line 6 (0-based 5), and assert the result points to line 3 (0-based 2) of the same file — not a line shifted by the injected prefix.
2. Request `textDocument/hover` at the same spot and assert it returns content (any).
3. Wait for `publishDiagnostics` for the first page and assert it has no errors (rheo's context is inlined, so `sys.inputs` reads do not fail).
4. Open the second page; assert its error diagnostic is on the authored line.

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_positions`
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
