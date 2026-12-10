---
id: rheo.ohrg.org-correct-build-and-content-dir-resolution-c6bca883
short-id: c6
title: Correct build and content dir resolution
priority: 4
labels:
- fix-build-content-dir
deps: []
closed: true
closed-at: 2026-12-10T18:56:54+01:00
---
Touches: site/pages/build-dir.typ, site/pages/content-dir.typ

Both pages say the build directory is resolved relative to the content
directory. It is not, and the content-directory page also omits rheo's
implicit `content/` rule.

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

From `resolve_build_dir` and `resolve_effective_content_dir` in
`crates/core/src/build.rs`:

- `build_dir` in `rheo.toml` resolves against the **project root** (the
  directory holding `rheo.toml`), never against `content_dir`. Default:
  `<project root>/build`.
- `--build-dir` on the CLI resolves against the **current working directory**
  the command was run from.
- `content_dir` in `rheo.toml` resolves against the project root.
- With no `content_dir` set: if a directory named `content/` exists at the
  project root AND every `.typ` file in the project is inside it, rheo uses
  `content/` as the content directory automatically. Otherwise the content
  directory is the project root.
- Spine globs (`[spine] exclude`, `include`, `[[spine.section]] include`) and
  `[spine] prelude` ARE relative to the content directory — that part of the
  current text is right. `copy` globs are relative to the project root (the
  Assets page already says so).

## Steps

1. `pages/build-dir.typ`: the paragraph found by
   `rg -n 'calculated _relative to the content directory_' pages` (one hit at
   filing, line 20) and the sentence after it are wrong. Replace them with: a
   `build_dir` in `rheo.toml` is relative to the project directory, and a
   `--build-dir` flag is relative to wherever you run the command. Leave the
   tree diagram and the `= Configuration` section as they are, but under
   `== CLI flag` add one sentence saying the flag overrides `rheo.toml`.
2. `pages/content-dir.typ`: the sentence found by
   `rg -n 'operate _relative to the content directory_' pages` (one hit,
   line 11) claims `build_dir` is relative to the content directory. Rewrite it
   so it names only the spine globs and `[spine] prelude` as content-relative,
   and states that `build_dir` and `copy` stay relative to the project
   directory.
3. Same page: after the sentence found by
   `rg -n 'The default content directory is the same path' pages` (line 10),
   add the implicit rule: with no `content_dir` set, a `content/` folder at the
   project root that holds every `.typ` file in the project is picked up as the
   content directory automatically, so handles are relative to `content/`.
   Mention that `rheo init` scaffolds exactly this layout.

## Do not

- Do not move or rename either page, or touch `pages/index.typ`.
- Do not describe `copy` in detail; link to the Assets page with
  `#link(<assets>)[assets]` if you mention it.

## VERIFY

1. `rg -n 'relative to the content directory' pages/build-dir.typ` prints nothing.
2. `rg -n 'project directory' pages/build-dir.typ` prints at least one hit.
3. `rg -n 'content/' pages/content-dir.typ` prints at least one hit.
4. The compile command above exits 0.