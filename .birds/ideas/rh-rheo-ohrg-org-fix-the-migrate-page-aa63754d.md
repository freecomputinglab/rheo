---
id: rh-rheo-ohrg-org-fix-the-migrate-page-aa63754d
short-id: aa
title: 'rheo.ohrg.org: fix the migrate page'
created-at: 2026-12-11T11:28:17+01:00
priority: 3
labels:
- docs-0-7-0-migrate
deps: []
closed: true
closed-at: 2026-12-11T11:38:46+01:00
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

### Fix the migrate page: rheo-target example and 0.6.3 marrow row

(was bird `rheo.ohrg.org-fix-the-migrate-rheo-target-example-da7dad12`; its paths are the OLD site's, under `site/`)

Touches: site/pages/migrate.typ

The Migrate page's `< 0.5.0` row shows identical "before" and "after" code,
and leaves out one of the three rewrites `rheo migrate` actually runs for
that version. It also has no row for the two `rheo.toml` keys that rheo 0.6.3
retired in favour of a `[marrow]` table. This bird fixes both, in
`site/pages/migrate.typ` only. It waits on the bird "Document the marrow table,
positions and metadata helpers", so the Marrow page it links to describes the
`[marrow]` table by the time this row points at it.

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

`MIGRATIONS` in `crates/cli/src/migrate.rs` gates
three migrations on `since: "0.5.0"`:

- **Target references:** `sys.inputs.rheo-target` (and the
  `sys.inputs.at("rheo-target", default: ...)` form) is rewritten to
  `sys.inputs.rheo-context.target` (resp.
  `sys.inputs.rheo-context.at("target", default: ...)`), and the old
  `rheo-target()` helper to Typst's `target()`.
- **Spine config:** a `[spine] vertebrae` list becomes `[spine] exclude`.
- **Retired spine keys:** retired `[spine]` keys that have no replacement are
  dropped — today that is `merge` (PDF has combined by default since then;
  HTML and EPUB are always per-page).

The page as it stands: `pages/migrate.typ` is 84 lines. Its core is a
`#table(columns: (auto, 1fr), ...)` (anchor: `rg -n 'table.header' pages/migrate.typ`,
one hit, line 28). Each migration is one row: a version cell, then a cell of
bullets. The rows, in order: `< 0.4.0` (link syntax), `< 0.5.0` (output-format
rewrite, spine-config rewrite naming the retired `vertebrae` filter),
`< 0.5.1` (the `rheo-context` binding shim), `< 0.6.0` (feed removal, reported
rather than rewritten), and "any outdated version" (the version bump). Below
the table is `== Removals in 0.6.0` (anchor: `rg -n 'Removals in 0.6.0' pages`).
The `< 0.5.0` row is the best representative unit to copy: a multi-bullet row
covering unrelated rewrites under one version.

**The 0.6.3 marrow keys (for steps 3 to 6).** Two `rheo.toml` keys were
replaced by a `[marrow]` table in rheo 0.6.3, and `rheo migrate` rewrites both
(`migrate_marrow_table` in `crates/cli/src/migrate.rs`, `since: "0.6.3"`):

- the top-level `marrow = "somefile.typ"` (a marrow filename override) becomes
  `[marrow] file = "somefile.typ"`;
- the boolean `dot_marrow_is_epilogue` becomes `[marrow] position`, taking the
  string `"epilogue"` (the default) or `"prologue"`.

The mapping on the boolean is the part a reader will get backwards, so state
it explicitly: `dot_marrow_is_epilogue = false` means the bare `.marrow.typ`
is a PROLOGUE, so it migrates to `position = "prologue"`; `true` (or the key
absent) migrates to `position = "epilogue"`.

Do NOT mention the older retired key `marrow_prologue`. Checked at filing:
`rg marrow_prologue crates/cli/src/migrate.rs` finds nothing, so `migrate` does
not rewrite it (it only produces a retired-key warning from
`crates/core/src/config/retired.rs`), and the row must not promise a rewrite.

Both retired keys warn rather than fail when left in place: a retired key
produces a build warning naming its replacement, so an unmigrated project still
builds. That is worth one sentence, because it tells a reader the upgrade is
not urgent.

## Steps

1. Find the row with `rg -n '\[`< 0.5.0`\]' pages/migrate.typ` (one hit at
   filing, line 40). Its first bullet ("*Output format:*") has a `typ` code
   block whose `// before` line is wrong: it shows
   `sys.inputs.rheo-context.target`, the same as `// after`. Make the before
   line read the removed key, e.g.
   `#if "rheo-target" in sys.inputs { sys.inputs.rheo-target }`, and the after
   line
   `#if "rheo-context" in sys.inputs and "target" in sys.inputs.rheo-context { sys.inputs.rheo-context.target }`.
2. In the same row, after the "*Spine config:*" bullet, add a third bullet,
   "*Retired spine keys:*", saying `migrate` removes `[spine] merge` (and any
   other retired `[spine]` key with no replacement) because PDF combines its
   spine by default and HTML/EPUB are always one page per file.
3. Add a `< 0.6.3` row to the table, after the `< 0.6.0` row and before the
   "any outdated version" row (anchor: `rg -n 'any outdated version' pages/migrate.typ`,
   one hit, line 67). The table reads oldest-first, so the new row goes last
   among the versioned rows. Follow the shape of the `< 0.5.0` row: a version
   cell, then a cell containing a short bolded lead-in per rewrite followed by
   bullets. Cover the two key rewrites and the boolean's direction as described
   above, and state in the same row, in one sentence, that both retired keys
   warn rather than fail.
4. Check whether `== Removals in 0.6.0` needs a sibling. That section exists
   because 0.6.0 removed things that `migrate` could only report, not rewrite.
   The marrow keys are fully rewritable, so they do NOT need such a section --
   do not add one. If you find the section claims 0.6.0 is the most recent set
   of removals in a way the new row makes false, fix that sentence and nothing
   else; otherwise leave the section untouched and say so in your report.
5. Match the surrounding voice: the table cells are terse, declarative, and use
   `---` for em dashes. Read the `< 0.5.0` and `< 0.6.0` rows before writing,
   and keep the new row's density comparable rather than writing the longest
   row on the page. Cross-reference the Marrow page with the site's own
   `#link(<marrow>)` idiom if it reads naturally, but do not restate what the
   `[marrow]` table does.

## Do not

- Do not change the `< 0.4.0`, `< 0.5.1` or `< 0.6.0` rows, and do not touch
  the `vertebrae` mention in the `< 0.5.0` row.
- Do not document what the `[marrow]` table DOES; that is the Marrow page's job
  (`pages/marrow.typ`). The new row says only what `migrate` rewrites.
- Do not add rows for `[spine] auto_index` or `[spine] prelude`: both are new
  keys with no predecessor, so there is nothing to migrate.
- Do not restructure the table or change its columns.
- Do not add a new page or edit `pages/index.typ`.
- Do not edit anything outside `site/` (reading `crates/cli/src/migrate.rs` is
  fine).

## VERIFY

1. `rg -n 'sys.inputs.rheo-target' pages/migrate.typ` prints at least one hit.
2. `rg -n 'merge' pages/migrate.typ` prints at least one hit.
3. The compile command above exits 0.
4. `rg -n '0\.6\.3' pages/migrate.typ` shows the new row's version cell.
5. `rg -n 'marrow' pages/migrate.typ` shows the `[marrow]`, `file` and
   `position` names, and the direction of the boolean mapping (`false` to
   `"prologue"`). Then open `site/build/html/migrate.html` and confirm the new
   row sits between the `< 0.6.0` row and the "any outdated version" row,
   formatted like the others.