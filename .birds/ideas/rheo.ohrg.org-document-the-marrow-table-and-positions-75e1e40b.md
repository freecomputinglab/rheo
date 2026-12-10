---
id: rheo.ohrg.org-document-the-marrow-table-and-positions-75e1e40b
short-id: '7'
title: Document the marrow table, positions and metadata helpers
priority: 4
labels:
- doc-marrow-table
deps:
- blocked-by:rheo.ohrg.org-add-synthesized-to-the-context-table-0cd932e7
closed: true
closed-at: 2026-12-10T19:13:24+01:00
---
Touches: site/pages/marrow.typ, site/pages/rheo-context.typ

The Marrow page documents a `rheo.toml` key that rheo 0.6.3 retired, and knows
nothing about marrow's two positions. Separately, inside a `.marrow.typ` rheo
provides `rheo-metadata(handle)` and `rheo-metadata-all()` for reading every
page's `#set document(...)` values (which is how feeds and index pages are
built), and the site mentions them only in a commented-out line on the
`rheo-context` page. This bird fixes all three.

This bird waits on the bird "Add synthesized to the context table", because both
edit `site/pages/rheo-context.typ` and that bird owns the field table there.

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

`pages/marrow.typ:1-2` is the standard two-line page header. Leave it alone.

## The page as it stands

`pages/marrow.typ` is 58 lines:

- `= Marrow` at `:4`, intro prose `:6-8`
- `== Crafting marrow` at `:10`, body `:12-21` — create `.marrow.typ` at the
  top of the content directory; `document()` and `asset()` are in scope there
- `:23-27` — the filename override: prose at `:23` says "If you'd rather call
  the file something else, set the top-level `marrow` key in `rheo.toml`,
  resolved against `content_dir`", then a ```toml block at `:25-27` reading
  `marrow = "bundle-root.typ"`
- `:30` — marrow never produces a `.marrow.html`, never appears in the spine,
  the sidebar or a prev/next pager
- `:35-37` — a page marrow mints gets the same head-asset injection as an
  ordinary vertebra
- `== Reading across the spine` at `:38`, body `:38-58`

The page describes exactly ONE marrow file per project. There is no
prologue/epilogue pair, no outranking rule, and no position key anywhere on
it — confirmed by search: `prelude`, `prologue`, `epilogue` and
`dot_marrow_is_epilogue` have zero hits anywhere under `site/`.

## What rheo now does

Marrow has TWO POSITIONS relative to the vertebrae, and two explicit
filenames that name them:

- `.marrow.prologue.typ` is spliced BEFORE every `#document(...)` block at the
  bundle root, so a `#show`/`#set` rule in it reaches vertebrae that already
  exist.
- `.marrow.epilogue.typ` is spliced AFTER them.

A bare `.marrow.typ` is a fallback for whichever position the other two leave
open. **Either explicit name outranks it, and when one is present the bare
file is not read at all** — that last clause is the part that surprises
people and must be stated, not implied.

Where a bare `.marrow.typ` lands is set by a new `[marrow]` table, which also
absorbs the filename override that `:23-27` currently documents as a
top-level key:

    [marrow]
    file = "bundle-root.typ"   # was the top-level `marrow` key
    position = "epilogue"      # or "prologue" (default: "epilogue")

`position` governs ONLY where a bare `.marrow.typ` lands. It never moves an
explicitly-named one. And a project's `position` never moves a package's bare
marrow — a package's is always an epilogue, since one project's key has no
business relocating a dependency's splice. A package shipping its own marrow
is a real case on this site (`@rheo/feeds` mints Atom feeds that way), so that
rule earns its sentence.

Two keys were retired by this in 0.6.3: the top-level `marrow = "..."` becomes
`[marrow] file`, and a boolean named `dot_marrow_is_epilogue` becomes
`[marrow] position`. The boolean was never documented on this site, so you
only have to rewrite the `file` half — but a reader upgrading may have it in
their `rheo.toml`, which is why the migration is documented on the Migrate
page by a separate bird.

## The metadata helpers (rheo `docs/contract.md`, "Metadata helpers")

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

1. Rewrite `:23-27` — the filename-override paragraph and its ```toml block —
   to use the `[marrow]` table. The prose still says what it said (call the
   file something else; the path resolves against `content_dir`), but the key
   becomes `file` inside a `[marrow]` table:

       [marrow]
       file = "bundle-root.typ"

   Do NOT leave the old top-level form alongside it as an alternative. The
   top-level key is retired, not deprecated-but-working, and showing both
   would invite a reader to pick the one that warns.

2. Add a section documenting the two positions and the outranking rule. Give it
   its own `==` heading — `== Marrow positions` or similar — and place it after
   `== Crafting marrow`'s body and the `[marrow]` block from step 1, but BEFORE
   the `== Reading across the spine` section at `:38`. A reader needs to know
   the file exists and how to name it before they care where it splices.

   Cover, in this order: the two explicit filenames and what "before" and
   "after every `#document(...)` block" actually buys (a `#show`/`#set` in a
   prologue reaches pre-existing vertebrae; an epilogue's does not); that a
   bare `.marrow.typ` fills whichever position is left open; that either
   explicit name outranks the bare file and the bare file is then not read at
   all; `[marrow] position` and its `"epilogue"` default; and that a project's
   `position` never moves a package's bare marrow.

3. Keep the existing statements at `:30` and `:35-37` true for the new
   filenames. `:30` says marrow never produces a `.marrow.html` of its own and
   never appears in the spine, the sidebar navigation or a prev/next pager —
   check that its wording does not tie itself to the single literal
   `.marrow.typ` in a way that now reads as excluding the prologue and
   epilogue files. If it does, generalise it; if it already reads generically,
   leave it untouched and say so in your report.

4. Match the surrounding voice: declarative present tense, second person for
   instructions, one idea per sentence, `---` for em dashes, no "simply" or
   "just". Read `:12-21` and `:30-37` before writing.

5. Metadata helpers: first test the example. Make a scratch project OUTSIDE
   this repo, e.g. `/tmp/marrow-meta/`, with `a.typ` containing
   `#set document(title: [A], date: datetime(year: 2026, month: 1, day: 2))`
   and some text, and a `.marrow.typ` containing your example. Compile it from
   `site/` with
   `cargo run -q --manifest-path ../Cargo.toml -- compile /tmp/marrow-meta --html`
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

6. In `pages/marrow.typ`, add a section `== Reading every page's metadata`
   directly after the paragraph that begins `Typst has no facility for
   enumerating` (anchor: `rg -n 'Typst has no facility for enumerating' pages`,
   one hit at filing, line 56), covering the metadata facts above and the
   tested example. Link `#link(<vertebra-metadata>)[metadata-of]` (a label on
   the rheo-context page). Keep this section after the positions section from
   step 2 and after everything else on the page.

7. In `pages/rheo-context.typ`, the line found by
   ``rg -n '// In addition to `metadata-of`' pages`` (one hit, line 115, under
   `== Example: building a blog feed`) is an EXISTING commented-out sentence.
   Uncomment it, that is, replace the leading `// ` so it becomes a visible
   sentence saying that inside a `.marrow.typ`, `rheo-metadata-all()` returns
   every page's metadata at once; it already links `#link(<marrow>)[...]`, so
   keep that link. Do not write a new sentence unless the existing one is
   wrong against the facts above.

8. Also in `pages/rheo-context.typ` (operator decision, 2026-12-10): the
   `synthesized` bullet links its `` `[spine] auto_index` `` text to the top
   of the Spines page, `#link(<spines>)`, because the section anchor did not
   exist when it was written. It does now: `pages/spines.typ` has
   ``== `[spine] auto_index` <spine-auto-index>``. Find the bullet with
   `rg -n 'synthesized. --- a .bool.' pages/rheo-context.typ` (one hit) and
   change that one link target from `<spines>` to `<spine-auto-index>`. Leave
   every other `<spines>` link alone.

## NON-GOALS

- Do NOT edit anything outside `site/`.
- Do NOT add the migration note for the retired keys to this page. The Migrate
  page (`pages/migrate.typ`) carries every migration in one table and a
  separate bird adds this row there.
- Do NOT document `dot_marrow_is_epilogue` in order to say it is retired. It
  was never documented here, so introducing it just to retire it teaches a
  reader a key they never knew.
- Do NOT add any `[marrow]` key beyond `file` and `position`.
- Do NOT document the reserved `.rheo/` output prefix here. It already lives on
  the Head control page (`pages/head-control.typ:27-35`) and duplicating it
  would split the reference.
- Do NOT touch the existing text of `== Reading across the spine` (`:38-58`).
  The only change near it is step 6, which ADDS a new `==` section after its
  last paragraph.
- Do NOT edit the `rheo-context.typ` field table (the `#table(...)` of fields);
  the bird "Add synthesized to the context table" owns it and lands first. Step
  7 touches only the commented-out sentence further down the page.
- Do not leave the scratch project from step 5 inside this repo.
- Do NOT add a new page or edit `pages/index.typ`. Everything here fits the
  existing Marrow page, so the `site-nav` array needs no entry.
- Do NOT run `build.sh`.

## VERIFY, all five

1. The compile command above exits 0 with no error and no new warning.
2. `rg -n 'marrow' pages/marrow.typ` shows a `[marrow]` table with `file` and
   `position`, and `rg -n '^marrow = ' pages/marrow.typ` returns no hits -- the
   retired top-level form is gone.
3. `rg -n 'prologue|epilogue|outrank' pages/marrow.typ` shows both filenames
   and the outranking rule.
4. `rg -n 'rheo-metadata-all' pages/marrow.typ pages/rheo-context.typ` prints at
   least one hit in each file, and `rg -n '^// In addition' pages/rheo-context.typ`
   prints nothing.
5. Open `site/build/html/marrow.html` and confirm the positions section renders
   between the crafting section and "Reading across the spine", with its
   ```toml block formatted like the page's existing ones, and that the
   "Reading every page's metadata" section renders last.
