---
id: rh-resolve-flat-package-dirs-05e43a95
short-id: 05e
title: Resolve flat package dirs
created-at: 2026-12-27T10:47:48+01:00
priority: 3
labels:
- feat-flat-package-dirs
deps: []
closed: true
closed-at: 2026-12-27T10:54:42+01:00
---
Lets a `[packages.<ns>]` namespace backed by a directory on disk (`path = "..."`) or a git ref (`git = ...`, optional `subdir`) hold a package in a **flat** directory, `<root>/<subdir>/<name>/typst.toml`, as well as in Typst's usual `<root>/<subdir>/<name>/<version>/` layout. The `@rookery` package repo (a sibling checkout, `fcl.ohrg.org/rookery`) is moving to one directory per package holding only its current source, with older versions served from releases.ohrg.org. rheo must keep supporting the normal Typst structure: the versioned directory is checked first and wins whenever it exists.

All paths are relative to the rheo repo root.

## Decisions already made

- **Lookup order** for `@ns/<name>:<version>` under `<root>[/<subdir>]`: (1) `<name>/<version>/` if that directory exists (Typst's structure, unchanged behaviour); otherwise (2) `<name>/` if it contains a `typst.toml` whose `[package] version` equals the requested version exactly, compared as `PackageVersion` (parse the manifest string; do not compare raw strings).
- **Version mismatch is an error that says so.** If `<name>/typst.toml` exists but declares a different version, the error names both versions, e.g. `@rookery/core:0.2.1 not found at <dir>: <dir>/core/typst.toml declares 0.2.2`. Keep each backend's existing error wording (`not found at {dir}` for path, `not found in {url} at {git_ref} ({sha})` for git) and append that clause.
- A flat directory's manifest `name` is not checked against the spec name (the directory name already matched).
- `releases = "..."` sources and `find_package_in_dirs` (the probe of Typst's own local/cache dirs for unconfigured namespaces, `crates/core/src/packages/manifest.rs`) are NOT changed: those are Typst-structured by construction.

## Steps

1. In `crates/core/src/packages/mod.rs`, find `fn package_dir` with `rg -n 'fn package_dir' crates/core/src` (one hit, ~line 83). Today it pushes `spec.name` then `spec.version` and returns `Ok(dir)` if it exists, else `Err(dir)`. Change it to implement the lookup order above. Its `Err` currently carries the versioned path for the caller's message; change the error type so it can also carry the mismatch clause (for example `Err(NotFound { dir: PathBuf, declared: Option<PackageVersion> })`, or a pre-worded suffix string). Read the manifest with the `toml` crate already used in `manifest.rs` (`rg -n 'toml::' crates/core/src/packages/manifest.rs`), reading only `package.version`.
2. Update the two callers, `PathPackages::obtain` in `crates/core/src/packages/path.rs` (`rg -n 'package_dir\(' crates/core/src/packages`) and `GitPackages::obtain` in `crates/core/src/packages/git.rs`, to the new error type, appending the mismatch clause when present. When neither directory exists, report the versioned path as today.
3. Add unit tests in the existing `mod tests` of `crates/core/src/packages/mod.rs` (`rg -n '^mod tests' crates/core/src/packages/mod.rs`), using a temp dir as the other tests there do: (a) versioned dir resolves as before; (b) flat dir with matching manifest version resolves to `<name>/`; (c) both present → versioned wins; (d) flat dir with a different version → error carrying the declared version; (e) subdir respected for the flat case.
4. Update the docs that state the layout. Find them with `rg -n '<name>/<version>' --glob '!target' CLAUDE.md crates/core/src/config/packages.rs site/pages/package-namespaces.typ skills/rheo-author/SKILL.md`. In each, say that a package lives at `<name>/<version>/` (Typst's layout) or at `<name>/` holding the version its `typst.toml` declares. Add a `changelog.md` entry under the unreleased section, in the file's existing style.

## Non-goals

- Do not change `link_package_path` (the tinymist `--package-path` view); a separate bird does that.
- Do not change `find_package_in_dirs`, releases sources, cache layouts, or the `packages/` tree in this repo.
- Do not bump rheo's version or cut a release.

## VERIFY

1. `just test` passes, including the five new tests.
2. `just lint` passes.
3. `rg -n '<name>/<version>' crates/core/src/config/packages.rs CLAUDE.md` shows each remaining mention alongside the flat `<name>/` alternative.

Touches: crates/core/src/packages/mod.rs, crates/core/src/packages/path.rs, crates/core/src/packages/git.rs, crates/core/src/config/packages.rs, CLAUDE.md, site/pages/package-namespaces.typ, skills/rheo-author/SKILL.md, changelog.md