---
id: rh-tests-workspace-passes-clippy-on-all-b8fa0153
short-id: b8
title: Tests workspace passes clippy on all targets
created-at: 2026-12-26T16:14:41+01:00
priority: 1
labels:
- austringer
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T16:19:21+01:00
---
## Goal

`(cd tests && cargo clippy --all-targets -- -D warnings)` is clean, and `tests/README.md` describes how the helpers invoke rheo today.

## Facts

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

- Reported 2026-12-26: clippy with `--all-targets -D warnings` fails in `tests/tests/harness.rs`:
  - about a dozen `useless_format` hits (e.g. ~line 545, `project.manifest(&format!(` with no arguments);
  - 2 `type_complexity` at ~line 270 (`[(&str, bool, &dyn Fn(&Path)); 3]`);
  - 1 `cmp_owned`.
  The reporter said about 100 errors in total. Run clippy first and work from its real list.
- `tests/README.md:82-83`: `RHEO_MANIFEST` is described as being for `cargo run -p rheo`, and `RHEO_BIN` as avoiding `cargo run -p rheo --`. Now `rheo_cli_command()` in `tests/src/helpers/cli.rs` builds rheo once per test process with `cargo build -p rheo --manifest-path <RHEO_MANIFEST or ../Cargo.toml>`, then execs `<target_directory>/debug/rheo`. `RHEO_BIN` skips the build.

## Steps

1. Run `cargo clippy --all-targets -- -D warnings` in `tests/`. Fix each lint the way clippy suggests: drop no-argument `format!` (pass the literal, or `.to_string()` where an owned String is needed), add a `type` alias for the complex tuple, and compare borrowed forms. No `#[allow]` unless a fix would change what a test checks; if you add one, give the reason in the report.
2. Reword the README lines 82-83 to match the helper.

## Non-goals

- No assertion or test-behaviour change.

## Touches

Touches: tests/tests/harness.rs, tests/README.md, other tests/ files only if clippy names them

## Verify

1. `(cd tests && cargo fmt --check && cargo clippy --all-targets -- -D warnings)` is clean.
2. `(cd tests && cargo test --test harness)` passes.