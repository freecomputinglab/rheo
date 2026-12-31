# 0.7.3 — user-visible changes

## `rheo lsp` puts package errors on the line you wrote

An error raised inside a package (a failed `assert` in `@rookery/core`, say)
now shows on the call in your own page that led to it, preferring the page
you are editing, and names the package file it came from. Previously it went
to a nonexistent file at the project root and the editor showed nothing.
Diagnostics from packages are also named `@ns/name:version/path` everywhere,
including `rheo compile`'s output.

## Pages using `html.elem` compile under `rheo lsp`

The language server now runs tinymist with Typst's `html` and `bundle`
features, as `rheo compile` does, so a page whose prelude calls `html.elem`
is checked instead of stopping at `unknown variable: html`.

## Trace frames in a page no longer show as rheo-generated

A page that a template had already `read()` lost its source map, so every
frame inside it was reported as `<page> (rheo-generated)` at a synthesized
line. It now resolves to the page and line you wrote.

# 0.7.2 — user-visible changes

## Package directories can be flat

A `path` or `git` namespace can hold a package at `<name>/` instead of
`<name>/<version>/`, provided its `typst.toml` declares the requested version.
A versioned directory still wins when both exist, and a version mismatch is
reported in the not-found error.

# 0.7.1 — user-visible changes

## VS Code's Tinymist extension can run `rheo lsp`

Set the Tinymist extension's `tinymist.serverPath` to the `rheo` binary and it
starts `rheo lsp` in place of tinymist. The extension first checks its server
by running `<serverPath> probe`, which rheo now answers with a hidden
`rheo probe` that exits successfully.

## `rheo lsp` needs no separate tinymist

Release builds of rheo now carry tinymist, so `rheo lsp` needs nothing else
installed. A build from `cargo install` still uses the `tinymist` on `PATH`,
and `RHEO_TINYMIST=<path>` selects another.

## Project CSS loads after package CSS

Package stylesheets and scripts are now linked before the project's own, so a
project's rules win over a package's rules of equal specificity. A site that
relied on a package's rule winning may look different.

## Packages can load their scripts first with `js_first`

A package that sets `js_first = true` under `[tool.rheo.html]` in its
`typst.toml` has its scripts loaded before every other script on the page,
without `defer`. It suits a runtime that other packages' scripts read as they
load, such as `@rheo/rehydrate`.

## A package's missing asset is reported

rheo now warns when a stylesheet or script that a package declares in its
`typst.toml` does not exist, instead of leaving it out silently.

# 0.7.0 — user-visible changes

## Documents build with Typst 0.15.1

rheo now compiles documents with Typst 0.15.1, up from 0.15.0.

## `rheo lsp` runs the language server, and `rheo watch --lsp` feeds it

`rheo lsp` is a new language server for Typst projects. It runs tinymist
itself, so an editor attaches `rheo lsp` in place of tinymist, and
`rheo lsp root <path>` prints the project root containing a path. `rheo watch
--lsp` also writes check results for a running `rheo lsp` to follow. A Neovim
plugin that starts it lives in `editors/nvim`.

Every world, `rheo lsp`'s included, now carries a top-level string
`sys.inputs.rheo-version`. Detect a rheo build with `"rheo-version" in
sys.inputs`, not `"rheo-context" in sys.inputs`: `rheo lsp` can pass tinymist
only string inputs, so it omits `rheo-context`. `rheo-version` is reserved like
`rheo-context`, `rheo-spine` and `rheo-ligaments`, and is rejected in both
`[inputs]` and `--input`.

## Breaking: the spine moves from `sys.inputs.rheo-context` to `sys.inputs.rheo-spine`

`spine` and `spine-flat` are no longer on `sys.inputs.rheo-context`. They sit
on a new reserved key, `sys.inputs.rheo-spine`, read with
`.get("spine")`/`.get("spine-flat")`, so adding, removing or renaming a page no
longer invalidates every cached result in a compile: under `rheo watch`,
adding a page to a 2,400-page site drops from about 40 s to 13.5 s. The
per-file `rheo-context()` still carries both, so a reader taking
`ctx: rheo-context()` needs no change. A package reading
`sys.inputs.rheo-context.spine` or `.spine-flat` directly must read
`sys.inputs.rheo-spine` when present and fall back to `rheo-context` on an
older rheo; `docs/contract.md` has the helper. `rheo-spine` is rejected in
`[inputs]` and `--input`.

## A narrowed round feeds the whole cached ligaments

A narrowed round now feeds `sys.inputs.rheo-ligaments` the whole cached
harvest, including the entries of the pages it recompiles, instead of omitting
them. The fed value no longer depends on which pages compile, so alternating
edits between pages stop missing the compile cache. A package must drop the
compiling page's own stale fed entries itself.

## `sys.inputs.rheo-ligaments` is now an opaque value read through `.get(key)`

`sys.inputs.rheo-ligaments` is now an opaque store value, present on
every compile, so a change to one key no longer invalidates Typst work that
never read it. Packages reading `.at("attaches")` must switch to
`.get(key)`, which returns the `(page, value)` array, or `none` on a full build.

## A combined PDF is now named after its spine title

A combined PDF is now named after its spine title (`[pdf.spine] title`, else
`[spine] title`) instead of always the project directory, so `title =
"Kermode_Dissertation_C0"` builds `Kermode_Dissertation_C0.pdf`. A `/` or `\`
in the title becomes `-`. With no title set, the project name still names it.

## HTML output now publishes project images as files

HTML output now publishes project images as files and links them relative to
each page instead of inlining base64. PDF images, images from packages, and
images made from bytes are still inlined. `[html] image_assets = false`
restores full inlining.

## A package can now attach ligaments, harvested after every compile

A package can now record, per vertebra, the keys it attaches and the keys it
binds to — the **ligaments** — by emitting `#metadata((page:, key:, value:))`
under `<rheo-ligament:attach>` and `#metadata((page:, key:))` under
`<rheo-ligament:bind>`. Project code can use the `rheo-ligament-attach(key,
value)` and `rheo-ligament-bind(key)` helpers instead. rheo harvests the
ligaments after every bundle compile and never interprets what a key means;
joining one page's binds against another's attaches is left to whoever minted
the keys. The `rheo-ligament:` label prefix is newly reserved: a label on it
written in a vertebra's own source is now a hard build error, the same way
`rheo-meta:` already is. See `docs/contract.md`'s "Ligaments" section for the
full protocol.

## Ligaments can now be fed back into a compile, and rheo dogfoods them for its own metadata

A previous compile's harvested ligaments can now be fed back onto
`sys.inputs.rheo-ligaments` as a native Typst dictionary, so a cross-vertebra
read can still be answered even when the vertebra that would normally answer
it did not run this compile. Project code reads it with the new
`rheo-ligament-get(key)`, which returns `none` when no ligaments were
supplied at all, or the array of `(page, value)` pairs attached under `key`
(possibly empty) when they were. Package code reads the same value directly
off `sys.inputs.at("rheo-ligaments", default: none)`, since package code
cannot import rheo's own `rheo.typ`. rheo now dogfoods this for its own
metadata beacon: each vertebra's beacon is also attached as a
`rheo-meta:<handle>` ligament, and `rheo-metadata(handle)` falls back to it
when the live beacon query finds nothing. `rheo-ligaments` is newly reserved
alongside `rheo-context`, rejected the same way from both `rheo.toml
[inputs]` and `--input`. See `docs/contract.md`'s "Ligaments" section.

## `rheo watch` can now recompile a single vertebra instead of the whole bundle (opt-in)

Set `[watch] narrow = true` in `rheo.toml` and editing one spine vertebra
under `rheo watch` recompiles only that vertebra, plus any other vertebra
whose bound keys were invalidated by what changed — the cached ligaments
from the last compile are fed back in so cross-vertebra reads still
resolve. A changed attach propagates to its binders in further narrowed
rounds until nothing new changes (a fixpoint); a bind-only edit propagates
nothing. Any other change — a prelude, marrow, `rheo.toml`, package code, a
non-vertebra file, or the first build of a session with no cached ligaments
yet — still does a full rebuild, as does a narrowed round whose dependent
set grows past a quarter of the spine. Each rebuild logs which path it took.

**`false` by default, and only safe once every package the project uses
reads cross-vertebra data through ligaments** (`rheo-ligament-attach`/
`rheo-ligament-bind`/`rheo-ligament-get`) rather than querying the live
bundle directly — a package that does the latter would silently see only
the narrowed subset and produce a page missing cross-vertebra content. See
`docs/contract.md`'s "`[watch] narrow`" section.

`[watch] narrow = "auto"` narrows only where narrowing is likely to be
faster: an edit to a page whose attached keys other pages bind rebuilds in
full until an edit to that page has been seen to leave its attaches
unchanged, since a round with a changed ligament feed runs cold. The history
is per watch session.

## `[watch] cache_size` makes the memo cache size configurable

Set `[watch] cache_size = 0` in `rheo.toml` and `rheo watch` clears Typst's
memo cache after every rebuild. The default is 10 (keep entries unused for the
last ten rebuilds), which makes a warm rebuild three times faster than a cold
one at the cost of RSS growing ~2 GB per rebuild until it levels off. Smaller
values flatten memory footprint at the cost of rebuild speed.

# 0.6.4 — user-visible changes

## `rheo watch` patches the page on a content edit, and a package must opt in

A rebuild that touched only `.typ` sources no longer reloads the page. The
dev-server client refetches it and morphs the new HTML into the live DOM
instead, so scroll position, focus, text selection, open `<details>` and
playing media survive an edit. A rebuild that touched assets still reloads.

**A package shipping JavaScript has to declare that it can cope, or its page
falls back to a reload.** A morph does not re-execute the page's scripts, and
refetched page bytes are the pre-hydration build output — so for a package
whose script does work at boot (pressing the buttons the URL names, hiding
filtered rows, setting the attribute its stylesheet keys off), a morph would
revert all of it and re-run nothing, leaving the widget drawn as though it had
never started. Nothing would throw.

So rheo asks. A package sets `js_rehydrate = true` in its
`[tool.rheo.<format>]` block and pushes a callback onto
`window.__rheoRehydrate`; rheo renders its scripts with `data-rheo-rehydrate`
and calls the callbacks after each morph. Before morphing, the client checks
every script on the page and reloads instead if any one of them is
undeclared — a page is a single DOM, and patching it for the widgets that cope
would break the ones that do not.

The upshot for an existing project is that nothing changes yet: a page
carrying package JavaScript keeps reloading exactly as it did, and pages with
no scripts get the morph immediately. `docs/contract.md` has the protocol,
including what idempotence on a morphed DOM actually requires of a hook —
Idiomorph mutates elements in place, so listeners survive and a naive re-wire
double-fires.

## A configured releases namespace caches by its host, not in the shared Typst cache

A namespace configured with `releases = ...` now caches its downloaded
packages under `rheo/releases` in the cache directory, keyed by the host it
downloads from, rather than in the shared Typst package cache. Two projects
backing one namespace name with different `releases` hosts no longer share
packages — each host gets its own directory, so neither can serve the other's
packages by accident. A copy placed by hand in the Typst package cache no
longer shadows a configured host either; a developer wanting that kind of
override should use `path = ...` instead. The one-time cost is that each
configured namespace re-downloads its packages once.

# 0.6.3 — user-visible changes

## A childless directory index gets a real page: `[spine] auto_index`

**This one is on by default, and changes what every existing project builds
without any config edit.** A directory with children and no landing file
(`index.typ`/`<dirname>.typ`) used to become a non-clickable group node with a
prettified title. It now gets a synthesized landing page instead: a real
vertebra whose whole body is a call to `rheo-index()`, the default
directory-index renderer — so it's a new file in `build/`, a new entry in
`spine-flat`, and a new row in any feed, sitemap or nav a project or package
derives from `spine-flat`.

A project restyles every directory index at once by binding its own `#let
rheo-index() = ...` in `[spine] prelude`, which is spliced in after rheo's own
binding and so shadows it — rather than hand-writing an `index.typ` per
directory.

`auto_index = false` under `[spine]` restores the previous behaviour exactly:
such a directory goes back to being a non-clickable group node with no page of
its own. It falls back field-by-field like every other spine key, so
`[pdf.spine] auto_index = false` turns it off for the combined PDF alone while
HTML and EPUB keep synthesizing.

A directory left with no children after exclusion is now dropped entirely, in
both modes — nothing to index and nothing to be a group node for.

## Marrow position is a filename: `.marrow.prologue.typ` / `.marrow.epilogue.typ`

Two reserved names now say where a marrow contribution splices, rather than one
name plus a boolean:

| File | Position |
| --- | --- |
| `.marrow.prologue.typ` | before every `#document(...)`, so a `#show`/`#set` in it reaches pre-existing vertebrae |
| `.marrow.epilogue.typ` | after every `#document(...)` |
| `.marrow.typ` | falls back to one of the above |

**Either explicit name outranks a bare `.marrow.typ`, which is then not read at
all.** The bare name is a fallback, never a third contribution — so a package
adding `.marrow.prologue.typ` beside an existing `.marrow.typ` moves its marrow
rather than running it twice.

A project's bare `.marrow.typ` takes the position a new `[marrow]` table's
`position` key names, default `"epilogue"` — so an unconfigured project
compiles exactly as before:

```toml
[marrow]
file = "bundle-root.typ"   # optional; overrides the bare `.marrow.typ` filename
position = "prologue"      # optional; "epilogue" (default) or "prologue"
```

The table replaces the retired top-level `marrow` filename override and
`dot_marrow_is_epilogue` boolean (`rheo migrate` converts both), and inverts
the sense of the older retired `marrow_prologue` key once more:
`marrow_prologue = true` is now `[marrow] position = "prologue"`. `position`
governs the project's own marrow only; a package's bare `.marrow.typ` is
always the epilogue, since one project's setting has no business
repositioning a dependency's splice.

## A project can inject Typst into every vertebra with `[spine] prelude`

`[spine]` gained a `prelude` key: a path (relative to `content_dir`) to a Typst
file whose text is prepended *inside* every vertebra, after rheo's own
`rheo-context()` binding and before the vertebra's own source.

```toml
[spine]
prelude = "_lib/prelude.typ"
```

The point is lexical scope, which marrow cannot give: marrow sits at the bundle
root and a vertebra is `#include`d, so Typst scopes an included file's bindings
to itself and only `#show`/`#set` rules reach through. A prelude is part of the
vertebra's own source, so a `#let` in it binds a name every page can use — and
because it lands after the context binding it can call `rheo-context()`, so a
project derives per-page facts once instead of restating them per file. What
used to be a preamble in every vertebra —

```typst
#import "/_lib/template.typ": constructors
#let (page, note) = constructors(ctx: rheo-context())
#show: page
```

— becomes `#show: page`, with the first two lines living in the prelude. A new
file in a new subdirectory then inherits whatever its own path implies with
nothing declared in it at all.

Imports in the prelude must be **root-absolute** (`/_lib/x.typ`): the same text
is spliced into vertebrae at every depth. The splice is keyed per vertebra, so
it reaches neither a partial pulled in by `#include` nor the library file the
prelude itself imports, which would otherwise recurse. The library it imports
belongs OUTSIDE `content_dir`: only the prelude's own path leaves the scan, so a
library beside it under `content_dir` is still compiled as a vertebra, is
spliced with the prelude, and imports itself — a cyclic import that fails the
build.

An unreadable `prelude` path is fatal and names the path, unlike a missing
marrow file (silent, its filename having a default) — this key exists only
because someone wrote a path. It falls back field-by-field like every other
spine key, so `[pdf.spine] prelude` overrides the global one for that format.

## A package namespace can resolve straight from a directory on disk

`[packages.<ns>]` gained a third source alongside `repo` and `releases`: `path
= "../pkgs"` points a namespace at a directory holding `<name>/<version>/`
package trees, read in place. There is no git operation and no cache — the
directory the Typst compile reads IS the working tree, so an edit to the
package shows up on the very next build rather than needing a commit and a
bookmark move first.

This is for the loop of editing a package and the site that consumes it
together. Before, that loop went through `repo = "<local checkout>"`, which
works but still clones a fresh tree into `~/.cache/rheo/git/` for every commit
along the way. `path` skips all of that.

It is deliberately machine-local: a relative `path` resolves against
`rheo.toml`'s own directory, but the directory it names is still a line on
your own disk, not something committed for anyone else to build against.
rheo has no local-override config file (yet) to keep a `path` entry out of a
shared `rheo.toml` — flip it locally, and flip it back before committing.

`rheo watch` picks this up too: a `path`-backed package's directory is watched
the same as the project itself, so editing a `.typ` file inside it rebuilds
the consuming site within the usual debounce window — even when the package
declares no `[tool.rheo.*]` assets of its own, which is the common case for a
package that is pure Typst with no stylesheet or script.

# 0.6.2 — user-visible changes

## A package served from a repository ref contributes its marrow again

0.6.1 added `[packages.<ns>]`, letting a project resolve a namespace from a
repository ref. A package fetched that way lives at a path keyed by the resolved
commit, and two places still located packages by probing Typst's
`{namespace}/{name}/{version}` directory layout instead of asking the resolver —
so they found nothing.

One of them gathers the `.marrow.typ` a package ships. A package that mints
pages from its marrow therefore minted none of them, on a build that succeeded
and reported nothing: `@rookery/core` lost every per-idea page, and the only
symptom was a smaller site.

It was easy to miss locally, because a developer machine usually has the package
symlinked into the Typst cache for exactly that namespace — which makes the
probe succeed and hides the bug until the site is built somewhere clean, like a
deploy runner.

Projects consuming packages from a RELEASE were never affected: a release is
unpacked into the Typst cache, where the probe finds it.

# 0.6.0 — user-visible changes

What differs for someone using rheo. Items marked **[landed]** are already on
this branch.

GitHub release notes are auto-generated from merged PR titles (`docs/new-releases.md`).
This file is the prose version: what an upgrading project actually experiences.

## The upgrade is silent by default

Worth reading first, because it shapes how every removal below is experienced.

Unknown `rheo.toml` keys are swallowed into `#[serde(flatten)]` `extra` maps
(`crates/core/src/config/mod.rs:45`, `:90`, `:143`, `:221`). There is no
`deny_unknown_fields` anywhere in `crates/core/src/config/`, and nothing warns — the same
mechanism that already makes a retired `merge` key silent. A key that stops being read does
not become an error; it becomes a no-op.

The `rheo.toml` version check compounds it. A mismatch against the binary's version is a
*warning*, not an error (`crates/core/src/config/validation.rs:15-20`), and its text —
"rheo.toml version {} does not match rheo version {}. Consider updating your rheo.toml
version field." — does not mention `rheo migrate`. And `rheo migrate` is manual-only, dry-run
unless `--apply` (`crates/cli/src/lib.rs:197-211`).

So without further work, a 0.5.x project upgrading to 0.6.0 sees one vague version warning,
its feed silently stops being generated, and the command that would have explained this is
one nothing tells it to run.

`rheo-retired-key-warn-dou` closes that: one shared table of retired keys in
`crates/core/src/config/`, warned from at build time and read by `rheo migrate` (rather than
each keeping its own list), plus `rheo migrate` named in the version-mismatch warning.
`rheo-migrate-feed-dhe` writes the detailed per-key report, with file and line.

## Removed

Atom feed generation leaves rheo entirely. `crates/html/src/feed.rs` is deleted, not
deprecated — there is no compatibility flag and no one-release warning shim
(`rheo-drop-feed-bdo`).

| Surface | After 0.6.0 |
| --- | --- |
| `[html] feed_base_url`, `feed_author`, `feed_title` | Ignored. No `build/html/feed.xml` |
| `[[html.feed_include]]` | Ignored |
| `<link rel="alternate" type="application/atom+xml">` | No longer injected into any page's `<head>` |
| `#let rheo-feed-title` / `-updated` / `-exclude` | Ignored |
| `#let rheo-author` | Ignored **[landed]** — EPUB `dc:creator` now comes only from `#set document(author: ...)` |
| Any `#let rheo-<key>` | The whole harvested-variable convention is gone (`rheo-drop-vars-1ay`) |
| `sys.inputs.rheo-target` | Removed **[landed]** — use `target()`, or `sys.inputs.rheo-context.target` |

Feeds still exist, as the `@rheo/feeds` Typst package driven from a `.marrow.typ`. This is
a workflow change rather than a config rename: publication-level facts — feed title, author,
site base URL, which pages to include — stop being `rheo.toml` keys and become Typst. The
removal is gated on that package existing and reaching parity; shipping the deletion before
it would leave a release with no feed capability anywhere.

One quiet relaxation comes with dropping the variable convention: a top-level
`#let rheo-anything = (1, 2)` is currently a compile error (the RHS had to be a string or
boolean literal). Afterwards it is an ordinary Typst binding that rheo does not look at.

## Added

**Flat spine ordering** (`rheo-spine-include-df5`). A new `include` key on `[spine]` /
`[<format>.spine]` takes an ordered list of glob patterns and uses it as that spine's
definitive order — without the path prefix that `[[spine.section]]` forces on every child.
A file matched by no pattern is dropped, so `include` also removes the need for a parallel
`exclude`. Setting both `include` and `section` on one table is a validation error, and a
pattern matching nothing is an error. Reordering *within* a nested content directory is out
of scope for the first version.

```toml
[html.spine]
include = ["index.typ", "install.typ", "ideas.typ", "flights.typ"]
# /install.html stays flat; only the order changes
```

**Version negotiation for packages.** `rheo-context().rheo-version` (and
`sys.inputs.rheo-context.rheo-version`) carries the compiling binary's own semver, so a
package can enforce a floor and fail with its own message; on an older rheo the key is simply
absent, which is itself the signal (`rheo-rheo-version-key-n5k`). From the other direction, a
package declaring `[tool.rheo] min_version` in its `typst.toml` gets a clean build error
listing every offending package at once, instead of silently minting nothing
(`rheo-pkg-min-version-1fn`).

**Project-supplied `sys.inputs`** **[landed]** (`rheo-cli-input-flag-q12`,
`rheo-toml-inputs-table-rih`). A project can now seed arbitrary keys onto `sys.inputs`,
so a build script can parameterise a compile — Typst has no environment access, so this
was previously impossible under rheo, which forwarded only its own `rheo-context`. Two
sources: a `[inputs]` table in `rheo.toml` as the declared baseline, and a repeatable
`--input KEY=VALUE` on `compile`/`watch` that overrides it per key. Values are strings in
both, with no coercion. `rheo-context` is reserved and rejected from both.

```toml
[inputs]
rookery-exclude = "private"
```

```sh
rheo compile . --input rookery-include=private   # the dev build, same source tree
```

The point is what a package can now do with it: `sys.inputs` reads need no `#context`, so a
package can branch on a key *structurally* rather than rendering and hiding.
`@rheo/rookery` 0.6.0's `exclude-tags` is the first consumer — one rookery, a public build
with the `protected` notes genuinely absent (no page minted, no search index entry, no feed
item) and a dev build that keeps them. Pairs with `--config rheo.public.toml` for
per-variant input sets with no flags at all. Documented in `docs/contract.md`.

**Author-facing primitives** **[landed]**: `<rheo-content page="..." select="..."/>`
transclusion of compiled page HTML into bundle-emitted assets, `<rheo-head>` hoisting of a
wrapper's children into that page's `<head>`, and the reserved `.rheo/` control-asset prefix
(`.rheo/head.html` appends to every page's `<head>`). These are what make a feed, sitemap or
search index expressible in Typst instead of in a plugin crate.

## Silence becomes signal

- A malformed `<rheo-content .../>` placeholder is now a build error naming the asset,
  instead of surviving into your feed or sitemap as literal text. Two triggers: a missing
  `page` attribute, and a `>` character inside an attribute value
  (`rheo-transclude-strict-ofv`).
- `rheo watch` previews now match what `rheo compile` writes for pages using `<rheo-head>`.
  The dev server's in-memory path never hoisted, so the preview silently differed
  (`rheo-head-hoist-watch-mhp`).
- `<template>` elements keep their children through an HTML build. They are currently emptied
  with no error, which forced `@rheo/rookery-search` to ship `hidden` divs instead
  (`rheo-onp`).
- An authored label beginning `rheo-meta:` is a hard error naming the file and label
  **[landed]** — that prefix is reserved for metadata beacons.

## Document metadata now resolves through Typst [landed]

Per-vertebra `#set document(...)` values are read off the compiled bundle rather than scanned
out of source text before compilation. Consequences for authors:

- A title set via an imported `#show:` template, inside a code block, from a non-literal
  expression, or by several `#set document(...)` rules now resolves correctly. The old scan
  missed all of those.
- `#set document(date: datetime.today())` used to be rejected outright. It is now accepted
  and resolves to a real date — which means it **changes on every build**. Use a literal
  `datetime(year:, month:, day:)` for anything syndicated.
- Reading another vertebra's real title is possible: `(rheo-context().metadata-of)(handle)`,
  or `rheo-metadata(handle)` / `rheo-metadata-all()` from a bundle-root `.marrow.typ`. These
  require `#context` (they are backed by `query`), unlike the rest of `rheo-context()`.
- `rheo-context().spine` / `.spine-flat` titles remain path-derived only — they do not reflect
  an authored `#set document(title: ...)`.
- Combined PDF has no per-vertebra metadata by design; `rheo-metadata(handle)` returns `(:)`
  there.
- `rheo-context` is a function: call it as `rheo-context()`. `rheo migrate` rewrites the old
  bare binding.

See `docs/limitations.md` for the full account, including which values come back as Typst
content rather than strings.

## A marrow-minted page can be linked to by handle [landed]

A package that mints its own pages from a `.marrow.typ` could not be linked to by handle at
all. Typst attaches labels syntactically, so a computed `<ideas:my-note>` does not exist and
`#link(label("ideas:" + slug))` fails with *label `<ideas:my-note>` does not exist in the
document* before any show rule runs — only rheo, which synthesizes bundle source in Rust, can
mint a labelled anchor. Packages worked around it by computing a depth-relative href
themselves, which cannot be right in content that is replayed onto more than one page.

The per-`#document` link rule now also rewrites a link whose dest is the reserved string
`rheo-page:<handle>`, applying the same depth arithmetic it applies to a handle label
(`rheo-link-rule`, `crates/core/src/typ/rheo.typ`). Because the rule belongs to the enclosing
`#document`, it resolves afresh wherever the content is realized — so one stored body linking
to a minted page comes out correct on a root page, on a nested page, and on a minted page,
which no `#context` inside that body can achieve. `@rheo/rookery` 0.4.1 uses this, and the 72
dead author links it was shipping are gone.

There is no membership check: marrow runs after every `#document` is emitted, so a vertebra's
rule cannot close over the set of minted handles, and querying for it would reintroduce the
`#context` the rule exists without. The scheme is the assertion, and a `rheo-page:` link to a
page nothing mints goes dead silently rather than erroring. **A package using it must set
`[tool.rheo] min_version = "0.6.0"`** — an older rheo passes the dest through and the page
ships a literal `href="rheo-page:…"`.

## A vertebra handle now always wins a label collision [landed]

The `#show link:` rule that rewrites `#link(<handle>)` into a depth-relative href used to be
one bundle-global rule wrapped in `#context`, deciding whether a label named a vertebra by
running `query(it.dest)` and inspecting the first match. It is now applied per `#document`,
closed over that page's handle, and decides from `sys.inputs.rheo-context.spine-flat` — so it
runs no `query` and needs no `#context` at all (`rheo-link-rule`,
`crates/core/src/typ/rheo.typ`; `rheo-link-rule-static-mvl`).

`state("rheo-handle")` is still published per page — packages read it and it stays part of
the contract — the link rule simply no longer needs it.

**This changes output for one case, and fixes it.** `query(label)` returns matches in bundle
document order, so a project that attached a vertebra's handle to an element of its own
shadowed the handle whenever its vertebra happened to come first — coin-flip precedence that
silently produced broken links. In rheo's own `bundle_ref_cross_directory` fixture, a line of
doc prose reading `(e.g. <intro>)` claimed the `intro` handle, and three cross-references
landed on that line instead of the page — one of them resolving to the linking page itself.
All three are correct now. A label naming a vertebra always resolves to that vertebra's page;
if a project wants a label of its own with that name, rename the label.

It is worth saying what this does **not** do, because the shape of the old rule invites the
inference. It does not help a document that fails to converge. MEASURED across a rookery site
and four reductions of it: identical `did not converge` counts and identical output before and
after. Typst's five-iteration fixpoint cap is spent by whatever `query` a project or its
packages feed, and on that site it is a package-level bundle-wide query over `link` elements
whose result feeds the very pages it queries.

## No user-visible change

Also in this cut, with no effect on how rheo behaves: moving injected Typst out of Rust
`format!` strings into real `.typ` files (`rheo-typ-extraction-wna`), a key reference for
package authors (`rheo-package-contract-pki`), and documentation catch-up
(`rheo-epub-author-docs-5i3`, `rheo-claude-md-zb3`).

`rheo-ap3` — allowing a package's marrow to be spliced *before* the documents, so it can
theme a whole site — remains a design proposal. Nothing changes unless it is built, and then
only opt-in.
