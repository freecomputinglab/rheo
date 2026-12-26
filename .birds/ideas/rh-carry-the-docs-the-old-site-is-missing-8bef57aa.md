---
id: rh-carry-the-docs-the-old-site-is-missing-8bef57aa
short-id: 8b
title: Carry the docs the old site is missing into the bower book
created-at: 2026-12-10T19:00:56+01:00
priority: 3
labels:
- docs-bower
- parked
deps:
- blocked-by:rh-rebuild-rheo-ohrg-org-as-a-bower-book-9de842a7
closed: false
---
Parked: blocked by "Rebuild rheo.ohrg.org as a bower book" (which is parked until bower 0.1.0).

## Goal

The ledger of documentation the old rheo.ohrg.org does NOT carry, kept so the bower book can carry it.
The operator decided (2026-12-10) not to update the old site any more; every pending docs change lives here
instead. When the port has landed, write each item below into the book's twigs.

## Operator decisions

- 2026-12-11 (overrides the 2026-12-10 note in Goal): the old `site/` IS updated for 0.7.0, and the bower
  book comes after the release. Items 2-5 were split back out as site birds ("rheo.ohrg.org: fix the
  migrate page", "... project sys.inputs", "... CLI reference", "... dev-server morph"), and item 6 is
  "rheo.ohrg.org: document rheo lsp" plus "rheo.ohrg.org: 0.7.0 facts". Whatever of those has landed on
  `site/` by the port is carried by the port like item 1; this ledger keeps only what has not.

- Consolidated from the old site's docs birds on 2026-12-10. Their full text is kept below, verbatim, as
  the spec for each item: the facts and source references in them still hold, but their paths and steps
  target the OLD site and must be re-aimed at the book's twigs.
- Facts must hold for the rheo version the book documents. Check them against that release's tag
  (`jj file show -r v<version> <path>`), not the working tree.

## Items

1. (Landed on the old site, 2026-12-10: the port carries them.) Package namespaces page and `packages.typ`
   wording; the marrow `[marrow]` table, positions and metadata helpers. One leftover: the commented-out line
   in `site/pages/marrow.typ` beginning ``A `#show` rule written inside marrow only affects content
   declared *after* it`` is stale since prologues exist; drop it in the port.
2. Fix the migrate page: rheo-target example and 0.6.3 marrow row (full text below).
3. Document project sys.inputs (full text below).
4. Add a CLI reference page (full text below).
5. Document dev-server morph and js_rehydrate (full text below).
6. Everything in `changelog.md` under `# Unreleased` that ships in 0.7.0 and later (ligaments,
   `[watch]`, `rheo-spine`, `image_assets`, `--timings`, `--iterations`, `--events`, `--trigger`, a
   `packages = [...]` list inside `[packages.<ns>]`, `rheo lsp`, ...). Re-read the section when flying.
7. Install and source links pointing at Tangled and releases.ohrg.org, if the bird
   "rheo.ohrg.org: Tangled links and download" did not land on the old site.

## Absorbed birds (verbatim)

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

### Document project sys.inputs

(was bird `rheo.ohrg.org-document-project-sys-inputs-0fff6b4a`; its paths are the OLD site's, under `site/`)

Touches: site/pages/inputs.typ, site/pages/index.typ, site/rheo.toml

Since 0.6.0 a project can pass its own values into Typst's `sys.inputs` from
`rheo.toml` or the command line. It is the only way to parameterise a rheo
build from a script, and the site never mentions it.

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

## Adding a page to this site

A new page needs THREE edits, not one (the repo's own `CLAUDE.md` mentions
only the first two and is out of date about the third):

1. The file `pages/<name>.typ`, opening with the two-line header using
   `current: "<name>"`.
2. An entry in `site-nav` in `pages/index.typ`, of the shape
   `(id: "<name>", title: "<Title>", url: "./<name>.html"),` inside the
   section named below.
3. A `"<name>.typ",` line in the `[pdf.spine] include` list in `rheo.toml`,
   at the position named below, so the PDF manual (which is ordered by that
   list and drops anything it does not name) includes it.

For this page: `<name>` is `inputs`, title "Inputs". The `site-nav` entry goes
in the `"Core"` section directly after the `(id: "rheo-context", ...)` entry
(anchor: `rg -n '\(id: "rheo-context"' pages`). The `rheo.toml` line goes
directly after `"rheo-context.typ",` (anchor: `rg -n '"rheo-context.typ",' rheo.toml`).

## The facts (from rheo's `docs/contract.md`, "Project-supplied `sys.inputs`")

- Two sources, lowest precedence first: an `[inputs]` table in `rheo.toml`
  (the declared baseline), and a repeatable `--input KEY=VALUE` flag on
  `rheo compile` and `rheo watch`, which overrides the table key by key (keys
  the flag does not set keep their table value). The flag splits on the first
  `=` only, so a value may contain `=`.
- Values are always strings. A non-string value in `[inputs]` is a config
  error; there is no coercion.
- Read them in Typst with `sys.inputs.at("key", default: ...)`. An unset key
  is absent from the dictionary — there is no empty-string stand-in.
- `sys.inputs` reads need no `#context`, so a template can decide whether to
  emit something at all, rather than emit it and hide it.
- The key namespace is flat and shared with every package. In 0.6.4 the one reserved
  name, rejected from both sources, is `rheo-context`; the next release reserves
  more `rheo-` keys, so tell readers not to start their own keys with `rheo-`
  (do not name the unreleased keys). A package reading a key should prefix it with its own name, e.g.
  `rookery-exclude`.
- Pairs with `--config other.toml` to keep whole input sets per build variant
  (e.g. a public and a private build from one source tree).

Examples to use:

```toml
[inputs]
rookery-exclude = "private"
```

```sh
rheo compile . --input rookery-include=private
```

```typ
#if sys.inputs.at("draft", default: "false") == "true" [ DRAFT ]
```

## Steps

1. Create `pages/inputs.typ` with the header, a `= Inputs` heading, a short
   intro (why: Typst has no environment access, so this is how a build script
   parameterises a compile), then sections for the `[inputs]` table, the
   `--input` flag and precedence, reading values in Typst, and reserved/
   prefixed keys. Link `rheo-context` with `#link(<rheo-context>)[...]`.
2. Add the `site-nav` entry and `rheo.toml` include line as described.

## Do not

- Do not edit `pages/rheo-context.typ`; other birds own it.
- Do not add any other `site-nav` entry.

## VERIFY

1. The compile command above exits 0 and `build/html/inputs.html` exists.
2. `rg -n '"inputs' pages/index.typ rheo.toml` prints one hit in each file.
3. `rg -n '\[inputs\]' pages/inputs.typ` and `rg -n -- '--input' pages/inputs.typ` each print at least one hit.

### Add a CLI reference page

(was bird `rheo.ohrg.org-add-a-cli-reference-page-4b86e30d`; its paths are the OLD site's, under `site/`)

Touches: site/pages/cli.typ, site/pages/index.typ, site/rheo.toml

The site has no reference for rheo's command line. Flags are mentioned in
passing on whichever page needed one, and several released flags appear
nowhere at all.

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

## Adding a page to this site

A new page needs THREE edits, not one (the repo's own `CLAUDE.md` mentions
only the first two and is out of date about the third):

1. The file `pages/<name>.typ`, opening with the two-line header using
   `current: "<name>"`.
2. An entry in `site-nav` in `pages/index.typ`, of the shape
   `(id: "<name>", title: "<Title>", url: "./<name>.html"),` inside the
   section named below.
3. A `"<name>.typ",` line in the `[pdf.spine] include` list in `rheo.toml`,
   at the position named below, so the PDF manual (which is ordered by that
   list and drops anything it does not name) includes it.

For this page: `<name>` is `cli`, title "Command line". The `site-nav` entry
goes in the `"Core"` section directly after the `(id: "rheotoml", ...)` entry
(anchor: `rg -n '\(id: "rheotoml"' pages`). The `rheo.toml` line goes directly
after `"rheotoml.typ",` (anchor: `rg -n '"rheotoml.typ",' rheo.toml`).

## The facts: rheo 0.6.4's commands and flags, exactly

Global, on every command: `-q`/`--quiet` (errors only), `-v`/`--verbose`
(debug output), `-h`/`--help`, `-V`/`--version`.

`rheo compile <path>` — `<path>` is a project directory OR a single `.typ`
file. Flags:
- `--config <PATH>` — a `rheo.toml` somewhere other than the project root
- `--build-dir <DIR>` — overrides `build_dir`; resolved against the current directory
- `--font-dir <DIR>` — extra font directory, repeatable, appended to `font_dirs`/the `fonts/` autoscan
- `--input <KEY=VALUE>` — set a `sys.inputs` key, repeatable, values always strings
- `--html`, `--pdf`, `--epub` — build only these formats (combinable)
- `--emit-bundle-source` — debugging aid: writes the Typst source rheo
  synthesizes for each format to `<build_dir>/<format>/.rheo-bundle.typ`. It
  is an output to read, never an input.
- `--metadata-two-pass` — compiles a second time, only when needed, so that a
  `#set document(title: ...)` written inside a bounded code block is visible to
  other pages' `metadata-of` reads and `@handle` references. Slower.

`rheo watch <path>` — all of `compile`'s flags, plus `--open` (opens the
output; HTML opens in the browser with live reload). Serves HTML at
`http://localhost:3000`.

`rheo clean [path]` — deletes the build directory (path defaults to `.`).
Flags: `--config`, `--build-dir`, and `--packages` (also deletes cached
repository checkouts for the project's `[packages]` namespaces; do not run it
during a build).

`rheo init <path>` — scaffolds a new project (has its own page, `init`).

`rheo migrate <path>` — dry run by default; `--apply` writes the changes
(has its own page, `migrate`). Marked experimental in `--help`.

Single-file compile, observed on a scratch file: `rheo compile one.typ` in a
directory holding only `one.typ` writes `build/html/one.html` (plus the
default stylesheet), `build/pdf/one.pdf` and `build/epub/one.epub`, with
`build/` created beside the file.

If the worker wants to re-check any of this, run
`cargo run -q --manifest-path ../Cargo.toml -- <command> --help`
— but note that binary is AHEAD of 0.6.4 and will also list `--timings`,
`--iterations`, `--events` and `--trigger`. Those four are unreleased: leave
them out.

## Steps

1. Create `pages/cli.typ` with the header, a `= Command line` heading, a
   one-paragraph intro (CLI flags beat `rheo.toml`, which beats defaults), then
   one `==` section per command in the order compile, watch, clean, init,
   migrate, and a short `== Global flags` section. Use a `#table(columns:
   (auto, 1fr), ...)` per command for flags, matching the table style in
   `pages/rheo-context.typ`. Link out rather than repeat: `#link(<inputs>)`
   for `--input` ONLY IF `pages/inputs.typ` exists in the tree (it is added by
   the bird `Document project sys.inputs`, which should have landed first);
   `#link(<package-namespaces>)` for `--packages` likewise; `#link(<init>)`,
   `#link(<migrate>)`, `#link(<build-dir>)`, `#link(<rheotoml>)`.
2. Add the `site-nav` entry and `rheo.toml` include line as described.

## Do not

- Do not list `--timings`, `--iterations`, `--events` or `--trigger`.
- Do not edit any existing page's prose to point at the new page.

## VERIFY

1. The compile command above exits 0 and `build/html/cli.html` exists.
2. `rg -n '"cli' pages/index.typ rheo.toml` prints one hit in each file.
3. `rg -n 'emit-bundle-source|metadata-two-pass|--packages|--apply' pages/cli.typ` prints a hit for each of the four.
4. `rg -n 'timings|iterations|--events|--trigger' pages/cli.typ` prints nothing.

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

## Since filing (2026-12-26)

The old site has since gained `site/pages/cli.typ`, `inputs.typ`, `lsp.typ` and `package-namespaces.typ`, and "Documents rheo lsp and rheo watch --lsp on rheo.ohrg.org" landed. By this bird's own rule, what is now on the old site is carried by the port (bird 9d), not this ledger: before porting, re-check items 2-6 against `site/pages/{migrate,inputs,cli,lsp}.typ` and drop the ones already there.
