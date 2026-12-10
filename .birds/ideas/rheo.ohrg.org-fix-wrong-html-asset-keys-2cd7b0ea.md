---
id: rheo.ohrg.org-fix-wrong-html-asset-keys-2cd7b0ea
short-id: '2'
title: Fix wrong HTML asset keys
priority: 4
labels:
- fix-html-asset-keys
deps: []
closed: true
closed-at: 2026-12-10T18:56:55+01:00
---
Touches: site/pages/packages.typ, site/pages/format-html.typ

Two pages tell readers to write `rheo.toml`/`typst.toml` keys that rheo
silently ignores, and link to an example directory that no longer exists.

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

- The HTML stylesheet key is **`css_stylesheet`, singular**. rheo reads
  exactly that name (`const STYLESHEETS: &str = "css_stylesheet";` in
  `crates/html/src/lib.rs`), both in `rheo.toml`
  `[html.assets]`/`[[html.assets]]` and in a package's `typst.toml`
  `[tool.rheo.html]`. The plural `css_stylesheets` is not an alias: an unknown
  key is swallowed without a warning, so the stylesheet is simply never
  injected. `js_scripts` (plural) IS correct — leave it.
- `auto_detect_packages` exists only **inside a format table** (`[html]`,
  `[pdf]`, `[epub]`). At the top level of `rheo.toml` it is an unknown key and
  does nothing. `pages/rheotoml.typ` already documents it correctly under
  `[html]`; `pages/packages.typ` does not.
- rheo no longer has an `examples/` directory. The tooltip example now ships
  as the `@rheo/tooltip` package, which lives at `packages/tooltip` in the rheo
  repository itself (`packages/tooltip` exists in this checkout). **Operator
  decision: the link target is the Tangled URL
  `https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages/tooltip`.** Do not
  link to the archived GitHub `rheo-packages` repository, and do not link to
  `examples/tooltip_html`.

## Steps

1. Replace every `css_stylesheets` with `css_stylesheet` in both files. Find
   them with:

       rg -n 'css_stylesheets' pages

   At filing this printed four hits: `packages.typ:46` (a `typst.toml` code
   block), `packages.typ:52` (the bullet "`css_stylesheets` --- path to a CSS
   file"), `format-html.typ:84` (prose under `=== Multiple asset blocks`) and
   `format-html.typ:90` (a `[[html.assets]]` code block).
2. In `pages/packages.typ`, under the heading `=== Turning off automatic
   detection` (anchor: `rg -n 'Turning off automatic detection' pages`), the
   code block shows a bare top-level `auto_detect_packages = false`. Put it
   under an `[html]` table header instead, and change the sentence before it
   to say the key is set per format, on that format's own table (`[html]`,
   `[pdf]` or `[epub]`), and turns detection off for that format alone.
3. In `pages/format-html.typ` there are two links ending in
   `examples/tooltip_html` (anchor: `rg -n 'tooltip_html' pages`; at filing,
   lines 27 and 71). Point both at
   `https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages/tooltip`
   (a literal URL string, not `rheo-source-url + ...`, since the Tangled URL
   is not the GitHub source URL that variable holds), and reword the link text so it calls it the `@rheo/tooltip`
   package rather than an "example project". Line 71's sentence also mentions
   "a modern JS bundling toolchain" — keep that claim.

## Do not

- Do not touch `pages/rheotoml.typ`; its `auto_detect_packages` example is
  already right.
- Do not rename `js_scripts` or `copy`.
- Do not rewrite the "prewarm the `@rheo` namespace" sentence or the "local
  Typst package cache" sentence in `packages.typ` — another bird
  (`Document package namespaces`) rewrites those, and may fly at the same
  time, so keep your edits to the lines named above.

## VERIFY

1. `rg -n 'css_stylesheets' pages` prints nothing.
2. `rg -n 'css_stylesheet\b' pages/packages.typ pages/format-html.typ` prints
   at least four hits.
3. `rg -n 'tooltip_html' pages` prints nothing; `rg -n 'rheo/tree/main/packages/tooltip' pages/format-html.typ` prints two hits.
4. `rg -n -B3 'auto_detect_packages = false' pages/packages.typ` shows an
   `[html]` line inside the same code block.
5. The compile command above exits 0.