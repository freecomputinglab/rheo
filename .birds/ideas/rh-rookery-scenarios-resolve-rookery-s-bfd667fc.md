---
id: rh-rookery-scenarios-resolve-rookery-s-bfd667fc
short-id: bf
title: Rookery scenarios resolve rookery's packages/ layout
created-at: 2026-12-26T15:36:20+01:00
priority: 2
labels:
- fix-rookery-scenarios
deps: []
closed: true
closed-at: 2026-12-26T16:10:31+01:00
---
## Problem

The rookery scenario tests (`tests/tests/watch_narrow_rookery_{smoke,notes,structure,soak}.rs`, all `#[ignore = "needs ../rookery checkout"]`) can no longer find rookery, so `cargo test -- --ignored` panics in `rookery_setup` even with rookery checked out. Two causes:

1. `rookery_dir()` in `tests/src/helpers/scenario.rs` (`rg -n 'pub fn rookery_dir' tests/src`) accepts a directory only if `core/0.1.1/typst.toml` exists under it. Rookery has since moved every package under `packages/` (`packages/<name>/<version>/`), and 0.1.1 is gone: `ls /home/lox/code/_tangled/fcl.ohrg.org/rookery/packages/core` shows `0.1.0 0.2.0 0.2.1`. Its default, `<CARGO_MANIFEST_DIR>/../rookery`, is `rheo/rookery`, which does not exist; the checkout is a sibling of `rheo`, `/home/lox/code/_tangled/fcl.ohrg.org/rookery`.
2. The fixture imports versions that no longer exist: `@rookery/core:0.1.1` in `tests/cases/watch_narrow_rookery/content/**` (lib.typ, everything.typ, outline-alpha.typ, notes/n01–n12.typ) and in inline sources in `tests/tests/watch_narrow_rookery_structure.rs` and `watch_narrow_rookery_soak.rs`; `@rookery/search:0.1.1` in `content/search.typ`. `rg -n '@rookery/' tests --glob '!target'` lists them all.

## Steps

1. In `rookery_dir()`, default to `<CARGO_MANIFEST_DIR>/../../rookery`, keep the `ROOKERY_DIR` override, and return the checkout's `packages/` directory: accept it when `packages/core/<some version>/typst.toml` exists (check for any version, not a hard-coded one, so the next core bump does not break it again). Update its doc comment and the panic text in `rookery_setup`. `rookery_setup` writes the returned path into `[packages.rookery] path`, which must point at the namespace root, i.e. `packages/`.
2. Repin the fixture to the newest released rookery: `@rookery/core:0.2.1` and `@rookery/search:0.2.2` (check `ls` of `packages/core` and `packages/search`; use the newest directory present). The symbols the fixture imports (`rookery`, `idea`, `hyperlink`, `window`, `ideas-outline`, `search-bar`, `search-index`) all still exist in core 0.2.1 / search 0.2.2, but their signatures may have changed since 0.1.1: read each one's `#let` in the rookery source and port the call sites. Update the stale path in the comment at the top of `content/lib.typ`.
3. Run the ignored tests and fix what the port breaks. If a test's expectation depends on rookery behaviour that changed on purpose between 0.1.1 and 0.2.x (for example which pages a narrowed rebuild touches), update the expectation and say why in the commit message; do not weaken an assertion just to pass.

## Non-goals

- Do not un-ignore the tests; they still need a checkout outside this repo.
- Do not edit rookery.

## Verify

1. `(cd tests && cargo test --test watch_narrow_rookery_smoke --test watch_narrow_rookery_notes --test watch_narrow_rookery_structure -- --ignored)` passes with rookery at `/home/lox/code/_tangled/fcl.ohrg.org/rookery`.
2. `rg -n '@rookery/[a-z]+:0\.1' tests --glob '!target'` prints nothing.
3. `cargo fmt && cargo clippy -- -D warnings` clean in `tests/`.

Touches: tests/src/helpers/scenario.rs, tests/cases/watch_narrow_rookery/**, tests/tests/watch_narrow_rookery_*.rs