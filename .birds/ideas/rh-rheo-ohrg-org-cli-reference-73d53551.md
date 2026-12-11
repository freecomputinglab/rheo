---
id: rh-rheo-ohrg-org-cli-reference-73d53551
short-id: 73d
title: 'rheo.ohrg.org: CLI reference'
created-at: 2026-12-11T11:28:17+01:00
priority: 2
labels:
- docs-0-7-0-cli
deps:
- blocked-by:rh-rheo-ohrg-org-project-sys-inputs-dc132714
closed: true
closed-at: 2026-12-11T11:43:50+01:00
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

## Re-aimed at 0.7.0 (2026-12-11, overrides the text below)

The spec below documents 0.6.4 and says to leave out `--timings`, `--iterations`, `--events` and `--trigger`
as unreleased. They ship in 0.7.0: document them, plus `rheo lsp` / `rheo lsp root` and `rheo watch --lsp`
(one row each, linking `#link(<lsp>)` if `site/pages/lsp.typ` exists). The truth is
`cargo run -q --manifest-path ../Cargo.toml -- <command> --help` on main. Hide nothing `--help` hides
(check for `hide = true` in `crates/cli/src/lib.rs`, and leave hidden flags out).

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