---
id: rh-rebuild-rheo-ohrg-org-as-a-bower-book-9de842a7
short-id: 9d
title: Rebuild rheo.ohrg.org as a bower book
created-at: 2026-12-10T19:00:56+01:00
priority: 3
labels:
- docs-bower
- parked
deps: []
closed: false
---
Parked until bower 0.1.0 is released (operator, 2026-12-10). Before unparking, re-read this bird against
bower 0.1.0 as released: bower's own docs win wherever they disagree with it.

## Goal

rheo.ohrg.org is rebuilt as a bower book instead of a hand-written rheo site. Bower
(`/home/lox/code/_fcl/bower`, moving to Tangled later) reads numbered Typst comments (`//@3.1[Title] ...`)
out of Rust source, plus `.typ` sidecars made of `#twig(...)` calls (`@bower/core`), and builds them into a book
compiled to HTML, PDF and EPUB by rheo. Every page of the current site is ported into twigs: nothing
the old site says is lost, and the hand-written site in `site/` is retired once the book serves the domain.

## Operator decisions

- 2026-12-11: the rebuild comes AFTER rheo 0.7.0 is released; the old site is updated for 0.7.0 first
  (overrides "The old site is not updated in the meantime" below). Port `site/` as it stands then.

- Port ALL of the old site into bower twigs (2026-12-10). Do not rewrite content during the port beyond what
  the twig format needs; content changes the old site is missing are a separate bird ("Carry the docs the
  old site is missing into the bower book"), flown after this one.
- The old site is not updated in the meantime: there is no point editing `site/pages/` before the port.

## What exists today

- `site/` in this repo: built by Cloudflare Pages (`rheo-ohrg-org`) from `site/` of the GitHub mirror, with
  `site/build.sh` (downloads a pinned rheo release) and `site/wrangler.toml`. See
  `/home/lox/code/_tangled/infra/docs/tangled.md` (rheo, Site).
- Pages to port (30, recounted 2026-12-26 with `ls site/pages/*.typ`): `404.typ`, `assets.typ`, `atom-feeds.typ`, `beacons.typ`, `build-dir.typ`, `cli.typ`, `content-dir.typ`, `core.typ`, `endmatter.typ`, `faq.typ`, `format-epub.typ`, `format-html.typ`, `format-pdf.typ`, `frontmatter.typ`, `getting-started.typ`, `head-control.typ`, `index.typ`, `init.typ`, `inputs.typ`, `lsp.typ`, `marrow.typ`, `migrate.typ`, `package-namespaces.typ`, `packages.typ`, `pkg-slides.typ`, `relative-linking.typ`, `rheo-context.typ`, `rheotoml.typ`, `spines.typ`, `why-is-rheo.typ`.
  Navigation order and titles: the `site-nav` list in `site/pages/index.typ`; PDF order: `[pdf.spine]` in
  `site/rheo.toml`. Shared helpers (`code-with-version`, `rheo-version`, source URLs) are in `site/pages/index.typ`.
- Bower's own docsite skin (`packages/docsite/` in the bower repo) is the likely template.

## To decide when unparking (operator)

- Where twigs live: sidecars beside the site, comments in rheo's Rust source, or both.
- Whether the book replaces `site/` in place or lives in a new directory, and how Pages builds it.
- What happens to rheo.ohrg.org's URLs (redirects from old page paths).

## Done when

Every page above has a home in the book (a checklist in the flight), the book builds in CI or on Pages, and
rheo.ohrg.org serves it.
