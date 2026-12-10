---
id: rh-teach-the-rheo-author-skill-rheo-0-7-0-d786e634
short-id: d78
title: Teach the rheo-author skill rheo 0.7.0
created-at: 2026-12-10T13:06:28+01:00
priority: 3
labels:
- release-0-7-0
deps:
- blocked-by:rh-catch-the-rheo-author-skill-up-to-rheo-c607f329
closed: true
closed-at: 2026-12-10T19:14:36+01:00
---
Touches: skills/rheo-author/SKILL.md

Repo: rheo (this repo). The only file to edit is `skills/rheo-author/SKILL.md`. **Run every command below from
`skills/rheo-author/`**, so the anchors' bare `SKILL.md` resolves; `changelog.md`, `CLAUDE.md`, `docs/` and
`crates/` are at the **repo root** (`../../` from there).

Part of the rheo **0.7.0** release (label `release-0-7-0`), the first release cut from Tangled. Lands after
"Catch the rheo-author skill up to rheo 0.6.4", which leaves the skill describing 0.6.4.

## Goal

The skill teaches an agent what changed for authors and package authors in rheo 0.7.0: the `rheo lsp` editor
server, the `rheo-spine` input, ligaments, `[watch] narrow`/`cache_size`, HTML image files and the combined
PDF's file name. An agent using the skill against 0.7.0 must not be told anything 0.7.0 contradicts.

**Source of truth** (read these, do not guess behaviour), all at the repo root:
- `changelog.md`: the section above `# 0.6.4` (`rg -n '^# ' changelog.md`). It is headed `# Unreleased` until
  the release renames it `# 0.7.0`; it is the 0.7.0 changelog either way. **Every `##` entry in it is in scope**;
  if it has entries this bird does not list, document those too in the same register, and name them in the bank message.
- `docs/contract.md`: the "Ligaments" section and the "`[watch] narrow`" section (`rg -n -i 'ligament|narrow' docs/contract.md`),
  and the `rheo-spine` fallback helper (`rg -n 'rheo-spine' docs/contract.md`).
- `rheo lsp`: `crates/cli/src/lib.rs`, `fn build_lsp_command` and the `--lsp` flag on watch
  (`rg -n 'running rheo lsp' crates/cli/src/lib.rs`); `editors/nvim/README.md`; and `CLAUDE.md`'s note on
  detecting a rheo build (`rg -n 'Detect with' CLAUDE.md`).

Match the skill's register: short imperative bullets, a TOML or Typst example where a key is introduced,
gotchas called out. Do not restructure existing sections.

## Steps

Anchors are run from `skills/rheo-author/`. Line numbers move; search, do not count.

1. **`## CLI`** (`rg -n '^## CLI' SKILL.md`):
   - Add `rheo lsp`: a language server on stdio that proxies `tinymist` (which must be on `PATH`), so an editor
     sees rheo's injected context (`rheo-context()`, prelude bindings, cross-file labels) instead of a wall of
     unknown-variable errors. It starts only inside a project with a `rheo.toml`, found upward from the file.
     Use it **instead of** attaching tinymist to the same buffers. `rheo lsp root [path]` prints the project root.
     A Neovim plugin lives in `editors/nvim` of the rheo repo.
   - Add `rheo watch --lsp`: also writes check results for a running `rheo lsp` to follow.
2. **`## rheo.toml`** (`rg -n '^## rheo.toml' SKILL.md`):
   - Change the project's `version = "0.6.4"` (bird A set it; `rg -n 'version = "0.6.4"' SKILL.md`, the one in
     this section only) to the release's version: `[workspace.package] version` in the root `Cargo.toml`
     (`rg -n '^version' ../../Cargo.toml`). If that still says `0.6.4`, write `0.7.0`.
   - Add a `[watch]` table: `narrow = false | true | "auto"` and `cache_size = <n>` (default 10; `0` clears the
     memo cache every rebuild, trading speed for memory). Give `narrow` its warning in bold: only safe once every
     package the project uses reads cross-vertebra data through ligaments; otherwise a page silently loses
     cross-vertebra content. Say what `"auto"` does, from the changelog.
   - Add `[html] image_assets` (default `true`): see step 5.
3. **`### rheo-context()`** (`rg -n '^### .rheo-context' SKILL.md`):
   - `rheo-context()` still carries `spine` and `spine-flat`; project code needs no change. But **package** code
     that reads `sys.inputs.rheo-context.spine`/`.spine-flat` directly must read `sys.inputs.rheo-spine` first
     (`.get("spine")`/`.get("spine-flat")`) and fall back to `rheo-context` on an older rheo. Show the
     helper from `docs/contract.md`.
   - The "**Detecting a rheo build.**" paragraph (`rg -n 'Detecting a rheo build' SKILL.md`) detects with
     `sys.inputs.rheo-context`. Change it to `"rheo-version" in sys.inputs`: a top-level string rheo seeds in
     every world, including `rheo lsp`, which omits `rheo-context` (per `CLAUDE.md`). Check the other mention in
     `## Marrow`'s gotchas (`rg -n 'sys.inputs.rheo-context' SKILL.md`) and fix it only if it says the same thing.
   - List the reserved input keys, rejected in `[inputs]` and `--input`: `rheo-context`, `rheo-spine`, `rheo-ligaments`.
4. **Ligaments**: add a `### Ligaments` subsection at the end of `## Bundle-output primitives`
   (`rg -n '^## Bundle-output primitives' SKILL.md`), from the changelog and the contract's "Ligaments" section:
   - what they are: per-vertebra keys a page attaches (with a value) and binds to, harvested by rheo after every
     compile and never interpreted by it;
   - project code: `rheo-ligament-attach(key, value)`, `rheo-ligament-bind(key)`, `rheo-ligament-get(key)`
     (returns `none` when nothing was fed, else an array of `(page, value)`);
   - package code: `#metadata((page:, key:, value:)) <rheo-ligament:attach>` and
     `#metadata((page:, key:)) <rheo-ligament:bind>`, and reading `sys.inputs.at("rheo-ligaments", default: none)`
     through `.get(key)` (an opaque value, not a dictionary: `.at("attaches")` no longer works);
   - gotchas: the `rheo-ligament:` label prefix is reserved (a hard error in a vertebra's own source, like
     `rheo-meta:`); in a narrowed round the feed includes the compiling page's own stale entries, which a package must drop;
   - `rheo-metadata(handle)` now falls back to a `rheo-meta:<handle>` ligament when the live beacon is missing.
5. **`## Assets`** (`rg -n '^## Assets' SKILL.md`): HTML output now publishes project images as files, linked
   relative to each page, instead of inlining base64; PDF images, package images and images made from bytes stay
   inlined; `[html] image_assets = false` restores full inlining.
6. **Combined PDF file name**: where the skill talks about the combined PDF or `[pdf.spine] title`
   (`rg -n -e 'pdf.spine' -e 'Combined PDF' SKILL.md`), add that the file is named after the spine title
   (`[pdf.spine] title`, else `[spine] title`; `/` and `\` become `-`), and after the project only when no title is set.

## Must stay as they are

- `min_version = "0.6.0"`, "Requires rheo >= 0.6.0" and "### Removed in 0.6.0": floors and history.
- Every package version (`@rheo/rookery:0.5.0` and so on).

## Not this bird

- Edit nothing outside `skills/rheo-author/SKILL.md`: not `changelog.md`, `docs/`, the site or any crate.
- Do not document internals with no author-visible effect (cache keys, timing numbers beyond one illustrative figure).
- Do not invent keys or behaviour: if a source contradicts this bird, follow the source and say so in the bank message.

## Verify

Run from `skills/rheo-author/`:

1. `rg -n -e 'rheo lsp' -e '--lsp' -e 'lsp root' SKILL.md` hits each pattern.
2. `rg -n -e '\[watch\]' -e 'narrow' -e 'cache_size' -e 'image_assets' SKILL.md` hits each pattern.
3. `rg -n -e 'rheo-spine' -e 'rheo-ligament-attach' -e 'rheo-ligament-get' -e 'rheo-ligament:attach' SKILL.md` hits each pattern.
4. `rg -n 'version = "0.6.4"' SKILL.md` prints nothing, and `rg -n 'min_version = "0.6.0"' SKILL.md` still hits.
5. `rg -n '"rheo-version" in sys.inputs' SKILL.md` hits.