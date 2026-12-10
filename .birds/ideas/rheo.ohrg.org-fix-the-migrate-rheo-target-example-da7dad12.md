---
id: rheo.ohrg.org-fix-the-migrate-rheo-target-example-da7dad12
short-id: da
title: Fix the migrate rheo-target example
priority: 3
labels:
- fix-migrate-target-example
deps: []
closed: false
---
Filed in the old rheo.ohrg.org repo; its paths are now under `site/` in rheo.

Touches: pages/migrate.typ

The Migrate page's `< 0.5.0` row shows identical "before" and "after" code,
and leaves out one of the three rewrites `rheo migrate` actually runs for
that version.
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

## The facts, checked against rheo's source

`MIGRATIONS` in `/home/lox/code/_fcl/rheo/crates/cli/src/migrate.rs` gates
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

## Do not

- Do not add a `< 0.6.3` row or touch marrow; a separate bird (`Add the 0.6.3
  marrow migration row`) does that after this one lands.
- Do not change the `< 0.4.0`, `< 0.5.1` or `< 0.6.0` rows.

## VERIFY

1. `rg -n 'sys.inputs.rheo-target' pages/migrate.typ` prints at least one hit.
2. `rg -n 'merge' pages/migrate.typ` prints at least one hit.
3. The compile command above exits 0.