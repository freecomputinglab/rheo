---
id: rheo.ohrg.org-bump-the-docs-version-to-0-6-4-6450bed8
short-id: '64'
title: Bump the docs version to 0.6.4
priority: 3
labels:
- docs-version-bump
deps: []
closed: false
---
Filed in the old rheo.ohrg.org repo; its paths are now under `site/` in rheo.

Touches: pages/index.typ, rheo.toml

The site tells readers to write `version = "0.4.0"` in their `rheo.toml`,
and its own `rheo.toml` says 0.6.0. The released rheo is 0.6.4.
## What you are working in

`/home/lox/code/_fcl/rheo.ohrg.org` is the user-facing documentation site for
`rheo`, a Typst-to-PDF/HTML/EPUB compiler. The site is itself authored in
Typst and built with rheo. Pages live in `pages/` (`content_dir = "pages"`).

Build from the repo root with the locally-built rheo in the sibling checkout:

    cargo run -q --manifest-path /home/lox/code/_fcl/rheo/Cargo.toml -- compile .

Output lands in `build/html/`. **Do NOT run `build.sh`** — CI only, pinned
release binary. There is no test or lint step; the "when done" criterion is
that the compile above exits 0 with no new errors.

Every page opens with a two-line header (`#import "index.typ": ...` then
`#show: sidebar-site.with(current: "<id>")`). Leave those lines alone.

The site documents the RELEASED rheo, 0.6.4. The sibling checkout is ahead of
that release; do not document anything from rheo's `changelog.md` section
headed `# Unreleased` (ligaments, `[watch]`, `rheo-spine`, `image_assets`,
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
2. In `rheo.toml` at the repo root, change the first line
   `version = "0.6.0"` (anchor: `rg -n '^version' rheo.toml`) to
   `version = "0.6.4"`.

## Do not

- Do not edit the `min_version = "0.6.0"` example or the error-message
  sample in `pages/packages.typ`; those are illustrations, not the current
  version.
- Do not edit `site-nav` or anything else in `index.typ`.
- Do not touch `build.sh`'s pinned `RHEO_VERSION`; CI pins are the operator's
  call.

## VERIFY

1. `rg -n '#let rheo-version = "0.6.4"' pages/index.typ` prints one hit.
2. `rg -n '^version = "0.6.4"' rheo.toml` prints one hit.
3. The compile command above exits 0 and its output contains no line
   mentioning a version mismatch.
4. `rg -n '0.6.4' build/html/rheotoml.html` prints at least one hit.