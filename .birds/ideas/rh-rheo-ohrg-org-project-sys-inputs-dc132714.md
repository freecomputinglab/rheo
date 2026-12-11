---
id: rh-rheo-ohrg-org-project-sys-inputs-dc132714
short-id: dc
title: 'rheo.ohrg.org: project sys.inputs'
created-at: 2026-12-11T11:28:17+01:00
priority: 2
labels:
- docs-0-7-0-inputs
deps:
- blocked-by:rh-rheo-ohrg-org-document-rheo-lsp-314ffa11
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