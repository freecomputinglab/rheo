---
name: rheo-author
description: Author, configure, and build rheo projects. Use when working with rheo.toml, *.typ content files in a rheo project, or running rheo build/watch commands.
---

# rheo-author

Rheo is document infrastructure built on Typst. A single source tree compiles
**simultaneously** to PDF, HTML, and EPUB. This skill covers the `rheo.toml`
schema, project layout, and CLI. For raw Typst markup inside `.typ` files,
delegate to the `typst-author` skill.

## CLI

- `rheo init <dir>` — scaffold a new project (works in empty dirs; ignores `.git`/`.jj`).
- `rheo compile <path>` — one-shot build of all configured formats.
- `rheo watch <path> [--open]` — dev server with rebuild on change. A rebuild
  that touched only `.typ` files morphs the open page in place — scroll, focus,
  selection, open `<details>` and playing media survive — instead of reloading it;
  a rebuild that touched assets still reloads. A page carrying package JavaScript
  reloads unless every script on it opts in (see "Package JS in `rheo watch`").
- `rheo clean [path]` — delete a project's build artifacts. Path defaults to `.`.
  `--packages` also deletes the cached repository checkouts behind this project's
  `[packages.<ns>]` `repo` namespaces. Nothing prunes them during a build, and
  never run it while one is going.
- `rheo migrate <path> [--apply]` — upgrade an older project; dry run without `--apply`.
- `rheo lsp` — a language server on stdio that proxies `tinymist` (which must be
  on `PATH`), so the editor sees rheo's injected context — `rheo-context()`,
  prelude bindings, cross-file labels — instead of a wall of unknown-variable
  errors. It starts only inside a project with a `rheo.toml` (an empty one is
  enough), found by searching upward from the file. Use it **instead of**
  attaching tinymist to the same buffers, never alongside it. `rheo lsp root
  [path]` prints the project root containing `path` (default `.`). A Neovim
  plugin lives in `editors/nvim` of the rheo repo.

Flags on both `compile` and `watch`:

- `--config <path>` / `--build-dir <path>` — override the config file and the
  output directory. `clean` takes these two as well.
- `--pdf` / `--html` / `--epub` — build that format only; one flag per registered
  format plugin, so `rheo watch my-project --html --epub --open` skips PDF. The
  CLI counterpart to trimming `formats` in `rheo.toml`.
- `--font-dir <dir>` — repeatable; appends to whatever the `fonts` autoscan or the
  `font_dirs` config key already resolved.
- `--metadata-two-pass` — recompile once more, only if needed, so a
  `#set document(title: ...)` written inside a bounded code block is still visible
  to cross-vertebra `metadata-of` and `@handle` reads.
- `--emit-bundle-source` — write each plugin's synthesized bundle source to
  `<build_dir>/<plugin>/.rheo-bundle.typ`. A debug artifact, never an input; useful
  for seeing the Typst rheo actually generates.
- `--input KEY=VALUE` — set a `sys.inputs` key for the compile. Repeatable; split
  on the FIRST `=` only (`--input a=x=y` sets `a` to `x=y`); values are always
  strings. Overrides the same key from `[inputs]` in `rheo.toml`, per key — keys
  the flag doesn't name keep their table value. `rheo-context`, `rheo-spine`
  and `rheo-ligaments` are reserved and rejected; `rheo-version` is not
  rejected here but is ignored — rheo always sets it itself.

`--open` is watch-only. So is `--lsp`: `rheo watch --lsp` also writes check
results for a running `rheo lsp` to follow.

`rheo init` scaffolds:

```
my-project/
├── rheo.toml
├── style.css
├── index.js
└── content/
    ├── index.typ        # uses target() show-rule for format-specific styling
    ├── about.typ
    ├── references.bib
    └── img/header.svg
```

## rheo.toml

Defaults (applied when keys are omitted):

```toml
version = "0.7.0"
content_dir = "./"
build_dir   = "build"
formats     = ["pdf", "html", "epub"]

[epub.spine]
title = "<project dir name>"
```

Restrict outputs by trimming `formats`, e.g. `formats = ["html", "epub"]`.

`version` must match the installed rheo. A mismatch WARNS (does not fail
the build) naming both versions; run `rheo migrate` to update `rheo.toml`
in place (add `--apply` to write the change — without it, `rheo migrate`
only reports what it would do).

### `[inputs]`: project-supplied `sys.inputs`

```toml
[inputs]
rookery-exclude = "private"
```

One flat table of string-valued keys, seeded onto `sys.inputs` for every
compile — the only channel by which a build parameterises Typst, which has no
environment access. A non-string value is a config error; `rheo-version`,
`rheo-context`, `rheo-spine` and `rheo-ligaments` are reserved and rejected.
`--input KEY=VALUE` overrides a key per build, so the table is the ordinary
build's baseline. Read with
`sys.inputs.at("key", default: ..)` — an absent key is missing, not `""`. It
needs no `#context`, so a package can branch on it structurally (emit an
element or not), which is how `@rheo/rookery` reads `rookery-exclude`. The
namespace is flat and shared by every package: a package-read key should carry
the package's name as a prefix.

### `[watch]`: narrowed rebuilds and the memo cache

```toml
[watch]
narrow     = false   # false (default) | true | "auto"
cache_size = 10      # default 10; 0 clears the memo cache every rebuild
```

- `narrow = true` — editing one spine vertebra under `rheo watch` recompiles
  only that vertebra, plus any vertebra whose bound keys (see "Ligaments") the
  change invalidated; the last compile's cached ligaments are fed back in so
  cross-vertebra reads still resolve. A changed attach propagates to its
  binders in further rounds until nothing new changes. A prelude, marrow,
  `rheo.toml`, package code, a non-vertebra file, the session's first build, or
  a dependent set past a quarter of the spine still rebuilds in full. Each
  rebuild logs which path it took.
- `narrow = "auto"` — narrows only where narrowing is likely to be faster: an
  edit to a page whose attached keys other pages bind rebuilds in full until an
  edit to that page has been seen to leave its attaches unchanged (a round with
  a changed ligament feed runs cold). The history lasts one watch session.
- **`narrow` (`true` or `"auto"`) is only safe once every package the project
  uses reads cross-vertebra data through ligaments. Otherwise a package that
  queries the live bundle sees only the narrowed subset, and a page silently
  loses cross-vertebra content.** rheo cannot detect this; leave it off unless
  you know.
- `cache_size` — how many rebuilds an unused Typst memo-cache entry survives.
  The default keeps a warm rebuild about three times faster than a cold one, at
  the cost of RSS growing ~2 GB per rebuild until it levels off;
  smaller values trade rebuild speed for memory, and `0` clears the cache after
  every rebuild. One-shot `rheo compile` never evicts.

### Path resolution (load-bearing gotcha)

Once `content_dir` is set, `build_dir` **and all spine globs** resolve relative
to `content_dir`, not the project root. Asset `copy` paths stay relative to the
project root. Mix these up and files land in the wrong place.

## Spines — directory-scan default, exclude, include, sections

With no config, the spine is built from `content_dir`'s own directory
structure: every `.typ` file, ordered alphabetically per directory level. A
subdirectory with a landing file (`index.typ`, or `<dirname>.typ`) gets its own
clickable page; without one, `[spine] auto_index` (default `true`) synthesizes
a landing page for it instead of leaving a non-clickable group node — see
"Directory indexes" just below.

### Directory indexes: `auto_index` and `rheo-index()`

`auto_index` (default `true`, under `[spine]` or a per-format
`[<format>.spine]`, same field-by-field fallback as `exclude`/`prelude`) is why
a directory needs no landing file of its own: a subdirectory with children but
no `index.typ`/`<dirname>.typ` gets a synthesized landing page whose whole body
is a call to the injected `rheo-index()` function (see "`rheo-index()`" under
Cross-file references below) — a list of links to that directory's own
children, read from the spine tree. **Do not hand-write an `index.typ` whose
only job is to list the directory's own files** — that's exactly the work
`auto_index` replaces; style the listing instead (see `rheo-index()`) rather
than replicating it by hand.

Set `auto_index = false` to restore the pre-`auto_index` behavior: such a
directory becomes a non-clickable group node again, titled from the directory
name (a leading numeric prefix like `01-intro/` orders it but is stripped from
the title only — the raw name, prefix included, stays in the handle). There is
no per-directory opt-out. A directory left empty by `exclude` is still dropped
entirely either way — `auto_index` only decides what happens to one that has
children. Excluding a directory's landing file is read as "no page here": the
directory becomes a group node, and `auto_index` does not synthesize a
replacement for it.

Two knobs reshape this, both under a global `[spine]` table or a per-format
`[pdf.spine]`/`[html.spine]`/`[epub.spine]` override (per-format overrides are
field-by-field: an unset field still falls back to the global `[spine]`):

```toml
[spine]
exclude = ["drafts/**"]        # globs relative to content_dir, omitted from every format

[[spine.section]]
name    = "chapters"           # virtual directory, no files moved on disk
title   = "The Chapters"       # display only; defaults to a prettified `name`
include = ["ch-*.typ"]         # matched files get handle `chapters:<stem>`
```

`name` is the handle segment and the sibling sort key — it behaves like a
directory name — while `title` is display only.

`[[spine.section]]` nests via `[[spine.section.section]]`. When *this* `include`
(the section's own field) lists several globs, matches are gathered in glob
order (lexicographic within one glob) — list globs in the order you want when
you need explicit control.

`[spine] include` is a **different key with the same name**, set directly on
`[spine]`/`[<format>.spine]` rather than inside a `[[spine.section]]` block. It
reorders the scan in place instead of grouping into a virtual directory — no
new handle prefix, no path change, just a different order — and drops any file
none of its patterns match (so it also replaces a same-scope `exclude`):

```toml
[spine]
include = ["index.typ", "install.typ", "ideas.typ", "flights.typ"]
```

`include` and `section` are rejected together on one table — pick one; an
`include` pattern matching no file is also a build error. First version
reorders flat, top-level files only, not within a nested content directory.

```toml
[epub.spine]
title = "My Book"
```

PDF combines its spine into a single document by default, rewriting
cross-`.typ` links as internal section references; HTML and EPUB always
produce one output per vertebra. The combined PDF is named after its spine
title — `[pdf.spine] title`, else `[spine] title`, with `/` and `\` turned
into `-` (`title = "Thesis/Draft 2"` builds
`Thesis-Draft 2.pdf`) — and after the project only when no title is
set. There is no `vertebrae` key any more — order
comes from file/directory naming, `exclude`, and `[[spine.section]]`.

### `[spine] prelude`

```toml
[spine]
prelude = "_lib/prelude.typ"   # relative to content_dir
```

The file's text is prepended *inside* every vertebra, after rheo's own
`rheo-context()`/`rheo-index()` bindings and before the vertebra's own source.
That gives it lexical scope, which marrow can't: a `#let` in the prelude binds a
name every page can use, and it can call `rheo-context()` to derive per-page
facts once. A per-file preamble collapses to one line:

```typst
// _lib/prelude.typ
#import "/lib/template.typ": constructors
#let (page, note) = constructors(ctx: rheo-context())
```

```typst
// any vertebra
#show: page
```

- Imports in the prelude must be **root-absolute** (`/lib/x.typ`): the same text
  lands in vertebrae at every depth.
- The prelude's own path is excluded from the content scan, so it never becomes
  a page. Nothing else is: a library it imports belongs OUTSIDE `content_dir`
  (or under `exclude`), or it is compiled as a vertebra, gets the prelude
  spliced into it, imports itself, and fails the build as a cyclic import.
- The splice is per vertebra: it reaches neither an `#include`d partial nor the
  library the prelude imports.
- An unreadable `prelude` path is a fatal error naming the path (unlike a
  missing marrow file, which is silent).
- Falls back field-by-field like every spine key: `[pdf.spine] prelude`
  overrides the global one for that format.

## Assets

Global assets (copied for every format), paths relative to project root:

```toml
copy = ["assets/**/*.png", "fonts/**"]
```

Format-specific assets are merged with global:

```toml
[html.assets]
copy = ["images/**"]
```

Directory hierarchy is preserved in the output.

**HTML images are published as files.** HTML output writes project images out
as files and links them relative to each page, instead of inlining them as
base64. PDF images, images from packages, and images made from bytes are still
inlined. To restore full inlining:

```toml
[html]
image_assets = false   # default true; HTML only, ignored for other formats
```

`copy` globs support brace alternation, e.g. `assets/*.{png,jpg}`; `*` does not
cross `/`, `**` does. Since 0.6.3 the copy step and `rheo watch` share one glob
engine, so a pattern that copies is also a pattern that's watched.

## Fonts

Rheo embeds its own copy of the Typst compiler, so it resolves fonts itself
rather than deferring to any `typst` binary or font cache already on the system.
Alongside system fonts it autoscans a `fonts` directory at the **project root**
(not `content_dir`).

Point it elsewhere with the top-level `font_dirs` key, resolved relative to the
project root unless absolute:

```toml
font_dirs = ["fonts", "custom/typefaces"]
```

Gotcha: setting `font_dirs` switches the automatic `fonts` autoscan OFF. If you
still want `fonts` searched, list it explicitly — which is why the example above
names it first.

The repeatable `--font-dir <dir>` flag on `compile` and `watch` appends further
directories on top of whatever `font_dirs` (or the autoscan) already resolved. It
appends; it never replaces.

## Custom JS/CSS for HTML

Single bundle (note: `css_stylesheet` is singular here):

```toml
[html.assets]
css_stylesheet = "./style.css"
js_scripts     = "./index.js"
```

Multiple bundles via array-of-tables (`css_stylesheet` stays singular in
every block — there is no plural form):

```toml
[[html.assets]]
dest            = "tooltip"
js_scripts      = "tooltip/index.js"
css_stylesheet  = "tooltip/index.css"

[[html.assets]]
dest        = "annotations"
js_scripts  = "annotations/index.js"
```

Files land in `dest/` under the HTML output (or HTML root if `dest` is omitted).

Gotcha: a custom `css_stylesheet` **replaces** the default styles entirely —
there is no merge. With no user CSS, rheo emits its built-in default as a linked
asset, `rheo-default.css`, in the HTML output; the moment you set your own
`css_stylesheet` that file is no longer emitted. To extend rather than override,
start from `rheo-default.css` and layer your rules on top. Asset `<link>` hrefs
are depth-relative, so nested pages resolve root-level assets correctly.

## Footnotes (HTML/EPUB)

By default the footnote counter **resets per page** in HTML and EPUB bundle
output — each page starts its footnotes at 1 rather than continuing across the
whole spine. Set `reset_footnotes = false` under `[html]` or `[epub]` to keep
continuous numbering across pages:

```toml
[html]
reset_footnotes = false   # continuous across pages (default true = reset per page)
```

Per-format, so HTML and EPUB can differ. PDF is unaffected.

## EPUB metadata

Two more keys under `[epub]`, both optional:

```toml
[epub]
identifier = "urn:isbn:9780000000000"
date       = 2024-01-24T00:00:00Z
```

Left out, rheo generates a fresh `urn:uuid:...` identifier per build and emits no
`dc:date` element at all. Set `identifier` when distributing revisions of the same
book, so reading systems recognise them as one work across updates.

Gotcha: `date` must be a full TOML offset date-time. Rheo parses it as RFC 3339,
so a bare `2024-01-24` fails that parse and is **silently dropped** rather than
erroring.

## Feeds (`@rheo/feeds`)

Feeds are configured in Typst, not `rheo.toml`. `@rheo/feeds` emits Atom 1.0,
RSS 2.0, and JSON Feed 1.1 from one config — the retired Rust generator did
Atom only. Requires rheo >= 0.6.0 (the package asserts this itself and fails
the build below that floor).

```typst
#import "@rheo/feeds:0.1.0": feed, configure, spine

#configure(feeds: (
  feed(
    title: "My Site",
    base-url: "https://example.com",
    sources: (spine(),),
  ),
))
```

Call `configure` once, from any vertebra. Every spine vertebra becomes a
candidate entry in `feed.xml` by default.

### Multiple feeds, multiple formats

One `configure(...)` call can register several `feed(...)`s, each with its own
`path` and, optionally, `format` (`"atom"` default, `"rss"`, `"json"`):

```typst
#let posts = spine(filter: e => e.handle.starts-with("posts:"))

#configure(feeds: (
  feed(path: "feed.xml", title: "My Site", base-url: "https://example.com", sources: (posts,)),
  feed(path: "rss.xml",  title: "My Site", base-url: "https://example.com", sources: (posts,), format: "rss"),
))
```

Every page's `<head>` gets one autodiscovery `<link>` per feed.

### `feed(...)` fields

- `title` (required) — non-empty string; doubles as the `title=` on each
  autodiscovery link.
- `base-url` (required) — absolute URL, scheme included. Prefixes an entry's
  `page`, and is the feed's own `rel="alternate"` link.
- `sources` (required) — array of at least one source function.
- `path` (default `"feed.xml"`) — where the feed is written, relative to the HTML
  build directory.
- `author` (default `"Rheo"`) — feed-level author, inherited by any entry naming
  none of its own.
- `subtitle` (default `none`).
- `format` (default `"atom"`) — `"atom"`, `"rss"`, or `"json"`.
- `content` (default `"html"`) — `"html"` and `"xhtml"` splice the entry's own
  page in via transclusion; `none` omits the body and leaves `summary` to stand
  in. `"xhtml"` (verbatim, for `<content type="xhtml">`) is Atom-only.
- `limit` (default `none`) — positive integer capping how many entries the feed
  carries, or `none` for all of them.

### Sources

A source is a plain function `cfg => (entries)`. Two are built in:

- `spine(filter:, select:)` — every spine vertebra by default; `filter` is a
  predicate over `(handle, path, title)`, e.g. `spine(filter: e =>
  e.handle.starts-with("posts:"))` to narrow to one directory.
- `items(filter:, label-name:)` — entries any package or page contributes via
  a `#metadata((...)) <feeds:item>` beacon (or the `item(...)` helper that
  writes one for you). Reach for this only when there's no accessor to call
  directly.

A built-in source takes its options and *returns* the source, so call it as
`spine(filter: ...)`, never `spine.with(filter: ...)` — the latter yields a
function that then refuses the positional `cfg` and fails with
`error: unexpected argument`.

`@rheo/rookery` notes are syndicated the direct way first: a hand-written
source calls `ideas(tags:)` and reshapes its rows onto the entry shape (see
the package readme's "Sourcing from another package" for the worked recipe).
`#show: rookery.with(syndicate: true)` is the fallback — it makes each minted
note page emit a `<feeds:item>` beacon for `items()` to pick up, for sources
with no accessor to call.

`content` (default `"html"`) splices the entry's own page into `<content>`;
set it `none` when the entry's page isn't a compiled vertebra (a rookery note
is minted, not compiled) or when the feed's `format` is `"json"` (required
there — JSON Feed has no way to carry rheo's spliced-in page HTML).

### Entry fields

What a source hands back per entry. Only `title` is mandatory on the way in; the
package type-checks the rest and names the offending field rather than failing
inside the serializer.

- `title` (required) — string or content.
- `page` / `url` — one of the two required. `page` is relative to the HTML build
  directory and gets joined onto the feed's `base-url`; `url` is an absolute URL
  given directly.
- `published` / `updated` — one of the two required. Real
  `datetime(year:, month:, day:)` values, never strings. `updated` falls back to
  `published` where only that is given.
- `id` (defaults to the entry's `url`) — stable, globally unique string. It need
  not be a URL; where it isn't, an RSS `guid` is emitted with
  `isPermaLink="false"`.
- `select` (default `none`) — region selector for this entry's body, passed
  through to the same transclusion mechanism as `<rheo-content select="...">`.
- `summary` (default `none`) — plain text, emitted ALONGSIDE the body rather than
  instead of it.
- `categories` (default `()`) — array of strings, even for a single tag:
  `("note",)` and never `"note"`.
- `author` (defaults to the feed's `author`) — a plain name.

### Behaviour to get right

- **`title` is required, with no fallback chain.** The retired generator fell
  back from an explicit title to the HTML spine's own title to the project's
  directory name; `feed(...)` panics on an empty title instead.
- **An entry with no date is dropped, not defaulted.** Atom requires
  `<updated>`, and Typst can't stat a compiled output file's mtime, so a
  `spine()` entry with no `#set document(date: ...)` — and nothing else
  supplying a date — silently never becomes a candidate. This is also how you
  exclude a cover or index page from a feed: leave it undated.
- **Never date a page with `datetime.today()`.** It resolves to whatever day
  the build runs, so a syndicated page's timestamp changes on every rebuild.
  Write a literal `datetime(year: ..., month: ..., day: ...)`.
- **RSS maps rather than drops.** It carries one date per item, so `pubDate`
  takes `published` where there is one and `updated` otherwise, and an author is
  emitted as `<dc:creator>` rather than `<author>` (RSS requires `<author>` to
  hold an email address).
- **Within one date, entries keep their source's order.** Spine dates are
  day-granular — one `#set document(date: ...)` per vertebra — so two posts on
  one day are common. Give them distinct dates rather than relying on source
  order.

### Removed in 0.6.0: the old `[html]` feed config

`[html] feed_base_url`, `feed_author`, `feed_title`, `[[html.feed_include]]`,
and the per-vertebra `#let rheo-feed-title` / `rheo-feed-updated` /
`rheo-feed-exclude` bindings are deleted from the engine outright, not
deprecated. A build that still sets one now WARNS, naming the key (and, for
the `.typ` bindings, the file and line); `rheo migrate` reports the same
findings but does not rewrite them, since the old keys don't map onto
`@rheo/feeds` config one-to-one. See the package readme's "Migrating from the
retired Rust feed generator" for the full mapping.

## Cross-file references

Three ways to reference across `.typ` files: `<handle>` anchors — the form to
reach for — authored Typst labels, and the older relative path links. Separately,
`rheo-context()` reads another vertebra's state from Typst.

### Handles

Every vertebra gets a handle, and you link to it with ordinary Typst label
syntax:

```typst
#link(<chapters:intro>)[nested page]
@chapters:intro
```

A handle is derived from the file's path relative to `content_dir`:

- Root-level file → bare handle: `content/intro.typ` → `<intro>`.
- Nested file → path-qualified with `:` as the separator:
  `content/chapters/intro.typ` → `<chapters:intro>`,
  `content/a/b/notes.typ` → `<a:b:notes>`.

`:` and `.` are valid Typst label characters and `/` is not, which is why `:` is
the separator.

### Labels and handle anchors

Rheo does NOT rewrite or prefix authored Typst labels — they stay exactly as
Typst defines them, in ONE flat global namespace across the whole spine. Two
vertebrae defining the same label collide as an ordinary Typst duplicate-label
error, same as within a single file.

Separately, rheo synthesizes a `<handle>` anchor per vertebra (plus a
`<handle.typ>` escape alias) — the anchor the handle links above resolve
against.

These anchors are labeled `#figure` elements (`#metadata` and bare labels
aren't cross-document-referenceable in Typst 0.15), hidden from render, with
`@handle` shown as a link carrying the target vertebra's title. If a
user-authored label already claims the canonical handle name, rheo silently
skips injecting it — the vertebra stays reachable via its `<handle.typ>`
escape form. An escape form colliding with anything else IS a hard build
error naming the file and label.

The whole spine compiles as ONE Typst document, so `query()`/
`state(...).final()` see every vertebra — this is why handle references
resolve with no post-processing step.

A link to an AUTHORED label in another vertebra (not a `<handle>` anchor)
resolves correctly too, even though rheo's own link-rewrite rule never
touches it — that rule only rewrites `rheo-handle` figures. Typst's own
bundle-target link machinery (not rheo) computes the right cross-page href
and fragment for any label, wherever it's defined in the spine. Reach for a
`<handle>` anchor anyway when you want the link's own text to be the target's
title automatically (`@chapters:intro`); reach for a plain label when you
already have your own text to show.

### Relative path links

The pre-0.4.0 form, pointing at the target's path rather than its handle:

```typst
#link("./another-section.typ")[See another section]
```

It still compiles, and you will meet it in older projects, but the handle form
above is what to write now — `rheo migrate` rewrites path links into handle links
for any project declaring a version below 0.4.0. Rheo rewrites either per format:

- HTML → `<a href="another-section.html">`
- EPUB → internal reference
- PDF → an internal section ref (the spine is combined into one document)

This is what makes the same source tree work as a static site, an EPUB, and a
linked PDF.

### `rheo-context()`

Rheo injects a zero-arg function into every vertebra:

```typst
#rheo-context().handle           // this file's handle, e.g. "chapters:intro"
#rheo-context().spine-flat.len() // every clickable vertebra, flat, pre-order
```

Fields:
- `handle` — this vertebra's own `:`-separated handle. The only per-file
  field; everything else below is shared across the whole spine.
- `spine` — the structured spine tree (`title`/`handle`/`path`/`children` per
  node; a group node has `handle`/`path` `none`). `title` here is always
  **path-derived** — never a vertebra's own `#set document(title: ...)`.
- `spine-flat` — the flat pre-order list of clickable vertebrae, same
  path-derived-title caveat.
- `synthesized` — a field on every `spine` node and `spine-flat` entry. `true`
  when `auto_index` minted the page: its `path` is notional, there is no such
  file on disk, so never `read()` it. A group node is always `false`.
- `metadata-of` — a closure, `(handle) => dict`, reading another vertebra's
  resolved `#set document(...)` values live (see below).
- `rheo-version` — the compiling rheo's own semver string (e.g. `"0.6.4"`),
  always present.
- `reset-footnotes` — the resolved per-format footnote-reset toggle, a plain
  `bool`. Always present, every format including PDF, since it's a resolved
  default rather than something format-gated — though it only ever takes effect
  on HTML/EPUB, a combined PDF having no per-page boundary to reset at.
- `target` / `ext` — output format name / file extension. Present for HTML
  and EPUB; both ABSENT for PDF. Check `"target" in rheo-context()` before
  reading either.

None of these need `#context` EXCEPT `metadata-of` — they read straight off
`sys.inputs`.

**Package code reading the spine off `sys.inputs`.** Since 0.7.0 `spine` and
`spine-flat` are no longer on `sys.inputs.rheo-context`; they sit on the
reserved `sys.inputs.rheo-spine`, an opaque store read with
`.get("spine")`/`.get("spine-flat")`. `rheo-context()` still carries both, so
project code — and any package taking `ctx: rheo-context()` — needs no change.
A package reading `sys.inputs.rheo-context.spine`/`.spine-flat` directly must
read `rheo-spine` first and fall back on an older rheo:

```typst
#let spine-flat() = {
  let store = sys.inputs.at("rheo-spine", default: none)
  if store != none { store.get("spine-flat") } else { sys.inputs.rheo-context.spine-flat }
}
```

**Reserved `sys.inputs` keys** — rheo owns `rheo-context`, `rheo-spine` and
`rheo-ligaments`, each rejected in `[inputs]` and `--input`, and
`rheo-version`, rejected in `[inputs]` and ignored from `--input`.

**Passing it to a package.** A package can't see a vertebra's local
`rheo-context()` implicitly — Typst functions capture their definition scope,
not the call site — so hand it in explicitly:

```typst
#import "@rheo/somepackage": template
#show: template.with(ctx: rheo-context())
```

**Detecting a rheo build.** Test for `"rheo-version" in sys.inputs`, a
top-level string rheo seeds in every world — including `rheo lsp`, which can
pass tinymist only string inputs and so omits `sys.inputs.rheo-context` (a
plain dict, the file-independent half of the above). Detecting on
`rheo-context` would misfire in the editor. Use it to turn a native
`typst compile` into a friendly error:

```typst
#let ctx = if "rheo-version" in sys.inputs { rheo-context() } else {
  panic("Compile this with Rheo — https://rheo.ohrg.org")
}
```

A package reading data off `sys.inputs.rheo-context` directly should default
it: under `rheo lsp` it is absent (degraded output in the editor, not an
error).

**Detecting rheo's version — three states, not two:**
- `rheo-version` present — compare it and decide.
- no `rheo-version`, but `"rheo-context" in sys.inputs` — a rheo older than
  the release that added the key.
- neither — no rheo at all, plain `typst compile`. Not an error; this is a
  package's own feature-detect path.

#### `metadata-of`: reading another vertebra's real metadata

`metadata-of` reads a vertebra's *resolved* `#set document(...)` values —
title, author, description, keywords, date — off a per-vertebra beacon, live,
after Typst has resolved the whole style chain. It's a dict field, not a
method, so call it with the extra parens, and it **requires `#context`** (it
calls `query()` internally) — the one field of `rheo-context()` that does,
since everything else reads a plain `sys.inputs` dict:

```typst
#context [
  #let m = (rheo-context().metadata-of)("chapters:intro")
  #m.at("title", default: [Untitled])
]
```

`title`/`description` come back as real Typst content (not flattened
strings) — a nav built from this can render a formatted title, not just
plain text. `author`/`keywords` are always arrays; `date` is a real
`datetime`. A key the vertebra never set is omitted, not `none`. Returns
`(:)` for a handle with no beacon.

Most authoring forms resolve correctly — a title set via an imported `#show:`
template, a non-literal expression, or multiple `#set document(...)` rules —
because the beacon reads the live, fully-resolved value instead of
re-parsing source text.

**`rheo-context().spine`/`spine-flat` titles do NOT use this** — they stay
path-derived always. Read a vertebra's real authored title via `metadata-of`
instead of `spine-flat[...].title`.

**Combined PDF has no per-vertebra metadata.** PDF's default layout puts
every vertebra into one shared `#document(...)` block, so there's no
well-defined "this vertebra's own metadata" — `metadata-of` returns `(:)` for
every handle there. By design, not a bug.

**Gotcha: a title set inside a bounded `#{ }`/`#[ ]` block is invisible to
`metadata-of`.** The vertebra's own compiled `<title>`/PDF `/Title` is
unaffected — Typst's document-info collection is unscoped — but the beacon
reads `document.title` via `#context`, appended once after the vertebra's own
body, and that read can't see a `set` whose bounded block already closed
earlier in the same file. So `metadata-of` and any `@handle` reference to
that vertebra silently fall back to the path-derived title instead. A
`#show: template` rule is unaffected (it has no closing brace of its own —
it applies through the end of the enclosing block, where the beacon lives
too). Give a title at the vertebra's top level, or via `#show:`, if it needs
to be visible to another vertebra's metadata read or a handle anchor. Where
restructuring the file isn't an option, `--metadata-two-pass` on `compile` or
`watch` recompiles once more to resolve such a title anyway — an escape hatch,
not a substitute for setting the title somewhere the beacon can see it.

**Reserved label prefix:** the beacon is labelled `<rheo-meta:handle>`. An
authored label starting with `rheo-meta:` is a hard build error naming the
file and label.

### `rheo-index()`

Every vertebra also gets an injected `rheo-index()` function — the default
renderer for a synthesized directory-index page (`[spine] auto_index`,
default `true`; see "Directory indexes" under Spines above). Called with no
arguments, it reads the recursive `rheo-context().spine` tree (not
`spine-flat`, which excludes group nodes) for the current page's own
children, and renders a list of links to them.

A project styles its own directory indexes once, instead of writing an
`index.typ` per directory, by binding its own `rheo-index()` in `[spine]
prelude` — the prelude is spliced in after rheo's own `rheo-index()` import,
so a later binding shadows it for every vertebra:

```typst
// _lib/prelude.typ
#let rheo-index() = [ ...custom listing... ]
```

## Packages

Typst Universe packages can ship web assets. Import normally:

```typst
#import "@preview/rheo-tooltip:0.1.0": tooltip
```

Rheo reads `[tool.rheo.html]` from each imported package's own `typst.toml`
and pulls in its `js_scripts`, `css_stylesheet`, and `copy` entries
automatically — including packages imported only by another package. The scan
follows a package's own `@`-imports breadth-first, so a dependency's CSS/JS is
contributed too; the project's direct imports keep their order first (asset
order is script execution order). A transitive import rheo can't locate is
skipped silently. Paths there resolve relative to the package's own root.

### `[packages.<ns>]`: where a namespace comes from

A `[packages.<ns>]` table points an `@<ns>/...` namespace at a source of your
choosing. Exactly one source per namespace:

```toml
[packages.mypkgs]              # a git repository at a ref
repo   = "https://example.org/me/my-packages.git"
tag    = "v0.1.0"          # or rev = "<sha>" / branch = "..." (default branch "main")
subdir = "packages"            # optional; where `<name>/<version>/` lives in the repo

[packages.acme]                # release tarballs
releases = "acme/acme-packages"  # GitHub `<owner>/<repo>` shorthand, or a URL
                                 # template containing {name} and {version}

[packages.local]               # a directory on disk (0.6.3)
path = "../pkgs"               # holds `<name>/<version>/`, read in place
```

- Ref precedence is `rev` > `tag` > `branch`; setting more than one warns and
  names the one used.
- `path` resolves relative to `rheo.toml`'s own folder, has no cache and no git
  step — an edit shows up on the next build — and `rheo watch` watches it. It's
  machine-local: flip it back before committing a shared `rheo.toml`.
- Resolution order: a configured namespace, then the built-in `@rheo`, then
  Typst Universe. `[packages.rheo]` therefore overrides the built-in `@rheo`
  (how a project tests a branch of rheo-packages).
- Config errors, each naming the namespace: setting two of
  `repo`/`releases`/`path`, or none; `branch`/`tag`/`rev`/`subdir` alongside
  `releases` (or `branch`/`tag`/`rev` alongside `path`); a namespace that isn't a
  Typst identifier; a `subdir` that is absolute or contains `..`; a `releases`
  that is neither `owner/repo` nor a URL, or a URL template missing `{name}` or
  `{version}`.

**Caching.** A `repo` source is cached per resolved commit, at the cost of one
`git ls-remote` per build. A `releases` source caches under rheo's own cache
dir (`rheo/releases`), keyed by host, not in Typst's shared package cache — so
since 0.6.4 a copy hand-placed in Typst's cache no longer shadows a release. Use
`path =` for local work instead.

### Package JS in `rheo watch`

A morph doesn't re-run the page's scripts, so a package whose script does work
at boot would be left half-drawn. A package opts in to surviving one (0.6.4),
and needs both halves:

1. `js_rehydrate = true` in its `[tool.rheo.<format>]` block — rheo renders its
   scripts with `data-rheo-rehydrate`.
2. A callback registered with `(window.__rheoRehydrate ??= []).push(fn)` — the
   `??=` is required, since load order isn't guaranteed. Callbacks run after
   each morph, in registration order; a throwing callback triggers a reload.

If any `script[src]` on the page hasn't opted in, the page reloads as before.
A callback must be idempotent on a morphed DOM — elements are mutated in place,
so listeners survive and a naive re-wire double-fires (scope wiring to an
`AbortController` and abort the previous one) — and must not depend on another
package's callback having run first. Not ready for that? Leave `js_rehydrate`
unset and take the reload.

### `[tool.rheo.source.<format>]`: packages served from a ref

A `repo` (or `path`) source has no build output, so a package whose
`[tool.rheo.<format>]` names `dist/` files declares its unbundled sources
separately:

```toml
[tool.rheo.html]
css_stylesheet = "dist/lib.css"
js_scripts     = "dist/lib.js"

[tool.rheo.source.html]
js_scripts = ["src/a.js", "src/b.js"]   # a string or a list
js_module  = true                        # <script type="module">
```

From a ref, the source block overrides the ordinary one key by key (the
stylesheet above still applies); from a release it's ignored. A package served
from a ref with no source block whose declared `js_scripts` aren't there fails
the build, naming the package.

### `[tool.rheo] min_version`

A package declares the oldest rheo it works with:

```toml
[tool.rheo]
min_version = "0.6.0"
```

A plain floor, no ranges. A running rheo older than this FAILS the build,
naming the offending package. Omitting the key means no check at all. Only
enforced by rheo versions that have the check themselves — a package that
must fail cleanly even on an ancient rheo should also `assert` a floor in its
own Typst using `rheo-context().rheo-version` (see `rheo-context()` above),
since the manifest check can't protect against a rheo too old to read it.

Gotcha: `[tool.rheo]` must be the LAST table in the file. A
`[tool.rheo.<format>]` subtable declared after it would capture `min_version`
into that subtable instead.

## Notes (`@rheo/rookery`)

Zettelkasten-style atomic notes — interlinked, transcludable, with their own
minted pages under rheo.

```typst
#import "@rheo/rookery:0.5.0": idea, window

#idea("etal")[A pinned note — id is always `idea:etal`.]
#window("etal")   // transcludes it inline, foldable
@idea:etal        // terse ref — renders the note's title, linked
```

No `ctx:` parameter and no template required to use `idea`/`window` — rheo
needs nothing extra. `#show: rookery.with(...)` (optional) wires up
`@idea:etal` to render the note's title instead of a bare figure number, plus
prefix/theme/bibliography config; see the package readme for the full option
set.

`tagged-idea(tag, value: none)` returns an `#idea` variant that prepends a tag,
so a project builds its own constructors — two lines get the familiar pair
back:

```typst
#let note = tagged-idea("note")
#let todo = tagged-idea("todo")
```

There is no exported `#note`/`#todo` as of 0.5.0; the factory replaced them.

A note's tags are a DICTIONARY — keys are tag names, values are arbitrary Typst
values, `none` for a plain tag — and `tags:` accepts `none`, a string, an array
of strings or a dictionary, all normalizing to that one shape. Tags are
unordered. `show-tags:` renders pills for flat tags only (value `none`), while
`.idea-tag-<key>` classes cover every key.

Note ids are FLAT and globally unique (`idea:name`, no per-file prefix) — a
note keeps its id when it moves between files, and a duplicate id is a build
error naming it. `#ideas()` (inside `#context`) hands back every note as
data — `id`/`name`/`title`/`text`/`tags`/`body`/`href`/`page`/`minted`/
`updated` per entry, where `tags` is a flat array of every tag NAME — the seam
for a custom index, feed, or search over the corpus; see "Sourcing from another
package" in the Feeds section above for the worked recipe feeding
`@rheo/feeds` from it. Tag VALUES are deliberately kept off those rows: reach
for `tag-data()` (bulk, id → dict) or `tag-value(name, key, default: none)`.

Two sibling packages build on that tag dictionary: `@rheo/rookery-dates`
(`scheduled`/`deadline` dates, merged in through `tags:`) and
`@rheo/rookery-todos` (todos, epics and a dependency DAG).

Full docs: `rheo-packages/rookery/<version>/readme.md`; a worked multi-page
example lives at `rookery.ohrg.org`.

## Marrow (`.marrow.typ`)

`content/.marrow.typ` is inlined at the Typst bundle root, outside every
page. It is NOT a vertebra: no `.marrow.html` output, never in the spine,
never in nav.

Its position is a filename (0.6.3):

| File | Splices |
| --- | --- |
| `.marrow.prologue.typ` | before every `#document(...)` |
| `.marrow.epilogue.typ` | after every `#document(...)` |
| `.marrow.typ` | fallback: where `[marrow] position` says |

Either explicit name outranks a bare `.marrow.typ`, which is then **not read at
all** — it's a fallback, never a third contribution. The project's bare marrow
is configured by a `[marrow]` table:

```toml
[marrow]
file     = "bundle-root.typ"   # optional; overrides the bare `.marrow.typ` name, resolved against content_dir
position = "prologue"          # optional; "epilogue" (default) or "prologue"
```

The old top-level `marrow = "..."` key, `dot_marrow_is_epilogue` and
`marrow_prologue` are retired: a build that still sets one warns, naming the
replacement. `rheo migrate` converts `marrow` and `dot_marrow_is_epilogue` into
the table; rewrite `marrow_prologue` by hand, noting its sense is inverted —
`marrow_prologue = true` is now `position = "prologue"`.

It is the only place `#document(...)` and `#asset(...)` are legal — how
extra output files get minted:

```typst
#document("extra/hello.html", format: "html", title: [Extra])[Hello from the bundle root.]
#asset("extra/hello.txt", "root-level asset")
```

Call either from inside a vertebra and the build fails: `setting the
document format is only supported in the bundle target`.

Per-page formats only (`html`, `epub`). PDF combines its spine into one
document, so marrow is skipped there entirely.

### One page per registered item

```typst
#context {
  for n in state("notes", ()).final() {
    document("notes/" + n.name + ".html", format: "html", title: [Note])[#n.body]
  }
}
```

A top-level `#context` reading `state(...).final()` and calling
`document()`/`asset()` in a loop is how marrow turns arbitrary registered
data into one output per item — the same shape `@rheo/feeds`'s own
`.marrow.typ` uses to mint every configured feed.

### Package marrow

A package can ship its own `.marrow.typ`; importing the package is enough
for it to run, alongside the project's own marrow, not instead of it. Turn
it off per format with `auto_detect_packages = false` (e.g. under `[html]`), or
for every format at once by setting the same key at the top level of
`rheo.toml`. Either scope governs both package assets and package marrow.

A package's bare `.marrow.typ` is always an epilogue — `[marrow] position`
governs the project's own marrow only. A package wanting the prologue ships
`.marrow.prologue.typ`.

### Gotchas

- Paths inside marrow resolve against the **project root**, not
  `content_dir`.
- Typst can't list a directory — marrow finds things through `state`,
  labels, or `sys.inputs` (the spine via `sys.inputs.rheo-spine.get(..)`, no
  longer `sys.inputs.rheo-context`), never by scanning `content/`.
- A `#show` rule inside an epilogue marrow affects only what marrow itself
  mints, not existing vertebrae; put it in a prologue to reach them.

## Bundle-output primitives

Most authors never write these directly — a package such as `@rheo/feeds`
uses them so you don't have to. Reach for them only when building
something no package already covers (want an Atom/RSS/JSON feed? use
`@rheo/feeds` — see "Feeds" above, not this section).

### Transclusion: `<rheo-content>`

A marrow-minted asset can embed another page's compiled HTML with a
placeholder, resolved after compilation (once real page HTML exists):

```text
<rheo-content page="notes/etal.html" select="main" as="escaped"/>
```

- `page` (required) — a compiled page's plugin-output-relative path.
- `select` (optional) — a bare tag name (`main`) or leading-dot class
  (`.rheo-content`); default cascade is `<main>` → `.rheo-content` →
  `.rheo-feed-content` → whole `<body>`.
- `as` (optional) — `escaped` (default; entity-escaped, for `<content
  type="html">`), `raw` (verbatim, for `<content type="xhtml">`), or
  `json` (escaped as a JSON string body, for a JSON Feed's
  `content_html`).

No Typst function does this: marrow runs *inside* the Typst compile, before
any page HTML exists, so there is no HTML string to hand back yet.

### Head contributions

Two routes — `#set document(...)` alone can't reach `<head>` otherwise:

- `<rheo-head>` wrapped around content anywhere in ONE page's body — its
  children are hoisted into that page's own `<head>`, wrapper removed:

  ```typst
  #html.elem("rheo-head", html.elem("link", attrs: (rel: "canonical", href: "https://example.com/a.html")))
  ```

- `.rheo/head.html` minted from marrow — an HTML fragment (no
  `<html>`/`<head>`/`<body>` wrapper) appended to EVERY page's `<head>`:

  ```typst
  #asset(
    ".rheo/head.html",
    "<link rel=\"alternate\" type=\"application/atom+xml\" href=\"https://example.com/feed.xml\" title=\"Site Feed\">",
  )
  ```

HTML only. The only EPUB guarantee is that control assets stay out of the
EPUB container — no head-injection behaviour is promised there.

### Control assets: the `.rheo/` prefix

Anything minted under `.rheo/` (e.g. `.rheo/head.html`) is a message from
the bundle to rheo: consumed during compilation, never written to the
build output. An unrecognized `.rheo/*` path is dropped with a warning,
not a build failure.

### End to end

```typst
// content/.marrow.typ
#asset(
  ".rheo/head.html",
  "<link rel=\"alternate\" type=\"application/atom+xml\" href=\"https://example.com/feed.xml\" title=\"Site Feed\">",
)
#asset(
  "feed.xml",
  "<entry><rheo-content page=\"notes/etal.html\" as=\"escaped\"/></entry>",
)
```

Mints `feed.xml` with `notes/etal.html`'s compiled `<main>` spliced in, and
adds an autodiscovery `<link>` to every page's `<head>`.

### Ligaments

Per-vertebra keys a page ATTACHES (each with an opaque Typst value) and keys it
BINDS to. rheo harvests them after every bundle compile and never interprets a
key — a package decides that `"tag:post"` means something; joining one page's
binds against another's attaches is left to whoever minted the keys. Several
vertebrae may attach the same key (tags, backlinks). They are what lets
`[watch] narrow` recompile one vertebra and still answer cross-vertebra reads
from the last compile's harvest.

**Project code** (visible without an import in marrow; in a vertebra after
`#import "/typ/rheo.typ": rheo-ligament-attach, rheo-ligament-bind, rheo-ligament-get`):

```typst
#rheo-ligament-attach("tag:post", (title: "Hello"))  // page: defaults to this vertebra
#rheo-ligament-bind("tag:post")
#let fed = rheo-ligament-get("tag:post")
// none on a full build (no ligaments fed: fall back to a live query);
// else an array of (page, value) pairs, possibly empty
```

- From marrow, pass `page:` explicitly — it runs outside any vertebra.
- A bind key ending in `*` is a prefix bind (`rheo-ligament-bind("tag:*")`),
  matching keys that did not exist at the page's last compile too.

**Package code** can't import `/typ/rheo.typ`, so it emits the two
fixed-shape labels itself (reading its page from `state("rheo-handle").get()`
inside `context`) and reads the feed directly:

```typst
#metadata((page: page, key: "tag:post", value: v)) <rheo-ligament:attach>
#metadata((page: page, key: "tag:post")) <rheo-ligament:bind>

#let fed = {
  let ls = sys.inputs.at("rheo-ligaments", default: none)
  if ls == none { none } else { ls.get("tag:post") }
}
```

`sys.inputs.rheo-ligaments` is an opaque value present on every compile, read
only through `.get(key)` — not a dictionary: `.at("attaches")` no longer
works. `.get` records a dependency on that one key, so a change to another key
leaves Typst work that never read it cached.

Gotchas:
- The `rheo-ligament:` label prefix is reserved: authoring one in a
  vertebra's own source is a hard build error, like `rheo-meta:`.
- A narrowed round feeds the whole cached harvest, including the compiling
  page's own entries, which may be stale. A package must prefer live data and
  drop the compiling page's fed entries that it no longer produces.
- `rheo-metadata(handle)` (and so `metadata-of`) falls back to a
  `rheo-meta:<handle>` ligament — every vertebra attaches its own metadata
  under that key — when the live beacon is missing from a narrower compile.
  A page reading one handle's metadata can place `rheo-metadata-bind(handle)`
  (imported from `/typ/rheo.typ` like the others);
  one reading every handle's places `rheo-ligament-bind("rheo-meta:*")`.
- A malformed attach/bind (missing or non-string `page`/`key`, or a `page`
  not in the spine) is dropped with one warning per harvest, not an error.

## Slides (`@rheo/slides`)

The `@rheo/slides` package compiles a single `.typ` file to both a RevealJS HTML presentation and a printable PDF script simultaneously.

### Import

```typst
#import "@rheo/slides:0.1.0": template, slide
```

### Defining slides

```typst
#slide(title: [Introduction])[
  Content here. Any Typst content: lists, figures, math, citations.
]
```

- `title` (default `auto`) — the deck's title bar is **sticky**: it is
  repopulated on every slide change from the current section's title, so a slide
  naming none keeps showing the last one that did. That's what you want for a run
  of slides belonging to one part of a talk. Pass `title: none` to clear the bar.
- `transition` (default `auto`) — per-slide override, emitted as
  `data-transition` on that section. `auto` or `none` inherits the deck's; any
  other value must be one of the deck transition names or the build fails naming
  it.
- `inline` (default `false`) — whether the slide's body is also typeset in the
  PDF, beneath its marker (see PDF output).

### Template

```typst
#show: template.with(
  theme: "white",
  transition: "slide",
  first-slide: [
    = My Presentation

    Author Name
  ],
)
```

- `theme` (default `"black"`) — validated against a fixed list, and an unknown
  name FAILS the build rather than falling back: `beige`, `black`,
  `black-contrast`, `blood`, `dracula`, `league`, `moon`, `night`, `serif`,
  `simple`, `sky`, `solarized`, `white`, `white-contrast`.
- `transition` (default `none`) — `none`, `fade`, `slide`, `convex`, `concave`,
  `zoom`. Left unset, RevealJS's own default applies.
- `first-slide` (default `none`) — arbitrary Typst content; renders as the
  opening slide.
- `title` (default `none`) — the deck's title, seeding the title bar for every
  slide after the cover until a `slide(title: ...)` replaces it. With
  `first-slide` omitted, the opening slide becomes a level-1 heading holding this
  instead.

**One of `first-slide` or `title` is required** — the template asserts as much
rather than producing a coverless deck.

### Spine config

A single-file project needs no spine config at all — the directory-scan
default already picks the file up whatever it's called. Give the PDF a title,
if wanted:

```toml
[pdf.spine]
title = "My Presentation"   # also names the file: My Presentation.pdf
```

### PDF output

The PDF is a script for the person giving the talk, not a printed copy of the
deck. Each `slide` call renders as a small red `SLIDE` marker in the flow of the
prose — telling you where to advance — and the slide's own body is left OUT, on
the reasoning that a slide is a prompt for what you're about to say rather than
part of the script. Pass `inline: true` on a slide whose body you do want typeset
beneath its marker.

This is why one file can carry prose the deck never shows: anything outside a
`#slide[...]` call is script-only, the deck being assembled from the slide
sections alone.

### One file, paper and deck

Shadow `slide` on a global boolean so the non-presentation build emits nothing
per call:

```typst
#let is-presentation = false
#let slide = if is-presentation { slide } else { (..args) => [] }
```

The same boolean drives any other conditional styling, e.g.
`#set par(leading: if is-presentation { 0.65em } else { 1.3em })`.

### Customising RevealJS CSS

Attach a project CSS file via `[[html.assets]]`:

```toml
[[html.assets]]
css_stylesheet = "style.css"
```

Your stylesheet loads after the package base styles. Key RevealJS CSS variables:

- `--r-main-color` — foreground
- `--r-background-color` — background
- `--r-main-font-size` — base font size
- `--r-heading-color` — headings
- `--r-link-color` — links

Common overrides:

```css
/* Title slide heading colour */
.reveal .slides section:first-child h2 { color: #e7ad52; }

/* Font sizes */
.reveal .slides > section  { font-size: 0.8em; }
.reveal .slides blockquote { font-size: 0.9em; }
.reveal .slides figure     { font-size: 1.5em; }
.reveal .slides figcaption { font-size: 0.4em; }

/* Theme-agnostic border using CSS variables */
.reveal .slides figcaption {
  border-top: 1px solid color-mix(in srgb, var(--r-main-color) 25%, var(--r-background-color));
}

/* The sticky title bar — appended to .reveal as .slide-title-bar */
.reveal .slide-title-bar { font-size: 0.5em; opacity: 0.6; }
```

## When to hand off to typst-author

Raw Typst markup — show rules, `target()`, figures, math, packages — belongs
to `typst-author`. This skill stays focused on the rheo-level glue: project
layout, `rheo.toml`, spines, assets, and the CLI.

## Reference

- Docs: <https://rheo.ohrg.org/>
- Typst docs: <https://typst.app/docs/>
