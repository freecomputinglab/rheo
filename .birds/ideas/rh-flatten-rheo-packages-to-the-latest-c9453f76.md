---
id: rh-flatten-rheo-packages-to-the-latest-c9453f76
short-id: c94
title: Flatten @rheo packages to the latest version
created-at: 2026-12-31T17:03:15+01:00
priority: 3
labels:
- chore-flatten-packages
deps: []
closed: true
closed-at: 2026-12-31T17:06:55+01:00
---
## Why

rheo's `packages/` keeps every published version of every `@rheo` Typst package as its own directory (`packages/<name>/<version>/`). The sibling rookery repo keeps only the latest version, flat at `packages/<name>/`, and rheo should match it. Older versions don't need to be in the tree: every published version stays downloadable from releases.ohrg.org, and **nothing in this bird deletes, changes or republishes anything there**. The publish workflow only uploads a `<name>-<version>` that isn't already in the bucket.

## The target layout

`packages/<name>/` holds what is now the newest version directory of that package, with its `typst.toml` declaring that version. Older version directories are deleted. The newest versions are: blogfeed 0.1.1, contents-panel 0.2.4, feeds 0.1.3, justify 0.1.3, rehydrate 0.1.1, sidebar 0.1.1, sitemap 0.1.0, slides 0.1.2, tooltip 0.1.0. Confirm each by listing `packages/<name>/` before moving. `packages/tooltip/readme.md` already sits at package level (its `0.1.0/` has no readme), so it simply stays as `packages/tooltip/readme.md`.

Typst resolves `@rheo/<name>:<version>` at `<namespace>/<name>/<version>/`. Anything that points Typst's package cache at the checkout therefore needs a generated `<name>/<version>` view over the flat tree. rookery already solves this with `scripts/namespace-view.sh` (at `/home/lox/code/_tangled/fcl.ohrg.org/rookery/scripts/namespace-view.sh`, read-only). It builds a symlink farm from each `typst.toml` and prints its path. rheo's own resolver needs no view: with `[packages.rheo] path = …`, rheo reads a flat `<name>/` directory whose `typst.toml` declares the version (documented in rheo's root `CLAUDE.md` under `[packages.<namespace>]`, "flat `<name>/` directories whose `typst.toml` declares the version").

## Steps

All paths are relative to the rheo repository root.

1. **Clear build artefacts first.** `dist/`, `node_modules/`, `build/` and `.direnv/` exist on disk inside some version directories (for example `packages/contents-panel/0.2.4/`, `packages/justify/0.1.3/`, `packages/slides/0.1.2/`). They are gitignored by the root `.gitignore` (`**/node_modules/` and so on). The root `.gitignore`'s comment explains that deleting a package directory exposes them otherwise. Before moving anything, confirm that those root patterns are present (`rg -n 'node_modules|dist/' .gitignore`), and delete those artefact directories from every version directory you're about to remove.
2. **Flatten each package.** For each package: move the contents of the newest version directory up into `packages/<name>/`, dotfiles included (`.gitignore`, `.envrc`), then delete every version directory of that package. Do it with plain `mv`/`rm`. Don't touch any `typst.toml` version.
3. **Fix depth-relative paths** that the move breaks:
   - `packages/contents-panel/demo/rheo/rheo.toml`: `[packages.rheo] path = "../../../.."` becomes `"../../.."`.
   - `packages/feeds/demo/rheo.toml`: `path = "../../.."` becomes `"../.."`.
   - `packages/feeds/verify/{ics,ics-fail,no-title,no-configure,override}/rheo.toml`: `path = "../../../.."` becomes `"../../.."`.
   - Then search for any you missed: `rg -n '\.\./\.\./' packages --glob '*.toml' --glob 'Justfile' --glob '*.sh' --glob '*.js'`.
4. **Fix path-form self-references** that name a version directory:
   - `packages/contents-panel/readme.md`: `cd contents-panel/0.2.4` becomes `cd contents-panel`.
   - `packages/sidebar/readme.md`: `cd sidebar/0.1.1` becomes `cd sidebar`.
   - `packages/feeds/test/units.typ`: "from `feeds/0.1.3`" becomes "from `feeds`".
   - `packages/feeds/readme.md`: the prose around the namespace symlink (search `ln -sfn "$PWD" ~/.cache/typst/packages/rheo`) must describe the view script (step 6) instead.
   - Leave `core/0.1.0/…` and `rookery/0.x.0/…` mentions alone: those name rookery's packages, not rheo's.
   - Also update `docs/contract.md` (`packages/feeds/0.1.3/typst.toml` becomes `packages/feeds/typst.toml`) and the path mentions in `packages/CLAUDE.md` (`feeds/0.1.3/readme.md`, `blogfeed/0.1.1/src/lib.typ:32`, `sitemap/0.1.0/…`, `feeds/0.1.3/src/lib.typ`), dropping the version segment.
5. **`packages/Justfile`.** Mirror rookery's root `Justfile` recipes `check-versions` and `bump` (read-only reference at `/home/lox/code/_tangled/fcl.ohrg.org/rookery/Justfile`).
   - **The build/check runner recipe** (anchor `find . -mindepth 2 -name Justfile`): visit each package directory, `packages/*/Justfile`, and not nested demo Justfiles. Use `-mindepth 2 -maxdepth 2`, or a `*/Justfile` glob.
   - **`check-versions`:**
     - Iterate over `*/typst.toml`.
     - Assert the directory equals the manifest's `name`.
     - A self spec `@rheo/<own>:<v>` must equal the manifest version.
     - A spec naming another package must equal *that package's* `typst.toml` version. Replace the old "a version directory exists" rule (anchor `! -d "$pkg/$ver"`).
     - The manifest count uses `*/typst.toml`.
     - Rewrite the comments above it that describe the versioned layout.
   - **`bump PKG OLD NEW`:** make it edit in place instead of copying a directory.
     - Set `version =` in `<pkg>/typst.toml` and the top-level `"version"` in `<pkg>/package.json` if present.
     - Rewrite `@rheo/<pkg>:<OLD>` to `<NEW>` inside `<pkg>/` (excluding `dist`, `node_modules`, `.direnv`, `build`).
     - Run `just check-versions`, then print sibling packages that still pin `@rheo/<pkg>:<OLD>`, as today.
     - Remove the directory copy, the artefact pruning and the path-form rewrite.
     - Rewrite its comment.
   - Don't add rookery's `check-unreleased`. In rheo's publish model the in-tree version is normally the already-published one.
6. **Namespace view.** Copy rookery's `scripts/namespace-view.sh` to `packages/scripts/namespace-view.sh`. Adapt it so it scans `packages/*/typst.toml`, builds `packages/.namespace/rheo`, and refers to `@rheo` in its comments and messages. Add `packages/.namespace/` to the root `.gitignore`. Add a `packages/Justfile` recipe `namespace-view` that runs it.
7. **`.tangled/workflows/packages-check.yml`:**
   - Delete the four `latest() { ls -d "$1"/*/ … }` helpers and use the flat directories: `cd feeds`, `cd sidebar`, `cd contents-panel`.
   - In the step that resolves the `@rheo` namespace (anchor `ln -s "$PWD" "$cache/rheo"`), symlink the namespace view instead: run `scripts/namespace-view.sh` from `packages/` and link its printed path as `$cache/rheo`. Rookery's `.tangled/workflows/check.yml` step "Resolve the @rookery namespace from this checkout" shows the pattern, including the warning not to link a single package.
   - Change `test -f "$cache/rheo/$(latest feeds)/typst.toml"` to check `$cache/rheo/feeds/<version from feeds/typst.toml>/typst.toml`.
   - Rewrite the comments that say "NEWEST version directory" and "older ones are released and frozen".
8. **`.tangled/workflows/packages-publish.yml`:** narrow `find . -name typst.toml -not -path "./.git/*"` to `find . -mindepth 2 -maxdepth 2 -name typst.toml`, so a stray nested manifest is never published. Change nothing else in it, and above all nothing about the bucket or the skip-if-released check.
9. **`packages/CLAUDE.md`:** rewrite the layout text to the flat model:
   - "Each package lives in `<name>/<version>/`" becomes `<name>/`.
   - The build line `cd <name>/<version> && just build` becomes `cd <name> && just build`.
   - The "Local development" passage about per-version cache symlinks should now describe linking the namespace view (`just namespace-view`, then link `packages/.namespace/rheo` as `~/.cache/typst/packages/rheo`).
   - A release is a version bump with `just bump` pushed to `main`, and every published version stays on releases.ohrg.org.
   - Also fix the stale `@rheo/slides:0.1.1` example in `packages/readme.md` to `0.1.2`.

## Non-goals

- Never delete, overwrite or republish anything on releases.ohrg.org. Don't run the publish workflow's commands.
- Don't change any package's version or code. This bird moves files and rewrites tooling.
- Don't touch the Rust test fixtures in `crates/core/src/packages/git.rs` and `path.rs`. They build versioned directories in temp dirs to test the resolver.
- Don't touch the rookery repository. Copy from it read-only.
- Don't adopt rookery's tag-driven publishing. rheo keeps publishing on push to `main`.

## VERIFY

1. `ls packages/*/typst.toml` lists exactly the nine packages, and `ls -d packages/*/[0-9]*` lists nothing.
2. From `packages/`: `just check-versions` passes, and `scripts/namespace-view.sh` prints a path under which `rheo/contents-panel/0.2.4/typst.toml` exists.
3. From `packages/contents-panel/`: `nix develop "$PWD" -c just check` passes. (A bare `just check` can't run pnpm on this NixOS machine, so use the `nix develop` form for every package check.) Run feeds' own check the same way from `packages/feeds/`.
4. `curl -sI -o /dev/null -w '%{http_code}\n' https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo-packages/contents-panel-0.2.2/contents-panel-0.2.2.tar.gz` prints `200`, as does the same URL for `feeds-0.1.0`. This shows that old releases are still published; nothing here should affect them.

Touches: packages/**, .tangled/workflows/packages-check.yml, .tangled/workflows/packages-publish.yml, .gitignore, docs/contract.md