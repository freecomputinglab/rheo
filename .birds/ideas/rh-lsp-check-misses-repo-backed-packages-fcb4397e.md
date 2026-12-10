---
id: rh-lsp-check-misses-repo-backed-packages-fcb4397e
short-id: fc
title: lsp check misses repo-backed packages
created-at: 2026-12-10T12:55:36+01:00
priority: 5
labels:
- fix-lsp-repo-packages
deps: []
closed: true
closed-at: 2026-12-10T13:19:01+01:00
---
## Problem

`rheo lsp`'s own project check cannot resolve repo-backed packages that `rheo compile` resolves fine, in the same project with the same binary. The check then finds no labels, so cross-page go-to-definition, references and label completion are empty for the whole project.

Concrete case (reproduced 2026-12-10 on main at "Points the built-in @rheo registry at fcl.ohrg.org"):

- Project `~/code/waterline/rookery`. Its `rheo.toml` has
  ```toml
  [packages.rookery]
  repo = "/home/lox/code/_fcl/rookery"
  ```
  (the repo's `dev` branch, commit `961b130e`, contains `timeline/0.1.1/typst.toml`, `core/0.1.1/…`, etc.). `_lib/rookery.typ` imports `@rookery/core:0.1.1`, `@rookery/search:0.1.1`, `@rookery/timeline:0.1.1`, `@rookery/todos:0.1.1`, `@rookery/bibtex:0.1.1`, …
- `rheo compile <project> --html --input today=2026-12-10` succeeds (47 s, no errors).
- `rheo lsp` (with `RHEO_LSP_CHILD=1`, i.e. the single-project server, no router) logs `@rookery resolves from /home/lox/code/_fcl/rookery at branch dev (961b130e…)`, then `checked the project, finding 1 problems` after ~1.6 s, and publishes on `_lib/rookery.typ`: `package not found (searched for @rookery/timeline:0.1.1)`. Definition on `@idea:whye-teh-yee` in `nest/meetings.typ` (line 2) returns null forever.
- Hint, unverified: `~/.cache/typst/packages/rookery/timeline/` holds only a symlink `0.1.0 -> /home/lox/code/_fcl/rookery/timeline/0.1.0`, no `0.1.1`; `~/.cache/typst/packages/rookery/core/` has both `0.1.0` and `0.1.1` symlinks. So something in some code path resolves `@rookery/*` through per-version symlinks in the typst package cache, and `0.1.1` for timeline was never linked. The LSP's check may take that path while `compile` obtains the package through `PackageResolver::obtain` (a git checkout under `~/.cache/rheo/git/<hash>/`). Also seen in the same LSP log, possibly related: `WARN package pre-warm failed; auto-detect may miss assets spec=@rheo/contents-panel:0.2.1 error=… failed to move downloaded package directory: Not a directory (os error 20)` (same for `@rheo/sitemap:0.1.0`).

This was previously hidden in practice because a running `rheo watch` writes `build/.rheo-check/labels.json`, which the language server loaded instead of checking. A commit today changed the label cache key, so that cache no longer masks it.

## Task: find the root cause, fix it, test it

This is a debugging bird; the steps are a method, not a recipe.

1. **Reproduce with a test, not by hand, as early as possible.** Build a fixture in a `tempfile::tempdir()`: a local git repo holding a package namespace with two versions of a package (e.g. `pkg/0.1.0/typst.toml` + `lib.typ`, `pkg/0.1.1/…`), committed on a branch; a rheo project whose `rheo.toml` has `[packages.<ns>] repo = "<that repo path>"` (check the exact config shape and whether `branch`/`rev` keys exist: `rg -n 'repo' crates/core/src/project*.rs crates/core/src/packages/*.rs | head`), and a page importing `@<ns>/pkg:0.1.1`. Assert that the language server's check path (`Build::check_in` via whatever the LSP's `ProjectChecker` calls; `rg -n 'fn check_in' crates/core/src`) finds the package and reports no "package not found". Isolate the typst package cache dir in the test (find how rheo picks it: `rg -n 'cache_dir|typst/packages|package_path|PackageStorage' crates/core/src | head -30`) so the user's `~/.cache` is neither read nor written. If existing tests already build such repo-package fixtures, reuse their helpers (`rg -ln 'repo =' crates/core/src crates/core/tests crates/cli/tests`).
2. Manual reproduction for confirmation: from the flight, `direnv exec /home/lox/code/_fcl/rheo cargo build -p rheo`, then run `RHEO_LSP_CHILD=1 RUST_LOG=rheo=debug,info ~/.cargo-target/debug/rheo lsp` from a copy of the project. A ready-made LSP probe script exists: `python3 /tmp/claude-1000/-etc-nixos/8a0309d3-d390-4386-9235-05ba9d552c5e/scratchpad/rk_e2e2.py <rheo binary>` (with env `RHEO_LSP_CHILD=1`) opens `nest/meetings.typ` in a scratch copy of rookery at `/tmp/claude-1000/-etc-nixos/8a0309d3-d390-4386-9235-05ba9d552c5e/scratchpad/rk`, prints rheo/typst error diagnostics as `DIAG …`, and the definition result. **Do not run it against `~/code/waterline` itself, and do not modify `~/.cache/typst` or `~/.cache/rheo`** (the user's running watch uses them); point any cache override at a tempdir.
3. Find where the compile path and the LSP check path build their typst `World` / package resolver differently (anchors to start from: `rg -n 'fn package_resolver|fn resolve_packages|fn obtain' crates/core/src`; `crates/core/src/world.rs` field `packages: Option<Arc<PackageResolver>>` with a fallback `PackageResolver::new(&HashMap::new())` — an empty resolver, a prime suspect if the check path's world ends up with it; and `crates/cli/src/lsp/synth.rs` `RheoProject::open`). Also check whether the tinymist child (which compiles synthesized pages and gets `--input`/`typstExtraArgs` from `ChildInput::rewrite_initialize` in `crates/cli/src/lsp/proxy.rs`) is the one reporting the error rather than rheo's own check — the published diagnostic's `source` was `typst`, which may be tinymist. If it is tinymist, the fix is to make repo-backed packages visible to tinymist (e.g. the package path / cache dir tinymist is told about), not rheo's check.
4. Fix at the root. State the root cause in one paragraph in your report and in the landing commit body.
5. Keep the pre-warm `Not a directory` warning in view: if it is the same root cause, fix it too; if not, note it in your report and leave it.

## Non-goals

- No workaround in the LSP that reads `labels.json` regardless of key, and no change to the label-cache key logic.
- Do not touch the router (`crates/cli/src/lsp/router.rs`) or the unknown-page reload.
- Do not write into the user's real caches or `~/code/waterline`.

## VERIFY

From the flight directory with `direnv exec /home/lox/code/_fcl/rheo <cmd>`:

1. The new regression test fails without the fix (say so in the report, with the failure message) and passes with it.
2. The probe script above against the scratch rookery copy prints a definition target for `whye-teh-yee` (expected `nest/people.typ:52` or nearby) and no `package not found` DIAG line.
3. `just lint` clean; `just test` passes.

Touches: crates/core/src/packages/, crates/core/src/world.rs, crates/core/src/build.rs, crates/cli/src/lsp/synth.rs, crates/cli/src/lsp/proxy.rs (expected subset; root cause decides)