---
id: rh-end-to-end-test-for-js-first-script-46cfba0f
short-id: '46'
title: End-to-end test for js_first script order
created-at: 2026-12-26T16:06:13+01:00
priority: 2
labels:
- austringer
- rehydrate-load-order
deps:
- blocked-by:rh-package-index-constructor-is-test-only-25239579
closed: true
closed-at: 2026-12-26T16:18:57+01:00
---
## Problem

`js_first = true` in a package's `typst.toml` makes rheo emit that package's scripts first in `<head>`, without `defer` for a classic script. Unit tests cover the manifest read (`crates/core/src/packages/manifest.rs`) and the head injection (`crates/core/src/html_dom.rs`), but no end-to-end test compiles a project and checks the order on a real page. The neighbouring e2e ordering check is the assertion `root package's <script> should appear before leaf's` in `tests/tests/manifest_packages.rs` (`rg -n "root package's <script> should appear before leaf's" tests/tests`).

## Steps

1. Add a package fixture beside the ones `manifest_packages.rs` already uses (find how that file builds its fixtures, e.g. a `path`-sourced namespace in a temp dir) with `[tool.rheo.html] js_scripts = "first.js"` and `js_first = true`, and a second ordinary package with a script.
2. A project imports the ordinary package first and the `js_first` package second. Compile with `--html` and assert, on the built page: the `js_first` script's `<script>` comes before the ordinary package's, and has no `defer` attribute.
3. Keep the existing ordering assertion as it is.

## Verify

`(cd tests && cargo test --test manifest_packages)` passes, including the new test.

Touches: tests/tests/manifest_packages.rs, tests/cases/** (only if fixtures live there)