---
id: rh-guarantee-rehydrate-loads-first-84ed585d
short-id: 84e
title: Guarantee rehydrate loads first
created-at: 2026-12-18T11:08:41+01:00
priority: 3
labels:
- rehydrate-load-order
- austringer
deps:
- blocked-by:rh-link-project-css-after-package-css-ec014c2f
closed: true
closed-at: 2026-12-26T16:05:16+01:00
---
## Problem

`@rheo/rehydrate` publishes `globalThis.RheoRehydrate = { wiring, only, rehydrate }`. `wiring(key)` aborts the AbortController it last issued for `key`, so a package's dev-server re-run (after rheo's live-reload morph) drops the previous pass's listeners. But nothing guarantees that `rheo/rehydrate/lib.js` runs BEFORE the packages that use it, and on real pages it runs after them.

Observed on a bower docs page served by `rheo watch` 0.7.0: the `@rookery/search` module scripts come first, then `bower/docsite/notes.js` (defer), then `rheo/rehydrate/lib.js` (defer). Module and defer scripts run in document order after parsing. So every package that wires its FIRST pass while its own script is evaluating finds `RheoRehydrate` undefined, falls back to a plain `AbortController`, and that first pass can never be aborted. After one morph, every listener in the page runs twice. In rookery's search modal this drew the note preview into the result list too, because Idiomorph had moved the old preview node into the list's slot.

Rookery has already worked around this with a module-local registry in each package. The question here is the upstream guarantee.

**Reading the global "at call time" does not fix it.** The first boot IS a call made during module evaluation. Deferring the first boot to `DOMContentLoaded` would work in principle, since it fires after all deferred and module scripts. But every package has to get that right by itself, and the rehydrate readme's own example does the opposite. That example is `packages/rehydrate/0.1.0/readme.md`, under "Usage": `// const { rehydrate, wiring, only } = globalThis.RheoRehydrate;` destructured at module evaluation.

## What the code does today (rheo repo, checked anchors)

- Script order is import order only: the project's direct imports first, then transitive imports breadth-first. See `crates/core/src/packages/manifest.rs` (`let mut specs = scan_project_package_imports`, in `scan_transitive_in`), `crates/core/src/assets/mod.rs` (`for pkg in package_blocks`, in `gather_entries`) and `crates/core/src/html_dom.rs` (`for script in scripts`, in `inject_head_links`). `docs/contract.md` makes that order a contract ("The order is **project-first, then transitive**").
- Core does not special-case rehydrate. Its script is present only because some package imports `@rheo/rehydrate`, so it is reached transitively and lands late.
- Classic scripts get `defer` and modules get `type="module"`. There is no per-package "sync" or "first" option (`fn create_script` in `crates/core/src/html_dom.rs`).
- Hoisting is safe. `rehydrate/lib.js` is an IIFE (`vite.config.js`, `formats: ["iife"]`) that reads nothing at load. The live client's `morphable` check (`crates/html/src/live/live-reload.js`) only requires the `data-rheo-rehydrate` attribute, not any position or `defer`.
- Other in-tree packages are safe already. `contents-panel` uses only the `__rheoRehydrate ??=` registry, and `slides` reads the global lazily with a fallback.

## Decision (operator, 2026-12-26)

Fly after bird ec0 ("Link project CSS after package CSS"), which reorders asset entries in the same code path; build the hoist on top of its order.

Option (a): hoist rehydrate in core. Use a manifest key rather than hardcoding the package: `js_first = true` under `[tool.rheo.html]` in a package's `typst.toml`, repeated under `[tool.rheo.source.html]` (rheo merges the source block over the release one key by key, as rehydrate's own manifest already does for `js_rehydrate`), and document it in `docs/contract.md`'s `[tool.rheo.<format>]` key table. Set it in `@rheo/rehydrate`'s manifest. An older rheo ignores the unknown key and keeps today's order, so no `min_version` change is needed. A package with it set has its scripts emitted first in `<head>` and without `defer`. This touches `ScriptRef`, `create_script` and `inject_head_links`. Amend `docs/contract.md` to state the exception, and add tests next to `fn project_specs_precede_transitive_ones` (`manifest.rs`), `fn test_inject_head_links_with_scripts` (`html_dom.rs`) and the e2e ordering assertion `root package's <script> should appear before leaf's` (`tests/tests/manifest_packages.rs`). Setting the key in rehydrate's manifest changes a released package, so cut the next rehydrate version with `just bump` in `packages/` and put the key there.

Not chosen: (b) docs only, which leaves every package to defer its first pass; (c) dependency-first ordering, which breaks the project-first contract.

## Then

Whichever option is chosen, fix the readme's "Usage" example so it does not destructure the global at module evaluation, and say in `docs/contract.md`'s dev-server rehydrate section what is guaranteed about `RheoRehydrate`'s availability.

## Done when

A page whose package module scripts precede `@rheo/rehydrate` can still have its first pass aborted by the next pass, or the docs say plainly why it cannot and what a package must do instead.