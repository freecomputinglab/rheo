---
id: rh-one-version-per-package-in-the-import-d7cccbb4
short-id: d7c
title: One version per package in the import scan
created-at: 2026-12-18T11:08:41+01:00
priority: 3
labels:
- fix-package-version-collision
- austringer
deps:
- blocked-by:rh-detect-rheo-package-assets-from-the-b7b49611
closed: true
closed-at: 2026-12-26T16:00:00+01:00
---
## Problem

A project can fail to build with `asset path collision: output 'rookery/todos/todos.css' would be written by both '…' and '…'` even though its own `.typ` files import only ONE version of each package. This was seen in the rookery repo. A rheo project there imported `@rookery/todos:0.2.1` and `@rookery/slipshow:0.2.1`. Inside the resolved package directory `slipshow/0.2.1/`, two EXAMPLE projects (`examples/dag/content/lib.typ`, `examples/search-order/content/lib.typ`) still contained `#import "@rookery/todos:0.2.0"` and `#import "@rookery/search:0.2.0"`. Rheo registered the assets of both `todos:0.2.0` and `todos:0.2.1`. Both write to `rookery/todos/todos.css`, so the copy step rejected them.

The two causes, both in `crates/core/src/`:

1. **The transitive import scan walks every `.typ` file in every resolved package directory, examples and tests included, and keeps every version it finds.**
   - `scan_transitive_in` in `packages/manifest.rs` (`rg -n -F 'fn scan_transitive_in(' crates`, one hit, ~line 77) runs a breadth-first scan. `specs` is both the result and the queue, and `seen` is keyed on the full spec string `@ns/name:version`.
   - For each resolved package it calls `SpineScan::typ_files(&pkg.source_root)`, which is deliberately unfiltered (`reticulate/spine/scan.rs`, doc comment `Deliberately unfiltered`). It then queues every import found with `scan_project_package_imports(&package_files)`.
   - So `@ns/a:2.0.0` from the project and `@ns/a:1.0.0` from a package's example file are BOTH returned.
2. **A package's asset output path has no version in it.** In `packages/manifest.rs`, `let dest = if namespace.is_empty()` (~line 318) sets the destination to `{namespace}/{name}`. Two versions of one package therefore always collide in `AssetResolver::copy_group` (`assets/mod.rs`, the string `asset path collision: output`, ~line 310).

Import detection itself is correct. It parses the syntax tree (`parser/imports.rs`, `pub fn package_paths`), so a pin in a comment or a `.md` file never counts.

## Decision (already made — do not revisit)

Dedupe in the scan, by namespace and name. The first version reached wins:

- The project's own imports are queued first, so a version the project imports directly always beats one found inside a package.
- Among transitive imports, breadth-first order decides, which is deterministic.

Do NOT change `dest` to include the version. The output URL scheme stays `{namespace}/{name}/…`, and putting two versions' CSS and JS on one page would be wrong anyway. Do NOT add an `examples/`/`tests/` skip list. The dedupe already covers that case, and a path filter would be a second rule to keep in sync.

## Steps

1. In `scan_transitive_in`, keep a second set of `(namespace, name)` pairs alongside `seen`. Seed it from the project's initial `specs` using `parse_package_spec` (already in this file: `parse_package_spec("@rheo/slides:0.1.0") == Some(("rheo", "slides", "0.1.0"))`). Insert a spec's pair whenever the spec is queued.
2. In the loop over `scan_project_package_imports(&package_files)`, queue a transitive `path` only if it is new in `seen` AND its `(namespace, name)` pair is not already present. If the pair IS present with a different version, emit a `debug!` naming the dropped spec and the package it came from (`spec`), and skip it. A spec that `parse_package_spec` cannot parse keeps today's behaviour: queue it if it is new in `seen`.
3. Leave the project's own initial `specs` alone. If the project itself imports two versions of one package, both are still returned, and the existing collision error still reports it. That is a real conflict in the project.
4. Update the doc comment above `scan_transitive_in` (or the comment inside it about `specs` doubling as the queue) to say in one or two present-tense sentences that one version per package is kept, and that the first reached wins with the project's own imports first. Follow the crate's existing comment style.
5. Add a unit test next to `fn import_cycle_terminates` in the `#[cfg(test)]` module of `packages/manifest.rs` (`rg -n -F 'fn import_cycle_terminates' crates`, one hit). Model it on that test's use of `tempfile::tempdir`, `make_pkg_source` and `unconfigured_resolver()`:
   - the project imports `@ns/a:2.0.0` and `@ns/b:1.0.0`;
   - package `b` 1.0.0's source is `#import "@ns/a:1.0.0": *`;
   - packages `a` 1.0.0 and `a` 2.0.0 both exist (`#let x = 1`);
   - assert the result is exactly `vec!["@ns/a:2.0.0", "@ns/b:1.0.0"]`.

   Name it `one_version_per_package_project_first`.
6. Run the existing tests in this module unchanged. `project_specs_precede_transitive_ones`, `import_cycle_terminates` and `unresolvable_spec_skipped_without_error` must still pass, since none of them imports two versions.

## Non-goals

- Do not touch `assets/mod.rs`, the `dest` computation, `resolve_package`, or `SpineScan`.
- Do not change `docs/contract.md`'s ordering rule ("project-first, then transitive"). This change preserves it.

## VERIFY

From the repo root (`/home/lox/code/_tangled/fcl.ohrg.org/rheo`), in its devShell:

```bash
cargo test -p rheo-core packages::manifest 2>&1 | grep -E '^test result|FAILED|panicked'   # adjust -p to the crate name in crates/core/Cargo.toml
cargo test 2>&1 | grep -E '^test result|FAILED|panicked'
cargo clippy --all-targets -- -D warnings 2>&1 | tail -3
```

`one_version_per_package_project_first` must be listed as passing (`cargo test one_version_per_package -- --nocapture`).

Touches: crates/core/src/packages/manifest.rs