---
id: rh-scenario-tests-build-rheo-once-instead-92223170
short-id: '92'
title: Scenario tests build rheo once instead of cargo run per test
created-at: 2026-12-26T16:11:21+01:00
priority: 1
labels:
- austringer
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T16:14:18+01:00
---
## Goal

Without `RHEO_BIN`, integration tests that start `rheo watch` build the binary once per test process and exec it, so cargo lock waits no longer eat the 30 s startup limit.

## Facts

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

- `tests/src/helpers/cli.rs`, `pub fn rheo_cli_command()`: if `RHEO_BIN` is unset it returns `cargo run --manifest-path <RHEO_MANIFEST or ../Cargo.toml> -p rheo --`, once per call.
- `tests/src/helpers/devserver.rs:18` `const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);` bounds how long `rheo watch` may take to print its URL. That time includes `cargo run`'s own build and lock waits. Seen 2026-12-26: with other cargo builds running, all four `watch_narrow_rookery_notes` tests failed on that timeout, on two runs; with `RHEO_BIN` set they pass.
- The `#[ignore = "needs ../rookery checkout"]` strings in `tests/tests/watch_narrow_rookery_{smoke,notes,structure}.rs` and `"soak; needs ../rookery checkout"` in `_soak.rs` are stale: `rookery_dir()` in `tests/src/helpers/scenario.rs` now defaults to `../../rookery` relative to `tests/`, with a `ROOKERY_DIR` override.

## Steps

1. In `cli.rs`, keep the `RHEO_BIN` branch. Otherwise, use a `static BIN: OnceLock<PathBuf>`: on first call run `cargo build --manifest-path <manifest> -p rheo --message-format=json-render-diagnostics` (or plain `cargo build` then `<target-dir>/debug/rheo`, taking the target dir from `cargo metadata --format-version 1 --no-deps`'s `target_directory`). Panic with cargo's stderr if the build fails. Return `Command::new(<bin>)`. Update the doc comment.
2. Callers append subcommand args directly in both branches now, so check that no caller relies on the `--` prefix (`rg -n 'rheo_cli_command' tests/`).
3. Reword the ignore strings to `"needs a rookery checkout (ROOKERY_DIR)"` (keep `soak; ` on the soak one).

## Touches

Touches: tests/src/helpers/cli.rs, tests/tests/watch_narrow_rookery_smoke.rs, tests/tests/watch_narrow_rookery_notes.rs, tests/tests/watch_narrow_rookery_structure.rs, tests/tests/watch_narrow_rookery_soak.rs (ignore strings only)

## Verify

1. `(cd tests && cargo fmt --check && cargo clippy --all-targets -- -D warnings)` is clean.
2. With `RHEO_BIN` unset, `(cd tests && cargo test --test harness)` passes, and `cargo test --test watch_narrow` (or whichever non-ignored test starts `rheo watch`) passes.
3. `rg -n 'needs ../rookery' tests` prints nothing.