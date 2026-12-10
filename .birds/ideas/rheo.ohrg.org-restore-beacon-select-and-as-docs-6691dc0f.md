---
id: rheo.ohrg.org-restore-beacon-select-and-as-docs-6691dc0f
short-id: '66'
title: Restore beacon select and as docs
priority: 3
labels:
- doc-beacon-attributes
deps: []
closed: true
closed-at: 2026-12-10T18:56:53+01:00
---
Touches: site/pages/beacons.typ

The Beacons page's explanation of the `<rheo-content>` placeholder's three
attributes is commented out, so the published page shows two code samples and
no account of `page`, `select` or `as`.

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
CI build only (a pinned release binary), and does not reflect local engine
changes. There is no test or lint step; the "when done" criterion is that the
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

## The facts, checked against rheo's source

From the module doc of `crates/core/src/transclude.rs`:

- `page` (required): the compiled page's output path relative to the format's
  build directory — `notes/etal.html`, not `notes/etal.typ`.
- `select` (optional): a bare tag name (`main`, `article`) or a leading-dot
  class (`.rheo-content`). Absent, the first match wins in this order: the
  page's `<main>`; else the first element with class `rheo-content`; else the
  first with class `rheo-feed-content` (a compatibility alias kept for
  templates written for rheo's retired Rust feed generator); else the whole
  `<body>`.
- `as` (optional): `escaped` (default; `&`, `<`, `>` entity-escaped, for an
  Atom `<content type="html">`), `raw` (verbatim, for
  `<content type="xhtml">`), or `json` (escaped as the body of a JSON string,
  for a JSON Feed's `content_html`). A placeholder written inside a JSON
  string may backslash-escape its own attribute quotes; rheo unescapes them.
- The placeholder is replaced by the INNER HTML of the selected element.
  Relative hrefs inside it are NOT rewritten, so a nested page's `../x.html`
  links will be wrong in an absolute-URL context like a feed.
- Placeholders resolve only inside assets minted from marrow, never in an
  ordinary page's own body.
- A malformed placeholder is a build error naming the asset: a missing `page`
  attribute, or a `>` character inside an attribute value.

## Steps

1. The commented block starts at the line found by
   `rg -n '// `page` is required' pages/beacons.typ` (one hit, line 14) and
   runs through the line ending `leaving the chrome outside it:` (line 20).
   Delete the comment block and replace it with visible prose covering every
   bullet above, in the same order. Keep the existing footnote about
   `rheo-feed-content` (it is inside the commented text) as a real
   `#footnote[...]`, but drop its `#link(<atom-feeds>)` sentence only if it no
   longer reads naturally.
2. Keep the two existing code samples (the bare placeholder near the top and
   the `#asset("excerpt.xml", ...)` sample after
   `You can specify a beacon in marrow like so`).
3. Add one sentence after the attribute explanation stating the two
   malformed-placeholder build errors.

## Do not

- Do not rename the page or its id; "beacon" stays the page's term even
  though `rheo-context.typ` also uses "beacon" for the metadata beacon.
- Do not document `<rheo-head>` or `.rheo/head.html`; they live on the Head
  control page.

## VERIFY

1. `rg -n '^//' pages/beacons.typ` prints nothing.
2. `rg -n 'json' pages/beacons.typ` and `rg -n 'rheo-feed-content' pages/beacons.typ` each print at least one hit.
3. The compile command above exits 0, and `rg -n 'select' build/html/beacons.html` prints at least one hit.