---
id: rt-lsp-waterline-397e35c8
short-id: '39'
title: lsp waterline
created-at: 2026-11-22T10:43:01+01:00
priority: 2
labels:
- feat-rheo-lsp
deps:
- blocked-by:rt-lsp-harness-3a64f3da
closed: false
---
# Completes and resolves waterline's ideas

Goal: on the real waterline rookery project, the label features work for labels rookery mints at compile time: a weeknote's ideas complete after `@idea:26w`, and go-to-definition on one lands in its weeknote file. Machine-local and opt-in, like the existing waterline watch test.

Touches: tests/tests/lsp_waterline.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  tests/src/helpers/lsp.rs (`rg -n 'pub struct LspSession' tests/src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo behaviour (already in the code; no prerequisite birds remain): label completion and go-to-definition
  come from rheo's label index. Read `crates/cli/src/lsp/proxy/completion.rs`,
  `crates/cli/src/lsp/proxy/definition.rs` and the merged diagnostics in `crates/cli/src/lsp/diagnostics.rs`.

## Fixture

Follow tests/tests/watch_narrow_waterline.rs exactly for gating and safety: `#[ignore = "machine-local; needs WATERLINE_DIR"]`, read `WATERLINE_DIR` (pointing at /home/lox/code/waterline/rookery, which has a `rheo.toml`), copy it to a tempdir, and keep its `assert_in_tempdir` guard so the real project is never edited. waterline/rookery/nest/weeknotes/26w29.typ references `@idea:26w28-rheo` (line ~22). Compiles take ~30 s cold, so use generous timeouts (120 s).

## Steps

1. Start on the copy; open nest/weeknotes/26w29.typ; save once to trigger a check.
2. Request completion after inserting `@idea:26w` on a new line; assert at least 10 items starting with `idea:26w`.
3. Request definition on the existing `@idea:26w28-rheo`; assert the URI is the copy's nest/weeknotes/26w28.typ (or report the actual target in the assertion message if rheo's design resolves it elsewhere).
4. Record timings of each step with `eprintln!`.

## Non-goals

- No changes outside `tests/`, and no edits to tests/src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. After `cargo build` at the repo root, `cd tests && RHEO_BIN=../target/debug/rheo cargo test --test lsp_waterline`
   passes inside the devShell.
2. `cd tests && cargo fmt --check && cargo clippy --tests -- -D warnings` pass.
3. `cd tests && cargo test --test lsp_waterline` reports 1 ignored; the real run (after `cargo build --release` at the
   repo root) is
   `cd tests && RHEO_BIN=../target/release/rheo WATERLINE_DIR=/home/lox/code/waterline/rookery cargo test --test lsp_waterline -- --ignored --nocapture`
   (human follow-up if the worker cannot reach waterline).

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
