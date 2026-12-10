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
Filed in the old rheo-tests repo; its paths are now under `tests/` in rheo.

# Completes and resolves waterline's ideas

Goal: on the real waterline rookery project, the label features work for labels rookery mints at compile time: a weeknote's ideas complete after `@idea:26w`, and go-to-definition on one lands in its weeknote file. Machine-local and opt-in, like the existing waterline watch test.

Touches: tests/lsp_waterline.rs

## Depends on

- rt bird `rt-lsp-harness-3a64f3da` ("Drives `rheo lsp` over stdio from a test"): `LspSession` in
  src/helpers/lsp.rs (`rg -n 'pub struct LspSession' src`) with `start`, `initialize`, `request`,
  `notify`, `wait_for_notification`, `open`/`change`/`save` and `tinymist_available()`.
- rheo change(s) in the other tracker, which must have landed in ../rheo first — check each with
  `bd --root ../rheo status <id>` (must print `status: retired`; if not, stop and report):
  - `rh-rank-label-completions-from-the-bundle-0e0c1f6f`
  - `rh-lsp-diagnostics-fec62aaf`
  Read each with `bd --root ../rheo show <id>` for the behaviour this test pins down.

## Fixture

Follow tests/watch_narrow_waterline.rs exactly for gating and safety: `#[ignore = "machine-local; needs WATERLINE_DIR"]`, read `WATERLINE_DIR` (pointing at /home/lox/code/waterline/rookery, which has a `rheo.toml`), copy it to a tempdir, and keep its `assert_in_tempdir` guard so the real project is never edited. waterline/rookery/nest/weeknotes/26w29.typ references `@idea:26w28-rheo` (line ~22). Compiles take ~30 s cold, so use generous timeouts (120 s).

## Steps

1. Start on the copy; open nest/weeknotes/26w29.typ; save once to trigger a check.
2. Request completion after inserting `@idea:26w` on a new line; assert at least 10 items starting with `idea:26w`.
3. Request definition on the existing `@idea:26w28-rheo`; assert the URI is the copy's nest/weeknotes/26w28.typ (or report the actual target in the assertion message if rheo's design resolves it elsewhere).
4. Record timings of each step with `eprintln!`.

## Non-goals

- No changes in ../rheo, and no edits to src/helpers/lsp.rs: if a helper is missing, write it as a
  private function in this test file (other LSP test birds run concurrently and share that helper).
- Skip with an `eprintln!` when `tinymist_available()` is false, like the harness smoke test.

## VERIFY

1. `RHEO_BIN=../rheo/target/debug/rheo cargo test --test lsp_waterline` passes inside the devShell
   (after `cargo build` in ../rheo).
2. `cargo fmt --check && cargo clippy --tests -- -D warnings` pass.
3. `cargo test --test lsp_waterline` reports 1 ignored; the real run is
   `RHEO_BIN=../rheo/target/release/rheo WATERLINE_DIR=/home/lox/code/waterline/rookery cargo test --test lsp_waterline -- --ignored --nocapture`
   (human follow-up if the worker cannot reach waterline).

## Project rules (from `CLAUDE.md` and `README.md` in the repo root; read both)

- Run tests as `RHEO_MANIFEST=../rheo/Cargo.toml TYPST_IGNORE_SYSTEM_FONTS=1 cargo test ...`, or with
  `RHEO_BIN=<path to a built rheo>` (preferred for LSP tests: `cargo run` mixes cargo's output and build
  time into the spawned process). In a bd flight, run `scripts/flight-setup.sh <flight-path>` first.
- `cargo fmt --check && cargo clippy --tests -- -D warnings` must pass.
- rheo-tests tests rheo from outside, as a subprocess; it depends on rheo's crates by path
  (`../rheo/crates/*`). A rheo change and its tests pair by branch name: the rheo-tests branch is
  `rheo/<rheo-branch>` (README "Branch naming convention").