---
id: rheo.ohrg.org-document-rheo-page-links-c53f7545
short-id: c5
title: Document rheo-page links
priority: 3
labels:
- doc-rheo-page-links
deps: []
closed: true
closed-at: 2026-12-10T18:56:54+01:00
---
Touches: site/pages/relative-linking.typ

The Relative linking page has nothing on `rheo-page:` links, which are the
only way to link to a page created from marrow. Its account of a label that
shares a handle's name also predates 0.6.0's change to which one wins.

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

## The facts (rheo `changelog.md`, section `# 0.6.0`)

**`rheo-page:` links.** A page minted from a `.marrow.typ` (with Typst's
`document(...)`) has no Typst label, and Typst attaches labels syntactically,
so `#link(label("ideas:" + slug))` fails with "label does not exist" before
rheo can do anything. Instead write the destination as a string with the
reserved `rheo-page:` scheme:

```typ
#link("rheo-page:ideas:my-note")[My note]
```

rheo rewrites it to the right relative href for whichever page the link ends
up on, exactly as it does for `#link(<handle>)`. Because the rewrite happens
per page, one piece of content reused on pages at different depths still gets
correct links everywhere. There is NO existence check: a `rheo-page:` link to
a page nothing mints silently produces a dead link. A package using it should
declare `[tool.rheo] min_version = "0.6.0"` in its `typst.toml`, because an
older rheo passes the string through and the page ships a literal
`href="rheo-page:..."`. Applies to HTML and EPUB (per-page formats); marrow
does not run for the combined PDF, so there is nothing to link to there.

**Handle beats label.** Since 0.6.0, in HTML and EPUB a link to a label that
names a page's handle always goes to that page, even if some element
elsewhere in the project carries a label with the same name. Previously
whichever came first in the bundle won, which silently produced broken links.
If you want a label of your own with that name, rename it. (The
canonical-skip rule the page already describes — a user label equal to the
handle stops rheo injecting its own, and the `<handle.typ>` escape form still
works — is unchanged.) Do not claim anything about PDF here; it was not
verified.

## Steps

1. Under `== Escape form` (anchor: `rg -n '== Escape form' pages`, one hit,
   line 31) the code block ends with the comment `// resolves to the user
   label` on the `#link(<chapters:intro>)` line. Change that comment to say
   the link goes to `chapters/intro`'s page. Then add a short paragraph after
   the block stating the handle-beats-label rule above.
2. Add a new section `== Linking to pages made in marrow`, placed directly
   BEFORE `== Migrating from older Rheo versions` (anchor:
   `rg -n '== Migrating from older Rheo versions' pages`, line 56), covering
   the `rheo-page:` facts and the example above. Link the word marrow with
   `#link(<marrow>)[marrow]`.

## Do not

- Do not rewrite the `== Handle assignment` section or the migration section.
- Do not edit `pages/marrow.typ`.

## VERIFY

1. `rg -n 'rheo-page:' pages/relative-linking.typ` prints at least two hits.
2. `rg -n 'min_version' pages/relative-linking.typ` prints at least one hit.
3. `rg -n 'resolves to the user label' pages` prints nothing.
4. The compile command above exits 0.