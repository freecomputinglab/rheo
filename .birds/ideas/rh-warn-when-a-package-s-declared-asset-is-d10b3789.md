---
id: rh-warn-when-a-package-s-declared-asset-is-d10b3789
short-id: d1
title: Warn when a package's declared asset is missing
created-at: 2026-12-12T12:55:05+01:00
priority: 3
labels:
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T15:58:16+01:00
---
## Problem

When a package's `typst.toml` declares an asset (e.g. `[tool.rheo.html] css_stylesheet = "dist/sidebar.css"`) and that file does not exist in the resolved package directory, rheo silently drops it. The page builds, links none of the package's CSS/JS, and nothing is logged. This hid a real bug (detection reading a stale, unbuilt package checkout with no `dist/`) behind a page that just looked unstyled.

The silence comes from `AssetSource::warns_on_missing` in `crates/core/src/assets/mod.rs`:

```rust
fn warns_on_missing(&self) -> bool {
    matches!(self, AssetSource::User)
}
```

Its doc comment claims a package file's absence is "routine rather than misconfiguration". That is wrong: a package naming a file it does not ship is a broken package or a broken resolution, and the author should hear about it. Only `AssetSource::ProjectDefault` (the root convention path rheo proposes on its own, e.g. a `style.css` the project may not have) is routinely absent.

## Steps

1. Locate `rg -nF 'fn warns_on_missing(&self)' crates` — one hit, `crates/core/src/assets/mod.rs` ~line 65, in `impl AssetSource`. Change the body to `!matches!(self, AssetSource::ProjectDefault)`, and rewrite its doc comment to two lines: a project override or a package-declared file warns when missing; only the root-convention default is routinely absent.

2. The warning is emitted in `fn copy_group(` (same file, `impl AssetResolver`), at `rg -nF '"asset override path not found, skipping"' crates` — one hit. Its message is wrong for a package file. Make the message depend on the source: keep `"asset override path not found, skipping"` for `AssetSource::User`; for `AssetSource::Package { source_root, .. }` emit `"package asset not found, skipping"` and include `package_root = %source_root.display()` as a field so the log names which on-disk copy was read. Keep the existing `plugin`, `asset`, `path` fields. A small `match` on `entry.source` inside the existing `else if` is enough; do not add a new helper type for this.

3. Update the test `fn test_warns_on_missing_only_for_user` (`rg -nF 'fn test_warns_on_missing_only_for_user' crates`, ~line 736): rename it `test_warns_on_missing_except_project_default`, and flip the `AssetSource::Package { .. }` assertion to `assert!(...warns_on_missing())`. Keep the `User` (true) and `ProjectDefault` (false) assertions.

4. Check `fn test_resolve_assets_package_block_optional_missing_skips` (`rg -nF 'fn test_resolve_assets_package_block_optional_missing_skips' crates`): it must still pass — the asset is still skipped, only now with a warning. Do not change its assertions.

## Non-goals

- Do not turn a missing package asset into an error; it stays a skipped asset plus a `warn!`.
- Do not change source-mode block merging (`assets_for` in `crates/core/src/packages/manifest.rs`).
- Do not change how packages are resolved — a separate bird fixes the stale-directory resolution.
- Do not touch `ProjectDefault` behaviour.

## Verify

- `cargo test warns_on_missing` passes, running the renamed test.
- `cargo test` passes.
- `cargo fmt && cargo clippy -- -D warnings` clean.
- Manual: in a scratch package dir with `typst.toml` declaring `[tool.rheo.html] css_stylesheet = "dist/missing.css"` used via a `[packages.<ns>] path = ...` table, `cargo run -- compile <project> --html` logs a WARN containing `package asset not found` and the package root.

Touches: crates/core/src/assets/mod.rs