---
id: rh-flat-dirs-in-the-package-path-view-8ecd36a5
short-id: 8e
title: Flat dirs in the package-path view
created-at: 2026-12-27T10:47:48+01:00
priority: 3
labels:
- feat-flat-package-dirs
deps:
- blocked-by:rh-resolve-flat-package-dirs-05e43a95
closed: true
closed-at: 2026-12-27T10:59:50+01:00
---
Makes the language server's package-path view resolve flat package directories. `link_package_path` in `crates/core/src/packages/mod.rs` builds a Typst-shaped `--package-path` for the tinymist child: for a configured namespace it symlinks `<dir>/<ns>` straight at the source's package root, which is only correct when that root uses Typst's `<name>/<version>/` layout. Bird `rh-resolve-flat-package-dirs-05e43a95` teaches `path` and git-ref sources to also resolve `<root>/<subdir>/<name>/typst.toml` when its `[package] version` matches. Tinymist knows only Typst's layout, so for such a package the view must provide a `<ns>/<name>/<version>` symlink pointing at the flat `<name>/` directory.

All paths are relative to the rheo repo root.

## Steps

1. Find `pub fn link_package_path` with `rg -n 'fn link_package_path' crates/core/src` (one hit, mod.rs ~line 250). Today the `None` arm of `match &source.only` does `symlink_dir(&root, &link)` (one link for the whole namespace) and the `Some(names)` arm symlinks `root.join(name)` per name.
2. Change both arms so that, instead of linking a name's directory wholesale, the view gets a real directory `<dir>/<ns>/<name>/` holding: a symlink per versioned subdirectory found in `root/<name>/` (any child dir that parses as a `PackageVersion`), plus, if `root/<name>/typst.toml` exists, a symlink `<version>` (read from that manifest's `[package] version`) pointing at `root/<name>`. Where a versioned subdir and the flat manifest name the same version, the versioned subdir wins, matching `package_dir`'s order. For the `None` arm, iterate every child directory of `root`. Read the manifest with the same helper that bird `rh-resolve-flat-package-dirs-05e43a95` added for `package_dir`. If that helper is private to `package_dir`, factor it into a function both use.
3. Update the doc comment above `link_package_path` (its bullet "a configured namespace is a symlink to its source's `<name>/<version>` tree") to describe the new shape.
4. Add a unit test in mod.rs's `mod tests`: a temp root with one flat package (`core/typst.toml` declaring 0.2.2) and one versioned package (`search/0.2.3/typst.toml`). Calling `link_package_path` yields `<dir>/<ns>/core/0.2.2/typst.toml` and `<dir>/<ns>/search/0.2.3/typst.toml`, both readable through the links. Follow how the existing tests construct a resolver with a configured `path` namespace. If no existing test does, construct the backend the way `PathPackages` is built in `path.rs`. If that turns out impractical, say so in the report rather than skipping the test silently.

## Non-goals

- Do not change `package_dir`, `obtain`, releases or cache layouts.
- Do not change the handling of the unconfigured namespaces copied from `local`.

## VERIFY

1. `just test` passes, including the new test.
2. `just lint` passes.

Touches: crates/core/src/packages/mod.rs