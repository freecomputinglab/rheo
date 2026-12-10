---
id: rheo.ohrg.org-document-marrow-metadata-helpers-20c79553
short-id: '20'
title: Document marrow metadata helpers
priority: 2
labels:
- doc-marrow-metadata
deps:
- blocked-by:rheo.ohrg.org-document-the-marrow-table-and-positions-75e1e40b
- blocked-by:rheo.ohrg.org-add-synthesized-to-the-context-table-0cd932e7
closed: false
---
Filed in the old rheo.ohrg.org repo; its paths are now under `site/` in rheo.

Touches: pages/marrow.typ, pages/rheo-context.typ

Inside a `.marrow.typ`, rheo provides `rheo-metadata(handle)` and
`rheo-metadata-all()` for reading every page's `#set document(...)` values,
which is how feeds and index pages are built. The site mentions them only in
a commented-out line.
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

## The facts (rheo `docs/contract.md`, "Metadata helpers")

- `rheo-metadata(handle)` returns a dictionary of whichever of `title`,
  `author`, `description`, `keywords` and `date` that page set via
  `#set document(...)` (absent keys omitted). It is the same function as
  `rheo-context().metadata-of`, and is in scope both in every page and at the
  marrow root.
- `rheo-metadata-all()` is in scope at the marrow root ONLY. It returns one
  dictionary per clickable page in spine order, each
  `(handle: ..., path: ..., ..that page's metadata)`.
- Both need `#context`, since they query the compiled bundle.
- Both return nothing for the combined PDF (it has no per-page metadata, and
  marrow does not run there anyway).
- `title`/`description` come back as Typst content, `author`/`keywords` as
  arrays, `date` as a `datetime`.

## Steps

1. Before writing the example, test it. Make a scratch project OUTSIDE this
   repo, e.g. `/tmp/marrow-meta/` with `a.typ` containing
   `#set document(title: [A], date: datetime(year: 2026, month: 1, day: 2))`
   and some text, and a `.marrow.typ` containing your example; compile it with
   `cargo run -q --manifest-path /home/lox/code/_fcl/rheo/Cargo.toml -- compile /tmp/marrow-meta --html`
   and confirm the minted file appears under `/tmp/marrow-meta/build/html/`.
   A suggested example (adjust until it compiles):

   ```typ
   #context document("archive.html", format: "html", title: [Archive])[
     #for m in rheo-metadata-all().filter(m => "date" in m) [
       - #m.at("title", default: m.handle) --- #m.date.display()
     ]
   ]
   ```

   If no variant compiles, report that instead of documenting it.
2. In `pages/marrow.typ`, add a section `== Reading every page's metadata`
   directly after the paragraph that begins `Typst has no facility for
   enumerating` (anchor: `rg -n 'Typst has no facility for enumerating' pages`,
   one hit at filing, line 56), covering the facts above and the tested
   example. Link `#link(<vertebra-metadata>)[metadata-of]` (a label on the
   rheo-context page).
3. In `pages/rheo-context.typ`, the line found by
   `rg -n '// In addition to `metadata-of`' pages` (one hit, line 115) is a
   commented-out sentence. Replace it with a visible sentence saying that
   inside a `.marrow.typ`, `rheo-metadata-all()` returns every page's metadata
   at once, linking `#link(<marrow>)[marrow]`.

## Do not

- Do not edit the `[marrow]`/position/`marrow =` material in `marrow.typ` —
  the bird `Document the marrow table and positions` owns it and lands first.
- Do not edit the `rheo-context.typ` field table — the bird `Add synthesized
  to the context table` owns it and lands first.
- Do not leave the scratch project inside this repo.

## VERIFY

1. `rg -n 'rheo-metadata-all' pages/marrow.typ pages/rheo-context.typ` prints at least one hit in each file.
2. `rg -n '^// In addition' pages/rheo-context.typ` prints nothing.
3. The compile command above exits 0.