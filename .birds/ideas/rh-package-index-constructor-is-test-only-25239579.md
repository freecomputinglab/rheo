---
id: rh-package-index-constructor-is-test-only-25239579
short-id: '25'
title: Package index constructor is test-only
created-at: 2026-12-26T16:00:28+01:00
priority: 1
labels:
- austringer
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T16:15:32+01:00
---
## Problem

`PackageIndex::new(import_paths, search_dirs)` in `crates/core/src/packages/manifest.rs` (`rg -n 'pub fn new\(import_paths' crates/core/src/packages/manifest.rs`) builds a package index by probing search directories directly, bypassing `PackageResolver`. Production code never calls it; only tests do: the unit tests in `manifest.rs` and the integration tests in `tests/tests/manifest_packages.rs` (`rg -n 'PackageIndex::new' tests crates`). Because it is public and resolver-free, it hid a bug where asset detection and the compile disagreed about which copy of a package to read: the tests exercised a path production does not take.

## Steps

1. Gate `PackageIndex::new` so production code cannot reach it: add a `test-util` cargo feature to `rheo-core` (off by default), mark the function `#[cfg(any(test, feature = "test-util"))]`, and have the `tests/` workspace enable `rheo-core/test-util` in its `Cargo.toml` dev-dependency. Follow the existing feature style in `crates/core/Cargo.toml`.
2. Add one sentence to its doc comment saying it bypasses the resolver and exists for tests that point at a fixture directory.
3. Do not change any test's behaviour.

## Verify

1. `cargo build -p rheo-core` (feature off) succeeds, and `rg -n 'PackageIndex::new' crates --glob '!*test*'` shows no production caller.
2. `cargo test -p rheo-core` passes, and `(cd tests && cargo test --test manifest_packages)` passes.
3. `cargo clippy --all-targets -- -D warnings` clean.

Touches: crates/core/Cargo.toml, crates/core/src/packages/manifest.rs, tests/Cargo.toml