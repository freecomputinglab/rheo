---
id: rh-say-when-a-flat-manifest-is-unreadable-e02ad0de
short-id: e0
title: Say when a flat manifest is unreadable
created-at: 2026-12-27T10:55:29+01:00
priority: 2
labels:
- austringer
- feat-flat-package-dirs
deps: []
closed: true
closed-at: 2026-12-27T10:57:34+01:00
---
## Goal

When a flat package directory's `typst.toml` exists but cannot be read or parsed, or has no valid `[package] version`, the not-found error must say so, instead of reading exactly like a missing package. Today a typo in a flat manifest gives `@ns/x:1.0.0 not found at <dir>` with no hint that `<dir>/../typst.toml` was found and rejected.

All paths are relative to the rheo repo root.

Touches: crates/core/src/packages/mod.rs

## Where (checked at filing)

- `fn flat_manifest_version` (`rg -n 'fn flat_manifest_version' crates/core/src`) returns `Option<PackageVersion>`, collapsing "no file", "unreadable", "bad TOML", and "no/invalid version" into `None` with `?`/`.ok()?`.
- `fn package_dir` (same file) stores that into `NotFound { dir, declared }`.
- `NotFound::mismatch` (`rg -n 'fn mismatch' crates/core/src/packages/mod.rs`) appends `: <dir>/typst.toml declares X` when `declared` is `Some`, else the empty string. Callers in `path.rs` and `git.rs` append its result to their own messages; they need no change if `mismatch()` keeps its signature.

## Decisions already made

- A missing `typst.toml` stays silent (empty clause), exactly as today.
- A present-but-unusable manifest appends `: <path>/typst.toml has no readable [package] version` (path printed the same way `mismatch` prints it today). Do not include the underlying parse error text.
- Represent this by replacing `declared: Option<PackageVersion>` with a small private enum, e.g. `enum Flat { Missing, Unusable, Declares(PackageVersion) }`, returned by `flat_manifest_version` (rename it if you like). Keep it private to the module.

## Steps

1. Change `flat_manifest_version` to distinguish: file absent (`!dir.join("typst.toml").exists()`) → `Missing`; anything else failing → `Unusable`; success → `Declares(v)`.
2. Update `package_dir`: `Declares(v)` with `v == spec.version` → `Ok(flat)`; otherwise `Err(NotFound { dir, flat })`.
3. Update `mismatch()` for the three cases as decided above.
4. Update the existing test `package_dir_reports_flat_version_mismatch` to the new field, and add one test writing `<tmp>/core/typst.toml` with content `not toml [[[` and asserting `mismatch()` ends with `core/typst.toml has no readable [package] version`. Tests live in the existing `mod tests` of the same file.

## Done when

`just test` and `just lint` pass (run `cargo fmt` first; `just lint` checks formatting).