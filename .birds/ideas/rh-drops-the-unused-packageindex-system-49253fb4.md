---
id: rh-drops-the-unused-packageindex-system-49253fb4
short-id: '49'
title: Drops the unused PackageIndex::system
created-at: 2026-12-26T16:15:56+01:00
priority: 1
labels:
- austringer
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T16:18:23+01:00
---
## Goal

`PackageIndex::system` is gone. Nothing calls it.

## Facts

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

- `crates/core/src/packages/manifest.rs` ~426: `pub fn system(import_paths: &[String]) -> Self { Self::new(import_paths, &typst_package_search_dirs(None)) }`. It is gated `#[cfg(any(test, feature = "test-util"))]` alongside `PackageIndex::new`.
- `rg -n 'PackageIndex::system|::system\(' crates tests --type rust` finds only the definition (checked 2026-12-26).
- `typst_package_search_dirs` has other callers (~73, ~438) and stays.

## Steps

1. Delete `system`, its doc comment and its cfg attribute.
2. Re-run the `rg` above to confirm nothing called it.

## Touches

Touches: crates/core/src/packages/manifest.rs

## Verify

1. `cargo fmt --check && cargo clippy --all-targets -- -D warnings` at the repo root is clean.
2. `cargo test -p rheo-core` passes.