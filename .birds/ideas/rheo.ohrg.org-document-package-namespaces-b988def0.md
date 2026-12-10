---
id: rheo.ohrg.org-document-package-namespaces-b988def0
short-id: b9
title: Document package namespaces
priority: 4
labels:
- doc-package-namespaces
deps: []
closed: true
closed-at: 2026-12-10T19:13:24+01:00
---
Touches: site/pages/package-namespaces.typ, site/pages/packages.typ, site/pages/index.typ, site/rheo.toml

`[packages.<namespace>]` — rheo's way to say where a package namespace is
fetched from (a releases host, a git repository at a ref, or a directory on
disk) — shipped across 0.6.1–0.6.4 and is documented nowhere on the site.
The Packages page also still describes package resolution as it worked before.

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

For this page: `<name>` is `package-namespaces`, title "Namespaces". The
`site-nav` entry goes in the `"Packages"` section directly after the
`(id: "packages", ...)` entry (anchor: `rg -n '\(id: "packages"' pages`).
The `rheo.toml` line goes directly after `"packages.typ",` (anchor:
`rg -n '"packages.typ",' rheo.toml`).

## The facts (released behaviour as of rheo 0.6.4)

- With no `[packages]` table, `@rheo/...` imports resolve from rheo's built-in
  releases host (the GitHub releases of `freecomputinglab/rheo-packages`) and
  every other namespace resolves from Typst Universe as usual.
- `[packages.<namespace>]` overrides that for one namespace. Set EXACTLY ONE
  of `releases`, `repo` or `path`; switching between them is an explicit edit,
  not a precedence rule. The namespace key must be a valid Typst identifier,
  since it appears in imports as `@<namespace>/name:1.0.0`.
- `releases = "<owner>/<repo>"` (a shorthand, detected by having no URL
  scheme) expands to that GitHub repo's release downloads; or give a full URL
  template containing both `{name}` and `{version}` for any other forge. Each
  package is a release asset `<name>-<version>.tar.gz` under the tag
  `<name>-<version>`. Since 0.6.4 a configured releases namespace caches its
  downloads under `rheo/releases` in the user cache directory, keyed by host,
  not in Typst's shared package cache — so a copy placed by hand in the Typst
  cache no longer shadows it (use `path` for that).
- `repo = "<url>"` takes any URL `git` accepts (https, ssh, a local path).
  Select the ref with `branch` (default `main`), `tag` or `rev`; if more than
  one is set the precedence is `rev`, then `tag`, then `branch`, and rheo
  warns about the losers. `subdir` (default empty) is a path prefix inside the
  repository, so `@<ns>/<name>:<version>` lives at
  `<subdir>/<name>/<version>/`. Checkouts are cached under the user cache
  directory.
- `path = "../pkgs"` points at a directory holding `<name>/<version>/`
  package trees, read in place: no git, no cache, so an edit to a package
  shows up on the very next build, and `rheo watch` watches that directory too.
  A relative `path` resolves against `rheo.toml`'s own directory. `branch`/
  `tag`/`rev` are not allowed with it; `subdir` still applies. It is
  machine-local: flip it on your own checkout and flip it back before
  committing, since rheo has no local-override config file.
- `rheo clean <path> --packages` also deletes the cached repository checkouts
  for the project's `[packages]` namespaces. Do not run it during a build.

Example block to use on the page (taken from rheo's own docs):

```toml
[packages.rookery]
releases = "freecomputinglab/rookery"

[packages.rheo]
repo = "https://github.com/freecomputinglab/rheo-packages"
branch = "dev"

[packages.demo]
path = "../pkgs"
```

## Steps

1. Create `pages/package-namespaces.typ` with the header, a `= Namespaces`
   heading, a short intro (the default behaviour above), then one `==`
   section each for `releases`, `repo` and `path`, then a `== Clearing the
   cache` section for `rheo clean --packages`. Use the example block above
   (split per section if clearer).
2. Add the `site-nav` entry and the `rheo.toml` include line as described.
3. In `pages/packages.typ`, the sentence found by
   `rg -n 'prewarm the `@rheo` namespace' pages` (one hit, line 17) is out of
   date. Replace it with: `@rheo` packages are fetched from rheo's own
   releases on first use, and any namespace's source can be changed with
   `[packages.<namespace>]` — linking with `#link(<package-namespaces>)[...]`.
   The sentence currently links the words "existing packages" to the GitHub
   `rheo-packages` repository. Operator decision: keep that link, but point it
   at `https://tangled.org/fcl.ohrg.org/rheo/tree/main/packages` (the `@rheo`
   packages now live in the rheo repository's `packages/` directory).
4. In the same file, the sentence found by
   `rg -n 'local Typst package cache' pages` (line 55) says package asset paths
   resolve "against the package's location in the local Typst package cache".
   Change it to "against the package's own root, wherever it was resolved
   from" (it may be a releases cache, a git checkout or a `path` directory).

## Do not

- Do NOT document a `packages = [...]` list inside `[packages.<ns>]`. It
  exists in the sibling checkout but is unreleased.
- Do not touch `css_stylesheet(s)`, `auto_detect_packages` or the tooltip
  links in `packages.typ` — another bird (`Fix wrong HTML asset keys`) owns
  those and may fly at the same time, so keep your `packages.typ` edits to
  the two sentences named in steps 3 and 4.
- Do not add any other `site-nav` entry.

## VERIFY

1. The compile command above exits 0 and `build/html/package-namespaces.html` exists.
2. `rg -n 'package-namespaces' pages/index.typ rheo.toml` prints one hit in each file.
3. `rg -n 'prewarm' pages/packages.typ` prints nothing.
4. `rg -n 'releases|repo|path|--packages' pages/package-namespaces.typ` prints hits for each of the four words.