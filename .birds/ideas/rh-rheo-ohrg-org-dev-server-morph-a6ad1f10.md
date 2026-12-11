---
id: rh-rheo-ohrg-org-dev-server-morph-a6ad1f10
short-id: a6
title: 'rheo.ohrg.org: dev-server morph'
created-at: 2026-12-11T11:28:17+01:00
priority: 2
labels:
- docs-0-7-0-morph
deps: []
closed: true
closed-at: 2026-12-11T11:42:40+01:00
---
## Operator decisions

- 2026-12-11: rheo 0.7.0 ships with the CURRENT hand-written site in `site/` updated for it. The bower book
  ("Rebuild rheo.ohrg.org as a bower book") comes after the release and ports whatever `site/` says then.
  This reverses the 2026-12-10 "do not update the old site" decision.
- Load the `lachlanify` skill before writing any prose a reader of the site will see, and write in its
  documentation register. Match the voice of the page you are editing.
- Facts must hold for rheo 0.7.0, which is `main` as it stands (check against the working tree, not the
  0.6.4 tag). `changelog.md`'s `# Unreleased` section is what 0.7.0 adds.
- Build the site with the rheo from this repo, from `site/`:
  `cargo run -q --manifest-path ../Cargo.toml -- compile .` must build clean (see `site/CLAUDE.md`; never
  run `site/build.sh`).

### Document dev-server morph and js_rehydrate

(was bird `rheo.ohrg.org-document-dev-server-morph-and-js-f5c0cbc3`; its paths are the OLD site's, under `site/`)

Touches: site/pages/format-html.typ, site/pages/packages.typ

Since 0.6.4, `rheo watch` patches the open page in place after a content edit
instead of reloading it, and a package shipping JavaScript has to opt in or
its pages keep reloading. Neither half is on the site.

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

## The facts (rheo `changelog.md` `# 0.6.4`; `docs/contract.md` "Dev-server rehydrate protocol")

- For the HTML dev server: a rebuild that touched only `.typ` sources no
  longer reloads the browser. The client refetches the page and morphs the
  new HTML into the live DOM (with the Idiomorph library), so scroll
  position, focus, text selection, open `<details>` and playing media survive
  the edit. A rebuild that touched assets (CSS, JS, copied files) still
  reloads.
- A morph does not re-run the page's scripts, so any page carrying a script
  that has not opted in falls back to a full reload. Pages with no scripts get
  the morph immediately. One undeclared script anywhere on the page makes the
  whole page reload.
- For package authors, opting in has two halves, both required:
  1. `js_rehydrate = true` in the package's `[tool.rheo.html]` block in
     `typst.toml` (default `false`). rheo then renders that block's script tags
     with a `data-rheo-rehydrate` attribute.
  2. The script registers a callback:
     `(window.__rheoRehydrate ??= []).push(fn)`. The `??=` is required —
     load order between rheo's live-reload client and the package script is
     not guaranteed.
- Callbacks run after each morph, in registration order; if one throws, the
  page reloads. No callback may rely on another having run first.
- Callbacks must be idempotent on a morphed DOM: Idiomorph mutates elements
  in place, so event listeners on surviving nodes survive, and naively
  re-attaching them makes them fire twice. A workable pattern is to keep an
  `AbortController` per widget container, abort the previous one, and re-wire
  with its signal. A package that has not done this work should leave
  `js_rehydrate` unset and accept the reload.
- The protocol is marked experimental.

## Steps

1. `pages/format-html.typ`: after the paragraph that introduces the dev
   server and its `rheo watch my-project --html --open` code block (anchor:
   `rg -n 'Rheo also provides a development server' pages`, one hit, line 20),
   add a short paragraph on morph-vs-reload: what survives an edit, that asset
   edits still reload, and that pages with package scripts reload unless every
   such package opts in — linking `#link(<packages>)[Packages]`.
2. `pages/packages.typ`: add a new `=== Surviving live edits` section
   directly BEFORE `=== Requiring a minimum Rheo version` (anchor:
   `rg -n '=== Requiring a minimum Rheo version' pages`, line 58) covering the
   package-author facts above, with a `toml` example of `[tool.rheo.html]`
   carrying `js_rehydrate = true` and a `js` example of the registration line
   using the AbortController pattern. State that it is experimental.

## Do not

- Do not touch `css_stylesheet`/`auto_detect_packages`/tooltip text or the
  "prewarm"/"package cache" sentences; other birds (`Fix wrong HTML asset
  keys`, `Document package namespaces`) own them and may fly at the same time, so keep your edits to the two
  places named in the steps.
- Do not document any `rheo watch` flag or `[watch]` key — those are
  unreleased.

## VERIFY

1. `rg -n 'js_rehydrate' pages/packages.typ` prints at least one hit.
2. `rg -n '__rheoRehydrate' pages/packages.typ` prints at least one hit.
3. `rg -n 'morph' pages/format-html.typ` prints at least one hit.
4. The compile command above exits 0.