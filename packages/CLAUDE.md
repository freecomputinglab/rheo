# CLAUDE.md — rheo-packages

These packages live in `packages/` of `https://tangled.org/fcl.ohrg.org/rheo`. Paths below are relative to `<rheo checkout>/packages`.

A collection of [Rheo](https://rheo.ohrg.org) Typst packages published under the
`@rheo` namespace. Each package lives in `<name>/<version>/` (e.g.
`blogfeed/0.1.1/`) and mirrors the same layout: `typst.toml`, `src/`, a
`Justfile` that builds `dist/` (the published entrypoint), and `flake.nix`.
Most packages also ship JS via `package.json`/vite — see "Pure-Typst
packages" below for the one that doesn't. `sitemap` is the consolidated
spine-view package — `sitemap`, `blogfeed` and `sidebar` views built on one
shared spine walk — see "Consolidation into `@rheo/sitemap`" below.

The rookery family (`core`, `search`, `timeline`, `todos` — formerly
`rookery`, `rookery-search`, `rookery-timeline`, `rookery-todos` here) moved
to its own repository, `freecomputinglab/rookery`, under the `@rookery`
namespace, once `@rookery` needed a repository URL of its own to resolve as
a git-backed namespace. See that repo's `CLAUDE.md` and this repo's
`rheo-packages-prerelease-coords` decision record (`br show
rheo-packages-prerelease-coords-c48`) for why. Nothing in this repo imports
across that boundary any more — `feeds`'s demo used to source a second feed
from `@rookery/core`'s `ideas(tagged:)`; see `feeds/0.1.3/readme.md`,
"Sourcing from another package", for where that worked example lives on.

## Build

- Per package: `cd <name>/<version> && just build` (copies/bundles `src/` into
  `dist/`). `dist/` is gitignored — it is a build artifact.
- All packages: `just build` at the repo root (walks every nested `Justfile`).
- There is no separate linter. "Lint" = the package builds and its demo/test
  project compiles with `rheo compile`.
- Every devShell sets `npm_config_manage_package_manager_versions=false`. Without it,
  pnpm reads `packageManager: pnpm@10.21.0` from `package.json`, downloads that
  generic-linux binary, and NixOS cannot run it. Outside a devShell, export the
  variable by hand before `just build`.

## Local development against a live rheo project

`@rheo/<pkg>` resolves from the Typst package cache
(`~/.cache/typst/packages/rheo/<pkg>/<version>`).

**`~/.cache/typst/packages/rheo` IS A REAL DIRECTORY ON THIS MACHINE, not a
symlink to this repo, and its contents are a MIX.** An earlier version of this
section claimed the whole namespace was symlinked at once so that every package
and every version directory resolved live out of the repo with no per-package
step. That was false, and the falsehood is what made a whole class of bug
invisible: some version directories in there are symlinks into this repo, and
others are DOWNLOADED COPIES of a published release. A downloaded copy wins
silently — you edit `src/`, nothing changes in the build, and there is no error
anywhere saying you are compiling against a tarball from three months ago.

So a package that is renumbered, newly cut, or being edited needs its own cache
entry checked BY HAND:

```sh
ls -la ~/.cache/typst/packages/rheo/<pkg>/     # symlink, or a real directory?
ln -s "<rheo checkout>/packages/<pkg>/<version>" ~/.cache/typst/packages/rheo/<pkg>/<version>
```

Note the link path ends in the VERSION and must not exist yet. `ln -sfn TARGET
DIR` where `DIR` already exists as a directory writes the link *inside* it,
leaving a self-referential nested symlink that jj then reports as a new file in
the repo — so `rm -rf` the stale entry first rather than trying to overwrite it,
and run `jj status` afterwards to confirm nothing landed in the tree.

The rookery family's four entries (`rookery`, `rookery-search`,
`rookery-timeline`, `rookery-todos`) were removed from this cache namespace
entirely when the family moved to its own repository — see the top of this
file. It now resolves under a SEPARATE `rookery` namespace directory
(`~/.cache/typst/packages/rookery/<pkg>/<version>`), set up per that repo's
own `CLAUDE.md`. The `blogfeed`, `contents-panel`, `feeds`, `justify`,
`sidebar`, `slides` and `tooltip` entries under THIS `rheo` namespace are set
up and working; do not relink the namespace wholesale, which would clobber
them.

Then `just build` the package (skip this for a dist-less pure-Typst package —
see "Pure-Typst packages" below) and `rheo compile` a test project that
imports it. No per-package devShell needed either: this repo's own root
`flake.nix`/`.envrc` provide `just` and `typst`, and direnv finds them by
walking up from anywhere under the repo.

## Pattern: consuming the injected `rheo-context`

Core rheo injects per-file build context that a package cannot read
implicitly — a Typst function captures its definition scope, not the call
site. There are now TWO valid patterns, depending on what the package needs.

### Pattern A — template packages: explicit `ctx:`

A package that needs the CURRENT FILE's own handle (for a per-page template,
nav, etc.) takes it as an explicit parameter, because only the call site (the
vertebra itself) has `rheo-context` in scope:

```typ
#import "@rheo/<pkg>:x.y.z": template
#show: template.with(ctx: rheo-context())
```

**Guard requirement (do this in every package using this pattern):** assert
that `ctx` is a valid rheo-context and fail with a message pointing to rheo.
Put the assert at the top of the template, before any use of `ctx`:

```typ
#let template(ctx: none, doc) = {
  assert(
    type(ctx) == dictionary and "handle" in ctx,
    message: "@rheo/<pkg>: the template needs the per-file `rheo-context` "
      + "injected by Rheo. Apply it as `#show: template.with(ctx: rheo-context())` "
      + "and compile the project with Rheo (https://rheo.ohrg.org), not native Typst.",
  )
  // ...
}
```

This catches the common misuses: `ctx` omitted, passed as `none`, or not
rheo-context-shaped.

**Detect a rheo build before calling `rheo-context()`** rather than letting
pure native `typst compile` hard-error on an unbound variable:

```typ
#let ctx = if "rheo-context" in sys.inputs { rheo-context() } else {
  panic("@rheo/<pkg>: compile this project with Rheo (https://rheo.ohrg.org), not native Typst.")
}
```

`sys.inputs` is global to the bundle compile, so it is readable even where
the per-vertebra `rheo-context()` binding is not — this gives a native-Typst
build the friendly panic message instead of Typst's own
`unknown variable: rheo-context`. Still true, and still worth the warning:
**any in-file fallback binding of `rheo-context` clobbers rheo's real
injection.** An `#import "@rheo/<pkg>": rheo-context` sentinel, or a
top-level `#let rheo-context = ...`, both shadow the injected value under
rheo (the injection is prepended, so a later import/let wins). So do NOT
ship a package-level `rheo-context` fallback binding — it breaks the rheo
build; use the `sys.inputs` guard above instead.

### Pattern B — packages that work without rheo: feature-detect

A package that doesn't need the CURRENT FILE's handle — only the shared
spine-wide data, or nothing rheo-specific at all — should instead detect
rheo's presence rather than require it. This is the pattern for a package
whose primary supported mode is running under plain `typst compile` with no
rheo present at all.

- Shared spine data (title, spine tree, etc.) is reachable from ANY scope via
  `sys.inputs`, not just the injected per-file binding:

  ```typ
  #let rheo-context() = sys.inputs.at("rheo-context", default: (spine-flat: ()))
  ```

  (`blogfeed/0.1.1/src/lib.typ:32`.) Falls back to an empty/absent spine when
  built without rheo — no assert, no error, because running without rheo is
  the primary supported mode for this kind of package. For the exact keys
  `sys.inputs.rheo-context` carries and their stability, see rheo core's
  `docs/contract.md` rather than re-deriving the field list here — this
  repo doesn't own that inventory, and it has already gone stale here once.
  **`sys.inputs.rheo-context` carries no `handle`** (it is bundle-global,
  not per-file) — a package needing the CURRENT file's own handle still
  needs Pattern A's `rheo-context()` or `state("rheo-handle")` below.
- The CURRENT OUTPUT PAGE's own handle (if needed) is `state("rheo-handle")`,
  which rheo publishes per page in `rheo-page-init` (rheo core's
  `crates/core/src/typ/rheo.typ`; the checkout is at `/home/lox/code/_fcl/rheo`
  on this machine, NOT the `/home/lox/code/_rheo/` this line used to cite) —
  readable from package scope without any `ctx:` parameter.
DO NOT assert or panic when rheo is absent under this pattern — that's
Pattern A's job for packages that genuinely can't function without rheo.
Pick the pattern by whether the package's primary mode is "always under
rheo" (A) or "works standalone, rheo optionally enhances it" (B).

## Consolidation into `@rheo/sitemap`

`@rheo/sitemap` (`sitemap/0.1.0/`) owns the shared spine walk —
`context-of()`, `spine()`, `entries()`, `walk()`, `segment()`, `handle-url()`,
`current-handle()`, all in `sitemap/0.1.0/src/core.typ` — and exports three
views built on it: `sitemap`, `blogfeed` (ported from `@rheo/blogfeed`) and
`sidebar` (ported from `@rheo/sidebar`). Any new view over the spine belongs
in this package, not a package of its own.

`@rheo/blogfeed` and `@rheo/sidebar` are deprecated in favor of `@rheo/sitemap`
but not deleted: their `src/` is what `@rheo/sitemap` was ported from, and
that history stays readable. Both keep building and resolving at their
existing versions.

One constraint this consolidation raised, which will govern the next view
added to this package: a package manifest carries ONE `css_stylesheet`, so
every view in `@rheo/sitemap` shares `src/sitemap.css`, and rheo injects it
into any project importing any part of the package. A view whose rules would
restyle a page that never renders it must be scoped behind a wrapper class
the view itself emits (see `sidebar`'s `.rheo-sidebar-layout`).

## Pure-Typst packages

Most packages here ship JS (a `package.json` + vite build). A package can
also be pure Typst (+ CSS) — no `package.json`, no `pnpm-lock.yaml`, no build
step at all: `@rheo/feeds` points `typst.toml`'s `entrypoint` straight at
`src/lib.typ`, no `css_stylesheet` because it emits XML, not HTML — no
`dist/`, and nothing to build before `just test`/`rheo compile` picks up an
edit. It is currently the only buildless package left in this repo, now that
the rookery family (which included both buildless and built packages, and
was the reason this distinction is documented at all) has moved to its own
repository — see the top of this file. When adding a package, the built
shape (`package.json` + vite, like `sidebar`, `blogfeed`, `contents-panel`,
`justify`, `slides` and `tooltip`) is the default; buildless needs a reason as
good as feeds's.

The built shape is narrower than "everything lives in `dist/`", though: a
built package's `entrypoint` and `css_stylesheet` point at `src/` — vite only
copies those files into `dist/` byte-identically, so the manifest names the
originals — and `dist/` holds ONLY the built JavaScript bundle (e.g.
`dist/lib.js`). This is what lets a package be consumed straight off a git
ref with no build step at all: `src/` is checked in and carries a working
entrypoint and stylesheet on its own; only the JS bundle is genuinely
missing outside a release. `justify` is the one exception that also stays
built end-to-end for its JS — see its `typst.toml` for why.

`.tangled/workflows/packages-publish.yml` (at the rheo root) handles three cases per package: a
`package.json` present means `pnpm install && pnpm run build`; no
`package.json` but a `build:` recipe in the package's own `Justfile` means
`just build`; neither means no build step at all. The release archive step
tars `src/` always, and ADDS `dist/` on top of it when the build produced
one — so a dist-less package like `@rheo/feeds` ships its `src/` directly,
and a built package like `sidebar` ships both `src/` (entrypoint, stylesheet)
and `dist/` (the JS bundle).

## Cross-package data without an import: the beacon protocol

A package can contribute data to another package it has no import
relationship with, in either direction, by emitting a `#metadata((..))
<label>` beacon and letting the other side `query()` for it back.
`@rheo/feeds`'s `<feeds:item>` protocol (`feeds/0.1.3/src/lib.typ`'s
`items()`/`item()`) is the first instance of this pattern in the repo: any
vertebra, or any package, can emit `#metadata((title: ..., ...))
<feeds:item>`, and its `items()` source reads every one of them back
from the bundle root — with nothing importing anything in either direction.
rheo compiles a whole project in one `typst::compile` pass, so a `query()`
at bundle root sees a beacon from any vertebra, the same fact `@rookery/core`'s
(formerly `@rheo/rookery`'s) own cross-vertebra beacons (`<rheo-meta:<handle>>`)
rely on in its own repository.

This is the FALLBACK, not the first thing to reach for. Where the data
already has a synchronous accessor — a function you can call directly, the
way `@rookery/core`'s `ideas()` hands back every note as a plain array — call
it directly instead, with a small function reshaping its output for the
consumer and no beacon or `query()` involved. `@rheo/feeds`'s own readme
carries both worked examples side by side ("Sourcing from another package"
for the accessor path, "The `<feeds:item>` beacon protocol" for this one)
along with the reasoning for reaching for a beacon only when no accessor
exists to call — an arbitrary hand-authored page with no registry behind it,
or a package that holds data but exposes no accessor for it.

## Issue tracking

`.beads/` is gitignored and local-only here, as it is everywhere else — the db,
its lock files, and `issues.jsonl` all stay machine-local, and a `br` mutation
therefore produces nothing to commit. Use `br` per the global workflow.

Tracking `issues.jsonl` was tried in this repo and reverted. It did carry bead
state between machines, but br REIMPORTS from that file, so a copy arriving from
another machine can silently revert a close, and two machines mutating beads at
once conflict over the whole file. Bringing beads in from elsewhere is now an
explicit act, not a side effect of a pull: put the entries in
`.beads/issues.jsonl` and run `br sync --import-only --force` (plain
`--import-only` short-circuits on an unchanged content hash and does nothing).

Two things about `br` in this repo that cost time to find out:

- **It does not reliably re-export after a mutation.** MEASURED: a
  `br delete --force --hard` of eleven issues left all eleven in
  `issues.jsonl` still marked `open`, so the next import resurrected them.
  Run `br sync --flush-only --force` after any delete or close, and re-check
  with `br list` — the export guard refuses a flush that would drop issues the
  JSONL still holds, which is exactly the case after a delete.
- **`br list -a` silently caps at 50 rows.** Pass `--limit` before trusting any
  count or diff taken from it.

The prefix is `rheo-packages` (`br config list` reports `issue_prefix:
rheo-packages`). Beads for this repo previously lived in the machine-global
`~/.beads/` db — there was no `.beads/` here, so `br` fell back to it — which
is why the CLOSED history of the rookery/rookery-search work carries
`br-vio-core-*` ids and is absent from this repo's db. Source comments citing
bead ids like `rookery-bib-minted-m6h` refer to that history. One further
legacy id, `rp-ci-check-workflow-cqn`, predates the prefix settling on
`rheo-packages`.
