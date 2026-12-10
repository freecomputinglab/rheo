---
id: rheo.ohrg.org-bump-the-docs-version-to-0-6-4-6450bed8
short-id: '64'
title: Bump the docs version to 0.6.4
priority: 3
labels:
- docs-version-bump
deps: []
closed: true
closed-at: 2026-12-10T18:56:53+01:00
---
Touches: site/pages/index.typ, site/rheo.toml, site/build.sh

The site tells readers to write `version = "0.4.0"` in their `rheo.toml`,
its own `rheo.toml` says 0.6.0, and `build.sh` downloads rheo v0.6.3 to build
it. The released rheo is 0.6.4. This bird brings all three to 0.6.4.

## What you are working in

The docs site lives at `site/` in the rheo repository, and the flight root is
the rheo repository. It is the user-facing documentation site for `rheo`, a
Typst-to-PDF/HTML/EPUB compiler. The site is itself authored in Typst and built
with rheo. Pages live in `site/pages/` (`content_dir = "pages"`).

Every `pages/...`, `rheo.toml` and `build/...` path in this bird is relative to
`site/`, and so is every `rg` command, so run them from `site/`. Paths starting
`crates/`, `docs/` or `changelog.md` are at the repo root.

Build with the engine from this same repo:

    cd site && cargo run -q --manifest-path ../Cargo.toml -- compile .

Output lands in `site/build/html/`. **Do NOT run `site/build.sh`** -- it is the
CI build only (it downloads a release binary and needs network); you only edit
it here. There is no test or lint step; the "when done" criterion is that the
compile above exits 0 with no new errors.

Every page opens with a two-line header (`#import "index.typ": ...` then
`#show: sidebar-site.with(current: "<id>")`). Leave those lines alone.

The site documents the RELEASED rheo, 0.6.4. The engine source in this repo is ahead of that release; do not document
anything from rheo's `changelog.md` section headed `# Unreleased` (ligaments, `[watch]`, `rheo-spine`, `image_assets`,
`--timings`, `--iterations`, `--events`, `--trigger`, a `packages = [...]`
list inside `[packages.<ns>]`).

Prose register: short declarative sentences, second person, one sentence per
source line (the existing pages break lines at sentence ends). Match the
neighbouring paragraphs.

## The facts

`pages/index.typ` defines `#let rheo-version = "0.4.0"` and a
`code-with-version` helper that substitutes it for the literal `{version}`
in code blocks — `pages/rheotoml.typ`'s default-config block and
`pages/getting-started.typ`'s `rheo.toml` example both render through it, so
both currently show `0.4.0`. A `rheo.toml` whose `version` differs from the
running binary makes rheo print a version-mismatch warning on every build.

## Steps

1. In `pages/index.typ`, change `#let rheo-version = "0.4.0"` (anchor:
   `rg -n '#let rheo-version' pages`, one hit, line 3) to `"0.6.4"`.
2. In `rheo.toml` (the one in `site/`), change the first line
   `version = "0.6.0"` (anchor: `rg -n '^version' rheo.toml`) to
   `version = "0.6.4"`.
3. In `build.sh`, change `RHEO_VERSION="v0.6.3"` (anchor:
   `rg -n 'RHEO_VERSION=' build.sh`, one hit, line 10) to
   `RHEO_VERSION="v0.6.4"`. Operator decision: the CI binary moves to 0.6.4 with
   the docs. Nothing else in `build.sh` has to change with it: `RHEO_VERSION` is
   used only to name the cache directory (`.rheo-binary/$RHEO_VERSION`) and to
   build the download URL
   `https://github.com/freecomputinglab/rheo/releases/download/${RHEO_VERSION}/rheo-x86_64-unknown-linux-gnu.zip`;
   there is no pinned checksum or digest. The `v0.6.4` asset at that URL exists
   (checked 2026-12-10: HTTP 200), so no URL edit is needed either.

## Do not

- Do not edit the `min_version = "0.6.0"` example or the error-message
  sample in `pages/packages.typ`; those are illustrations, not the current
  version.
- Do not edit `site-nav` or anything else in `index.typ`.
- Do not edit anything in `build.sh` other than the `RHEO_VERSION` line.

## VERIFY

1. `rg -n '#let rheo-version = "0.6.4"' pages/index.typ` prints one hit.
2. `rg -n '^version = "0.6.4"' rheo.toml` prints one hit.
3. `rg -n '^RHEO_VERSION="v0.6.4"' build.sh` prints one hit.
4. The compile command above exits 0 and its output contains no line
   mentioning a version mismatch (the engine in this repo is 0.6.4).
5. `rg -n '0.6.4' build/html/rheotoml.html` prints at least one hit.