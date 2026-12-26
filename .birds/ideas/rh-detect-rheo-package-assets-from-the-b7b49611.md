---
id: rh-detect-rheo-package-assets-from-the-b7b49611
short-id: b7
title: Detect @rheo package assets from the copy the compile uses
created-at: 2026-12-12T12:55:05+01:00
priority: 3
labels:
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T15:57:46+01:00
---
## Problem

Package **asset detection** and the **Typst compile** disagree about which on-disk copy of a built-in `@rheo/...` package to use. When a project has no `[packages.rheo]` table:

- The compile (`World::path_for_id` → `PackageResolver::obtain`) routes `@rheo` to the built-in releases backend (`self.rheo.obtain(spec)`), which reads `~/.cache/typst/packages` and otherwise downloads from `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages`. It never looks at `~/.local/share/typst/packages`.
- Asset detection (`resolve_package` in `crates/core/src/packages/manifest.rs`) only calls `resolver.obtain` when `resolver.is_configured(namespace, name)` is true. `is_configured` is false for the built-in `@rheo` (it only checks `[packages.<ns>]` tables), so detection falls back to `find_package_in_dirs` over `typst_package_search_dirs`, which probes `~/.local/share/typst/packages` **first**.

Observed failure: a stale, never-built checkout of the packages repo at `~/.local/share/typst/packages/rheo/` made detection read that copy's `typst.toml`, whose `dist/sidebar.css` and `dist/lib.js` do not exist. The compile still used the good cached release, so pages rendered with content but with no package CSS or JS, and nothing reported an error. (A separate bird makes missing package assets warn.)

## Fix

Make detection route exactly the namespaces the compile routes through the resolver's own backends. Concretely: `resolve_package` must call `resolver.obtain` for a configured pair **or** for the `rheo` namespace, and use `find_package_in_dirs` only for everything else (e.g. `@preview`, whose compile path is Typst's own system lookup and already matches the directory probe).

## Steps

1. In `crates/core/src/packages/mod.rs`, inside `impl PackageResolver`, add a method next to `is_configured` (find it with `rg -nF 'pub fn is_configured(&self' crates` — one hit, `mod.rs` ~line 194):

   ```rust
   /// Whether `obtain` serves this pair from one of rheo's own backends
   /// (a `[packages.<ns>]` table or the built-in `@rheo` releases) rather
   /// than Typst's system package directories.
   pub fn serves(&self, namespace: &str, name: &str) -> bool {
       self.is_configured(namespace, name) || namespace == "rheo"
   }
   ```

   This must mirror the match in `pub fn obtain(&self, spec: &PackageSpec)` in the same impl (~line 167), whose arms are: configured source → `source.backend.obtain`, `spec.namespace == "rheo"` → `self.rheo.obtain`, else `self.universe.obtain`. Do not change `obtain` itself.

2. In `crates/core/src/packages/manifest.rs`, `fn resolve_package(` (~line 143), replace the condition `if !resolver.is_configured(namespace, name) {` with `if !resolver.serves(namespace, name) {`. Locate with `rg -nF 'return find_package_in_dirs(spec, search_dirs);' crates` — one hit, at line ~150, the line directly under that condition. Leave the rest of the function unchanged (the `Err` arm's warning text says "configured namespace"; change it to `"could not resolve a package"` so it reads correctly for `@rheo` too).

3. Add a unit test in the `mod tests` of `crates/core/src/packages/manifest.rs`, next to `fn a_configured_rheo_namespace_overrides_the_built_in` (`rg -nF 'fn a_configured_rheo_namespace_overrides_the_built_in' crates`). Use the existing `unconfigured_resolver()` helper in that module (`rg -nF 'fn unconfigured_resolver' crates`). Assert:
   - `resolver.serves("rheo", "sidebar")` is true;
   - `resolver.serves("preview", "cetz")` is false;
   - `resolver.is_configured("rheo", "sidebar")` is still false (the new method must not change `is_configured`'s meaning — `is_source_backed`/prewarm/clean rely on it).

   Do **not** write a test that calls `resolve_package` for `@rheo` against a tempdir: it would hit the network or the real user cache.

## Non-goals

- Do not change `typst_package_search_dirs`, `find_package_in_dirs`, or the order of search dirs.
- Do not change `is_configured`'s semantics or any of its other callers.
- Do not touch `PackageIndex::new` (a separate constructor that bypasses the resolver); mention in the landing message whether it is still called anywhere outside tests, but do not change it.
- Do not add the missing-asset warning — that is another bird.
- No docs changes.

## Verify

- `cargo test -p rheo-core serves` passes (adjust `-p` to the core crate's package name from `crates/core/Cargo.toml` if it differs) and the new test runs.
- `cargo test` passes.
- `cargo fmt && cargo clippy -- -D warnings` clean.
- Manual (optional, needs network or a warm cache): in a scratch project whose only file is `content/index.typ` containing `#import "@rheo/sidebar:0.1.0": sidebar`, `cargo run -- compile <dir> --html` writes `build/html/sidebar.css` (or the package's CSS under its own name) next to `index.html`.

Touches: crates/core/src/packages/mod.rs, crates/core/src/packages/manifest.rs