# The rheo ↔ package contract

A flat reference of every key, function, label, and file a `@rheo` (or
`@preview`) Typst package may read from or ship into a rheo build. Where
`docs/limitations.md` explains *why* a field behaves the way it does and what
its caveats are, this document only answers "what is the name, the type, and
is it always there" — check a field name against this before assuming it
exists. `CLAUDE.md`'s `## rheo-context` and `## Cross-file references`
sections already narrate most of this in prose; this document does not repeat
that narration, only the flat key list it implies.

## Stability

rheo is pre-1.0 (`0.6.1` at time of writing). Read stability against that:

- **Stable** — the field/function/file exists, with this name and this shape,
  for the rest of the current `0.x` line. A `0.x` → `0.(x+1)` bump may change
  it, called out in `changelog.md`. A package pinning `[tool.rheo] min_version`
  (below) can rely on it not moving underneath an already-released version.
- **Internal** — present in the data today but not part of the contract: no
  stability guarantee, may change or disappear in a patch release with no
  changelog entry. Listed here anyway so a package author who stumbles on it
  (e.g. iterating `rheo-context()`'s keys) knows not to depend on it.

## `rheo-context()` / `sys.inputs.rheo-context`

`rheo-context()` is `(handle: <this file's handle>, metadata-of: rheo-metadata, ..sys.inputs.rheo-context, spine: sys.inputs.rheo-spine.get("spine"), spine-flat: sys.inputs.rheo-spine.get("spine-flat"))`
(`crates/core/src/synth/typst_source.rs`, `TypstStmt::ContextBinding`).
The spread half is exactly `sys.inputs.rheo-context`, built once per build by
`VirtualSpine::global_context` (`crates/core/src/reticulate/spine.rs`) minus
`spine`/`spine-flat`. The way to detect a rheo build is
`"rheo-version" in sys.inputs`, a top-level `str` (this build's
`env!("CARGO_PKG_VERSION")`) that is always present, Stable, and also supplied by
`rheo lsp`. `sys.inputs.rheo-context` is absent under `rheo lsp`, so a package
reading data from it directly gets its default there (degraded output in the
editor, not an error). `spine` and `spine-flat` live on
`sys.inputs.rheo-spine` instead (see below); the per-file `rheo-context()`
still carries both. rheo owns `rheo-version`, `rheo-context`, `rheo-spine` and
`rheo-ligaments`; a project may seed other keys alongside them — see
"Project-supplied `sys.inputs`" below.

| Key | On | Type | Always present? | Stability | Notes |
| --- | --- | --- | --- | --- | --- |
| `handle` | `rheo-context()` only | `str` | yes | Stable | This file's own `:`-joined handle. The only per-file field; never on `sys.inputs.rheo-context`. |
| `metadata-of` | `rheo-context()` only | function `(handle) => dict` | yes | Stable | `= rheo-metadata`. Dict field, not a method — call as `(rheo-context().metadata-of)(handle)`. Requires `#context`. |
| `spine` | `rheo-context()`; `sys.inputs.rheo-spine.get("spine")` | `array` (recursive node dicts: `title`/`handle`/`path`/`synthesized`/`children`) | yes | Stable | Titles are path-derived only, never a `#set document(title:)` value — see `docs/limitations.md`. `synthesized: true` means `path` is notional — `auto_index` minted the page and there is no such file on disk, so never `read()` it (a group node always carries `synthesized: false`). |
| `spine-flat` | `rheo-context()`; `sys.inputs.rheo-spine.get("spine-flat")` | `array` (dicts: `handle`/`path`/`title`/`synthesized`) | yes | Stable | Pre-order, groups excluded. Same path-derived-title caveat. `synthesized: true` means `path` is notional — `auto_index` minted the page and there is no such file on disk, so never `read()` it. |
| `rheo-version` | both | `str`, semver (`x.y.z`) | yes | Stable | This build's own rheo version (`env!("CARGO_PKG_VERSION")`); pairs with `[tool.rheo] min_version` below for version negotiation. Verified by `rheo-tests/cases/rheo_context_all_formats/a.typ`. |
| `target` | both | `str` (`"html"` \| `"epub"`) | **no** — omitted for PDF | Stable | Present for per-page formats only. `target()` (the polyfill, see `CLAUDE.md`) is the per-file-friendly way to read it. |
| `ext` | both | `str` (`"html"` \| `"xhtml"`) | **no** — omitted for PDF, gated identically to `target` | Stable | `target`/`ext` always appear together or not at all — asserted in `rheo-tests/cases/rheo_context_all_formats/a.typ`. |
| `reset-footnotes` | both | `bool` | yes | Stable | Per-format `reset_footnotes` toggle (`rheo.toml`, default `true`); also governs per-page table/image/raw figure and equation numbering (custom-`kind` figures excepted); read by `typ/rheo.typ`'s page-init, ANDed with the `ext` gate so it only takes effect for per-page formats regardless of its own value. |
| `title-overrides` | both | `array` of `(handle: str, title: str)` dicts | yes (usually `()`) | **Internal** | Feeds `rheo-title-override`/the metadata beacon fallback for the gated `--metadata-two-pass` second compile (`crates/core/src/build.rs:355-401`). Empty on an ordinary build. Not a data source for packages — read `metadata-of`/`rheo-metadata` instead, which already fold this in. |

Everything in this table not marked Internal is safe to read straight off
`sys.inputs` with no `#context` — only `metadata-of`/`rheo-metadata`
need it (they call `query(...)`).

### `sys.inputs.rheo-spine`

`spine` and `spine-flat` are NOT on `sys.inputs.rheo-context`. They sit behind
an opaque store on the reserved `sys.inputs.rheo-spine` key
(`RESERVED_SPINE_INPUT_KEY`, `crates/core/src/config/mod.rs`;
`crates/core/src/keyed_store.rs`, the same store type as `rheo-ligaments`),
present on every compile, and are read with its one method:

```typst
sys.inputs.rheo-spine.get("spine")       // the tree
sys.inputs.rheo-spine.get("spine-flat")  // the flat pre-order list
```

`get(key)` returns that key's value (an empty array for a key the store does
not hold), or `none` when the compile has no `rheo-context` at all. The store
hashes as a constant and `get` records a dependency on the one key it read, so
a spine change (a page added, removed or renamed) re-runs only the Typst work
that read the spine, rather than everything that captured `sys`. Rejected
from `rheo.toml [inputs]` and `--input` like `rheo-context`. Stable.

A package that must also run on an older rheo reads the store when present
and falls back to `rheo-context`:

```typst
#let spine-flat() = {
  let store = sys.inputs.at("rheo-spine", default: none)
  if store != none { store.get("spine-flat") } else { sys.inputs.rheo-context.spine-flat }
}
```

A reader taking `ctx: rheo-context()` needs no change.

## Directory-index helper — `rheo-index()` (`crates/core/src/typ/rheo.typ`)

| Helper | Signature | Scope | Notes |
| --- | --- | --- | --- |
| `rheo-index` | `() => content` | every vertebra (its own prelude), bound after `rheo-context()` to `rheo-index-at(rheo-context().handle)` | A synthesized directory-index vertebra's whole body is a call to this (`rheo.toml` `[spine] auto_index`, default `true`): a plain list of links to the current page's own children, read from `spine` — the full tree, groups included, unlike `spine-flat` — for the handle baked into that vertebra's own `rheo-context()` binding, a compile-time constant rather than a `state` read. This works in every format including the combined PDF, where each child renders as a Typst label link (`link(label(child.handle), child.title)`) rather than a relative href. A project overrides the default by binding its own `#let rheo-index() = ...` in `[spine] prelude`, spliced after this binding, so it shadows it for every vertebra. |

## Project-supplied `sys.inputs`

Besides the keys rheo owns (`rheo-version`, `rheo-context`, `rheo-spine`, `rheo-ligaments`), a project may seed arbitrary keys onto `sys.inputs`, and a
package may read them. Typst has no environment access of any kind, so this is the
only channel by which a build script can parameterise a compile.

READABLE WITH NO `#context`. This is the property that makes the channel useful
for more than configuration: because `sys.inputs` is available from any scope, a
package can branch on a key *structurally* — deciding whether to emit an element
at all, rather than emitting it and hiding it. `@rheo/rookery`'s `exclude-tags`
is the first consumer and exists for exactly that reason; a state-based knob could
not have worked.

Two sources, lowest precedence first:

| Source | Where | Notes |
| --- | --- | --- |
| `rheo.toml` `[inputs]` | `RheoConfig::inputs` (`crates/core/src/config/mod.rs`) | One flat table of string-valued keys. The project's declared baseline, so the ordinary build needs no flags. Combined with `--config rheo.public.toml` this gives per-variant input sets. |
| `--input KEY=VALUE` | `parse_inputs` (`crates/cli/src/lib.rs`), on `compile` and `watch` | Repeatable. Overrides the table PER KEY — keys the table sets and the flag does not survive untouched. Split on the FIRST `=` only, so a value may contain one. |

Merged once, in `Build::prepare` (`crates/core/src/build.rs`), and threaded to
Typst through `WorldSpec::user_inputs` → `build_inputs`
(`crates/core/src/world.rs`).

| Property | Value | Stability |
| --- | --- | --- |
| Value type | `str`, always. No coercion in either source: a non-string in `[inputs]` is a config error, and `--input` has nothing but strings to give. | Stable |
| Key namespace | Flat and bundle-global, shared by every package in the project. | Stable |
| Reserved keys | `rheo-context`, `rheo-spine`, `rheo-ligaments`, `rheo-version`. Rejected by both sources, and ignored a third time in `build_inputs` so a library caller constructing `WorldSpec` directly cannot get past it either. | Stable |
| Absent key | Not present in the dict — read with `sys.inputs.at("key", default: ..)`. There is no empty-string stand-in. | Stable |

PREFIX A PACKAGE-READ KEY WITH THE PACKAGE NAME — `rookery-exclude`, not
`exclude`. The namespace is flat and shared, so an unprefixed key is a collision
waiting for the second package that wants the same word. rheo does not enforce
this and will not: a project may name its own keys anything it likes, and a
package cannot police what a project passes.

## Metadata beacon — `<rheo-meta:HANDLE>`

Every vertebra compiled under a per-page layout (HTML/EPUB) publishes a
labelled `#metadata(...)` element after its own body
(`crates/core/src/util/typst_source.rs:153-157`, `TypstStmt::MetadataBeacon`):

```typst
#context [#metadata((handle: "<h>", title: document.title, author: document.author,
  description: document.description, keywords: document.keywords, date: document.date)) <rheo-meta:<h>>]
```

No package reads this element directly — always go through `rheo-metadata(handle)` /
`rheo-metadata-all()` / `metadata-of`, which query it and post-process the
result (`crates/core/src/typ/metadata.typ:41-54`, `rheo-metadata-impl`):

| Payload key | Typst type | Included when |
| --- | --- | --- |
| `title` | content | `document.title` is not `none`/`auto` |
| `author` | array (of `str`) | non-empty array |
| `description` | content | not `none`/`auto` |
| `keywords` | array (of `str`) | non-empty array |
| `date` | `datetime` | not `none`/`auto` |

`handle` is in the raw beacon payload but always stripped by
`rheo-metadata-impl` before the dict reaches a caller — never expect it in
`rheo-metadata(handle)`'s return value. **Omission rule:** a key absent from
the vertebra's own `#set document(...)` is *omitted* from the dict entirely
(never present as `none`), and an empty array (e.g. no `keywords` at all)
is omitted too, not returned as `()`. Combined PDF emits no beacon at all —
`rheo-metadata(handle)` returns `(:)` there, unconditionally.

## Ligaments

A package records, per vertebra, the keys it ATTACHES (each paired with an
opaque Typst value) and the keys it BINDS to — the **ligaments**, harvested
Rust-side after every bundle compile (`crates/core/src/build.rs`,
`harvest_ligaments`). Joining one page's binds against another's attaches
gives a dependency edge between them (A depends on B when A binds to a key B
attaches). rheo never interprets a key — a package (rookery, say) decides
that `"tag:post"` or `"backlinks:etal"` is meaningful; rheo only harvests the
pairs. A key may be attached by more than one vertebra, which is how a
package expresses a one-to-many relation (tags, backlinks).

Two fixed-shape `#metadata` labels carry the protocol, under the reserved
`rheo-ligament:` prefix (`RESERVED_LIGAMENT_LABEL_PREFIX`,
`crates/core/src/util/constants.rs`):

```typst
#metadata((page: "<handle>", key: "<key>", value: <any>)) <rheo-ligament:attach>
#metadata((page: "<handle>", key: "<key>")) <rheo-ligament:bind>
```

A package emits these two shapes directly: package code cannot import
rheo's virtual `/typ/rheo.typ`, so it reads its page from
`state("rheo-handle").get()` inside a `context` and writes the `#metadata`
itself. Code inside the project has two convenience functions in
`crates/core/src/typ/rheo.typ`, visible without an import at bundle root
(marrow scope) and from a vertebra after
`#import "/typ/rheo.typ": rheo-ligament-attach, rheo-ligament-bind`:

| Helper | Signature | Notes |
| --- | --- | --- |
| `rheo-ligament-attach` | `(key, value, page: none) => content` | `page` defaults to `state("rheo-handle").get()` (the calling vertebra's own handle); pass `page:` explicitly from marrow, which runs outside any vertebra's own context. |
| `rheo-ligament-bind` | `(key, page: none) => content` | Same `page` default/override as `rheo-ligament-attach`. |
| `rheo-metadata-bind` | `(handle, page: none) => content` | `rheo-ligament-bind("rheo-meta:" + handle, page: page)`. |

A bind key ending in `*` is a prefix bind: it matches every changed key that starts with the text before the `*`, including keys that did not exist at the page's last compile (a new page, an entry moved to another file). Any other bind matches exactly. A page reading one handle's metadata (`metadata-of`, `rheo-metadata`) places `rheo-metadata-bind(h)`; a page reading every handle's places `rheo-ligament-bind("rheo-meta:*")`.

An authored label on the `rheo-ligament:` prefix is a hard build error, the
same as the `rheo-meta:` beacon namespace above — see "Reserved `rheo-meta:`
label namespace" below, which applies identically to this prefix.

The harvest drops — never hard-errors on — a node whose `page`/`key` is
missing or non-string, or whose `page` doesn't name a vertebra in the current
spine; one warning covers a whole harvest run, not each dropped node. The
harvested ligaments narrow which vertebrae recompile under `watch`
(`Build::narrow_one_plugin`) and are fed back into that later compile, below.

### Feeding ligaments back through `sys.inputs`

A previous compile's harvest can be fed into a later, narrower one (one that
skips re-evaluating every vertebra) so a cross-vertebra read can still be
answered even when the vertebra that would normally answer it did not run
this time. The caller supplies a `crate::build::Ligaments` via
`WorldSpec::ligaments` (`crates/core/src/world.rs`); `build_inputs` seeds it
onto the reserved `sys.inputs.rheo-ligaments` key
(`RESERVED_LIGAMENTS_INPUT_KEY`, `crates/core/src/config/mod.rs`) as an
**opaque native store value** (`crates/core/src/keyed_store.rs`) —
never JSON, since `json.encode`/`json(bytes(..))` silently turn a `datetime`
value into its `repr()` string form, which would corrupt any attached value of
that type. The value is present on EVERY compile, so the library hashes the
same across full and narrowed ones; a compile with no ligaments to feed (a
full build) gets an inactive one. `rheo-ligaments` is rejected from
`rheo.toml [inputs]` and `--input` the same way, and for the same reason, as
`rheo-context`. A narrowed round feeds the whole cached harvest, the
pages it compiles included, so the fed value does not depend on which pages
compile. A reader must therefore treat a compiling page's own fed entries as
possibly stale: prefer live data, and drop the compiling page's fed entries
that it no longer produces.

Its contents are reachable only through one method, `get(key)`, which returns
the array of `(page, value)` pairs attached under `key` — possibly empty,
when ligaments were supplied but nothing was attached — or `none` when the
compile has no ligaments (a full build). That `none`-vs-empty distinction is
load-bearing. Going through `get` is what limits invalidation: it records a
dependency on that one key, so a change to another key reuses the Typst work
that never read it. The value hashes as a constant for the same reason.

```typst
sys.inputs.at("rheo-ligaments", default: none).get("<key>")
```

**Project code** reads it with `rheo-ligament-get(key)`
(`crates/core/src/typ/rheo.typ`, visible the same way
`rheo-ligament-attach`/`rheo-ligament-bind` are), which wraps exactly that.
**Package code** cannot import `rheo.typ`, so it calls `.get(key)` on the
`sys.inputs` value directly. Bound keys are NOT part of the value; they stay
Rust-side, read off `Build::ligaments()` by `Build::narrow_one_plugin`.

rheo dogfoods this for its own metadata beacon: each vertebra's beacon is
also emitted as a `rheo-meta:<handle>` ligament attach (alongside the beacon
itself — see `TypstStmt::MetadataBeacon`,
`crates/core/src/synth/typst_source.rs`), with the beacon's own dict as the
value. `rheo-metadata(handle)`'s underlying `rheo-metadata-impl`
(`crates/core/src/typ/metadata.typ`) falls back to this ligament when the
live `query(label("rheo-meta:" + handle))` finds nothing — the vertebra
absent from this narrower compile — instead of returning `(:)`. An ordinary
full compile is unaffected either way, since the live query always succeeds
there.

`rheo-link-rule`'s cross-vertebra href resolution needs none of this: it
already resolves purely from `_rheo-handles()` (`sys.inputs.rheo-spine.get("spine-flat")`,
a static list present even on a narrowed compile), so it builds the right
href for a vertebra outside the current compile with no ligaments involved.

### `[watch] narrow` — narrowed recompiles under `rheo watch`

`rheo.toml`'s `[watch] narrow` (`crates/core/src/config/mod.rs`, `WatchConfig`)
opts a project into `Build::rebuild`'s narrowed-compile path: an edit to one
spine vertebra under `rheo watch` recompiles only that vertebra, plus any
other vertebra whose bound keys were invalidated by what changed, instead of
the whole bundle — the cached ligaments from the last compile are fed back in
(as above) so cross-vertebra reads still resolve. **`false` by default.**

This is only safe for a project whose packages read cross-vertebra data
*exclusively* through ligaments (`rheo-ligament-attach`/`rheo-ligament-bind`/
`rheo-ligament-get`, or the raw `sys.inputs.rheo-ligaments` shape package code
reads). A package that instead queries the live bundle directly — e.g. a
Typst `query()` over every vertebra's own introspection state, rather than
reading what another vertebra attached — sees only the narrowed subset on a
narrowed compile, and silently produces a page missing cross-vertebra content
it would otherwise have included. rheo cannot detect this from the outside,
which is why narrowing is opt-in rather than on by default: turn it on only
once every package the project uses is known to route its cross-vertebra
reads through ligaments.

```toml
[watch]
narrow = true
```

Disabled (absent, or `narrow = false`), every `rheo watch` rebuild compiles
the whole bundle, exactly as before this mechanism existed.

`narrow = "auto"` narrows only the edits a narrowed rebuild is likely to make
faster. A narrowed round whose ligament feed changed misses Typst's memo
cache and costs about as much as a full rebuild, and every page binding a
changed key adds another such round. So under `"auto"`, an edited page whose
attached keys no other page binds narrows (one round at worst); one whose
attached keys some page binds narrows only once its previous edit is known
to have left its attaches unchanged, and otherwise rebuilds in full, logging
`full rebuild: auto: <handle> attaches keys <n> page(s) bind, and ...`. Each
rebuild records, for every edited page, whether its attaches changed — a
full rebuild harvests ligaments too, so a page sent to full still learns
that its edits stopped changing them. That history lives for one watch
session and resets when `rheo.toml` reloads. `"auto"` carries the same
correctness caveat as `true`.

Known limit: the rule assumes a changed ligament feed makes a round cold.
Once feeding ligaments stops invalidating Typst's cache, attach-changing
rounds become cheap and `"auto"` turns too conservative; it should be
revisited then.

Under `rheo watch --open`, a narrowed rebuild does not recompile the bundle
for the dev server; the server serves the rewritten pages from the build
directory.

### Minted pages under narrowed rebuilds — `rheo-document(owner:)`

A narrowed rebuild compiles only some vertebrae, so a page that marrow mints
(`rheo-document`, `crates/core/src/typ/rheo.typ`) is emitted only when the
data it is minted from is in that compile. A page missing from a narrowed
compile's output therefore cannot be told apart from a page that belongs to a
vertebra the rebuild did not compile, and rheo leaves it on disk. A page can
close that gap by naming its owner:

```typst
#rheo-document("ideas/" + slug + ".html", owner: rec.origin)[...]
```

`owner` is a vertebra handle. It emits
`#metadata((path: path, owner: owner)) <rheo-mint:owner>` inside the minted
document, which renders nothing. rheo harvests it after every compile and keeps
path → owner per plugin for the watch session. At the end of a narrowed
rebuild, rheo deletes every page whose owner the rebuild recompiled and that
no round of the rebuild emitted. An owner that is not a vertebra handle is
ignored, which leaves the page unowned.

**The contract:** `owner: h` promises that every compile which compiles `h`
emits this page for as long as it should exist. It is right for a page minted
from `h`'s own live data, such as rookery's note pages, which come from the
notes of the vertebrae this compile saw. It is wrong for a page minted from fed
(merged) data, such as an index over every vertebra's ligaments: that page
can stay correct on a compile that does not mint it, and with an owner it
would be deleted. Leave such a page unowned. An unowned page, or one owned
by a vertebra the rebuild did not recompile, is never deleted by a narrowed
rebuild, so a wrong or missing owner leaves a stale page behind rather than
losing a live one.

Pages a narrowed rebuild writes are also recorded for the next full build,
which deletes any of them that it no longer emits, owned or not. Neither
record outlives the watch session, and a one-shot `rheo compile` deletes
nothing. Under `rheo watch --open`, the dev server forgets a deleted page so
it stops serving it from memory.

### `[watch] cache_size` — memo cache retention

`rheo.toml`'s `[watch] cache_size` (`crates/core/src/config/mod.rs`, `WatchConfig`)
controls how many generations of Typst's memo cache are kept between watch rebuilds.
**Default 10**, which keeps cache entries hit within the last ten rebuilds to make warm
rebuilds faster. Smaller values flatten memory usage at the cost of slower rebuilds.
Measured on a 1,800-page project: a warm rebuild was ~9.5s against a ~31.5s cold one,
while the kept cache grew RSS by ~2 GB per rebuild until it levelled off.

Set `cache_size = 0` to empty the cache after every rebuild in a memory-constrained
session:

```toml
[watch]
cache_size = 0
```

One-shot `rheo compile` never evicts.

## Metadata helpers (`crates/core/src/typ/metadata.typ`)

| Helper | Signature | Scope | Notes |
| --- | --- | --- | --- |
| `rheo-metadata` | `(handle) => dict` | every vertebra (its own prelude) **and** marrow root | Requires `#context`. Same beacon-reading logic in both places — the marrow-root copy re-imports the identical `MetadataHelper` statement (`crates/core/src/world.rs:447`), so the two sites cannot drift apart. |
| `rheo-metadata-all` | `() => array` | marrow root **only** | `sys.inputs.rheo-spine.get("spine-flat").map(e => (handle: e.handle, path: e.path, ..rheo-metadata(e.handle)))` — one entry per `spine-flat` vertebra, each `(handle, path, ..resolved fields)`. Never injected per-vertebra (`crates/core/src/world.rs:448`). |
| `rheo-handle-title` | `(handle, fallback) => content` | marrow root **only** | Live title lookup: the harvested title-override if `--metadata-two-pass` flagged one, else the beacon's current `document.title`, else `fallback`. This is what every `@handle` cross-reference anchor calls internally (`TypstStmt::HandleAnchor`); a package building its own nav/index over `spine-flat` can call it directly instead of re-deriving the same fallback logic. |

`rheo-metadata`/`rheo-metadata-all`/`rheo-handle-title` are injected into the
bundle main only, immediately after `typ/rheo.typ` and before
`#show: rheo_template` (`crates/core/src/world.rs:447-459`) — so they, and
anything a package's own marrow contribution defines, are marrow-scope, not
per-vertebra scope.

## Bundle-output primitives (`crates/core/src/transclude.rs`)

**`<rheo-content page="..." select="..." as="..."/>`** — resolved after
compilation, replaced with the *inner* HTML of a selected region of the named
already-compiled page.

- `page` (required) — a compiled page's plugin-output-relative path.
- `select` (optional) — a bare tag name (`"article"`) or a leading-dot class
  (`".rheo-content"`). Absent uses the default cascade, first match wins
  (`crates/core/src/util/html.rs:317-321`, `HtmlDom::select_inner_html`):
  1. first `<main>` element;
  2. first element carrying class `rheo-content`;
  3. first element carrying class `rheo-feed-content` (compatibility alias
     only — prefer `rheo-content`, since transclusion isn't feed-specific);
  4. whole `<body>`.
- `as` (optional) — `escaped` (default; entity-escaped, for `<content
  type="html">`), `raw` (verbatim, for `<content type="xhtml">`), or `json`
  (escaped as a JSON string body, for a JSON Feed's `content_html`) — all
  three read from `Encoding` in `crates/core/src/transclude.rs:88-99`.

Executable proof: `rheo-tests/cases/transclude_content/content/.marrow.typ`
exercises the default cascade, an explicit `select="main"`, and `as="raw"`;
`rheo-tests/cases/marrow_atom_feed/.marrow.typ` is a full hand-rolled Atom feed
built from `<rheo-content>` + `rheo-metadata-all()` + `spine-flat` alone.

**`<rheo-head>`** — a wrapper anywhere in a page's body; its children are
hoisted into that page's own `<head>`.

**`.rheo/head.html`** — a control asset minted from marrow (e.g.
`asset(".rheo/head.html", "...")`) whose decoded contents are appended to
*every* page's `<head>`, after each page's own `<rheo-head>` content
(`crates/core/src/transclude.rs:272-341`, `ControlAssets`).

**`.rheo/` prefix** — reserved for bundle *assets* consumed internally by rheo:
never written to a plugin's output directory, never embedded in EPUB, never
served by the dev server (`crates/core/src/util/constants.rs:18-25`,
`CONTROL_ASSET_PREFIX`). An unrecognized `.rheo/*` member is dropped with a
`warn!`, not an error.

**`typ/` prefix — reserved on the input side.** `RheoWorld` serves paths under
a project-root `typ/` from memory before falling back to disk
(`crates/core/src/world.rs:471-490`): `typ/metadata.typ`
(`METADATA_MODULE_PATH`) and `typ/rheo.typ` (`RHEO_TEMPLATE_MODULE_PATH`,
`crates/core/src/util/constants.rs`), both targets of `#import` statements
rheo's own injected Typst renders. A project file at either path is shadowed
and unreachable — rheo's in-memory copy wins silently, with no build error.
More paths under `typ/` may be reserved later. Stability: Internal — the two
paths in use today, not the mechanism's shape.

## Package manifest keys (`typst.toml`, `crates/core/src/plugins/typst_manifest.rs`)

Read once per resolved package (`PackageManifest::load`, silently `None` on a
missing/unreadable/unparseable manifest — a malformed sibling package must
never break the build):

| Table | Key | Type | Meaning |
| --- | --- | --- | --- |
| `[tool.rheo.<format>]` | `css_stylesheet` | `str` (path, relative to the package's own root) | Consulted only by plugins that declare an `AssetConfig` under that name — today only `html` (`crates/html/src/lib.rs:48`). |
| `[tool.rheo.<format>]` | `js_scripts` | `str` (path) | Same as above (`crates/html/src/lib.rs:49`). |
| `[tool.rheo.<format>]` | `js_rehydrate` | `bool`, default `false` | Declares that every script this block ships can rebuild its own state on demand, and registers itself to be asked. Renders the script tag with `data-rheo-rehydrate`, which is what admits the page to the dev server's morph path — see **Dev-server rehydrate protocol** below. Absent or `false` is the safe reading, not a defect. |
| `[tool.rheo.<format>]` | `js_first` | `bool`, default `false` | Loads this block's scripts before every other script on the page: emitted first among the `<script>` tags in `<head>`, and as a classic script without `defer`, so they run while the parser reaches them rather than after it. Meant for a runtime that other packages' scripts read at load, such as `@rheo/rehydrate`. A source-mode block repeats the key, since the source block merges over the release one key by key. An older rheo ignores it and keeps import order. See the exception in **Transitive package imports** below. |
| `[tool.rheo.<format>]` | `copy` | `array` of glob strings | Copied into that format's output dir for every format `manifest_blocks_for` is called with (html/pdf/epub alike), independent of whether that format defines named asset keys. |
| `[tool.rheo]` | `min_version` | `str`, semver | A floor: if this build's own version is below it, `check_package_min_versions` fails the build, naming every offending import in one error (`crates/core/src/plugins/typst_manifest.rs:199-219`). Runs for every scanned `@`-import **unconditionally** — unlike asset/marrow auto-detection, it is *not* gated by the package auto-detect opt-out (`crates/core/src/build.rs:920-927`, called from both the full-build and dev-server-preview paths). Absent or unparseable → no floor, not an error. |

Any other key under `[tool.rheo.<format>]` is preserved verbatim in `extra`
(the whole table, `crates/core/src/plugins/typst_manifest.rs:128`) but nothing
in core reads it today — it rides along for a plugin that might one day
declare a matching `AssetConfig` name.

**Could not verify: the "`[tool.rheo]` must come last" ordering claim.**
`rheo-packages/feeds/0.1.0/typst.toml` carries a comment asserting
`[tool.rheo]` (holding `min_version`) must be the last table in the file, or a
later `[tool.rheo.<format>]` subtable would "capture `min_version` into the
subtable instead." Testing both orderings directly against the exact `toml`
crate version this workspace pins (`toml = "1.1"`, resolved to `0.8.23`/
`1.1.2+spec-1.1.0` in `Cargo.lock`) — `[tool.rheo]` before `[tool.rheo.html]`
and after — produced an *identical* parsed tree either way, and
`typst_manifest.rs`'s own `min_version_alongside_format_subtable` test only
exercises the tool-rheo-first order. I could not reproduce an order-dependent
bug, so this document does not assert that ordering rule as part of the
contract; flagging it here rather than documenting an unverified claim.

## Package-shipped marrow

A package contributes to the bundle root exactly the way a project does — by
shipping a marrow file whose text is inlined verbatim, chosen by which
filename it ships (`crates/core/src/plugins/typst_manifest.rs:227-263`):

| File | Position | Constant |
| --- | --- | --- |
| `.marrow.prologue.typ` | prologue — spliced before every `#document(...)`, so a `#show`/`#set` rule in it reaches pre-existing vertebrae | `MARROW_PROLOGUE_FILE` |
| `.marrow.epilogue.typ` | epilogue — spliced after every `#document(...)` | `MARROW_EPILOGUE_FILE` |
| `.marrow.typ` | whichever position the bare name falls back to | `MARROW_FILE` |

**Either explicit name outranks a bare `.marrow.typ`**, which is then not read
at all: the bare name is a fallback, never a third contribution
(`explicit_marrow_names_outrank_a_bare_one`). A package may ship either or both
explicit names (`package_may_ship_both_marrow_positions`), and its bare
`.marrow.typ` always falls back to the epilogue. Within each position,
**packages contribute first in import order, then the project's own marrow**, so
a project's marrow can build on what a package registered.

A project's bare `.marrow.typ` (or whatever `rheo.toml`'s `[marrow] file` key
renames it to) falls back to the position `[marrow] position` names — default
`"epilogue"`, today's byte-identical-on-upgrade behaviour. That key is
the project's own and never repositions a package's bare marrow. Paths inside
any marrow file
resolve against the *project* root, not the package's own directory — a
package's marrow must reach its own code through its package spec
(`@ns/name:version`), never a relative import.

**Gap, not yet built:** nothing here documents the *relative* ordering of two
packages' own prologue/epilogue contributions against each other beyond
"import order" — a finer-grained marrow-position API (tracked as `rheo-ap3`)
would add that clause here if it lands; noted as a gap rather than waited on.

## Label / anchor semantics

Fully covered in `CLAUDE.md`'s `## Cross-file references` — canonical
`<handle>` labels, the `<handle.typ>` escape form, the canonical-skip rule,
and the escape-collision hard error. Verified unchanged against
`crates/core/src/reticulate/spine.rs` (canonical/escape assignment around
line 910; escape-collision error around line 923).

In HTML output every page carries an empty `<div id="<handle>">` (and one per `<handle.typ>` alias) at the top of `<body>`, so `page.html#<handle>` is a stable fragment.

## Reserved `rheo-meta:` label namespace

`RESERVED_META_LABEL_PREFIX = "rheo-meta:"`
(`crates/core/src/util/constants.rs:31`). An authored label starting with this
prefix is a hard build error naming the offending file and label
(`crates/core/src/reticulate/spine.rs:879-891`) — unconditionally, unlike the
canonical-label collision rule above (which silently skips injection instead
of erroring).

## Dev-server rehydrate protocol (`window.__rheoRehydrate`)

`rheo watch` patches the live DOM on a content edit rather than navigating:
a rebuild that touched only `.typ` sources broadcasts `morph`, and the client
(`crates/html/src/live/live-reload.js`) refetches the page and morphs it in
with Idiomorph, preserving scroll, focus, selection, open `<details>` and
media playback. A rebuild that touched assets still broadcasts `reload`
(`ReloadKind::for_change`, `crates/core/src/plugins/mod.rs`).

**A morph does not re-execute the page's scripts.** Idiomorph reuses a
byte-identical `<script src>` tag rather than re-adding it, and refetched page
bytes are always the *pre-hydration* build output. So for any package whose
script mutates the DOM at boot — pressing buttons the URL names, hiding
filtered rows, setting the `data-…-ready` attribute a stylesheet keys off — a
morph reverts all of that and re-runs nothing. Nothing throws; the island is
simply left drawn as though it had never booted.

The protocol that closes this has two halves, and a package needs both:

1. **Declare it** — `js_rehydrate = true` in the package's
   `[tool.rheo.<format>]` block. rheo renders the block's scripts with
   `data-rheo-rehydrate`.
2. **Register a callback** — `(window.__rheoRehydrate ??= []).push(fn)`. The
   `??=` spelling is required rather than stylistic: load order between the
   live client and a package's own module is not something either can assume.

The client then surveys **every** `script[src]` on the page (bar its own,
marked `data-rheo-live`) before morphing, and reloads instead if any one of
them is undeclared. One undeclared script disqualifies the page: a page is a
single DOM, and morphing it for the widgets that cope would break the ones
that do not. A non-empty `__rheoRehydrate` says somebody can rehydrate, never
that everybody can, which is why the gate reads the DOM and not the hook list.
The survey runs again after the morph, because an edit that puts a new widget
on a page brings its scripts in with it.

Hooks run **after** the morph, in registration order, and a hook that throws
triggers a reload — it has left its island half-wired, and a reload is the one
recovery that does not depend on knowing how far it got.

**No hook may depend on another hook having run first.** Registration order is
script order, which is the order a *consuming project* imported the packages
in — nothing a package can see or control. So a package that keeps a
page-global registry must not have one hook clear it for the others: state
shared across packages has to be reclaimable by each holder on its own
evidence. `@rookery/search` does this by refusing a URL-key claim only when
the element holding it is still in the document, which needs no agreement
about order.

What this asks of a hook is **idempotence on a morphed DOM**, which is a
stronger requirement than "run again": Idiomorph mutates elements *in place*,
so listeners bound to surviving nodes survive the morph and a naive re-wire
double-fires. The shape that works is to scope each wiring to an
`AbortController` kept on the container and abort the previous one first, and
to make any module-level registry releasable rather than write-once. A package
that has not done this work should leave `js_rehydrate` unset and take the
reload.

**Availability of `RheoRehydrate`.** `@rheo/rehydrate` (0.1.1 and later)
declares `js_first = true`, so a build by a rheo that understands the key loads
`globalThis.RheoRehydrate` before every other package script, whatever their
import order, and a package may read it while its own script evaluates. A rheo
that predates the key, or a `@rheo/rehydrate` older than 0.1.1, links the script
in import order and it can run after its dependents; a package that must work
there reads the global lazily, falls back to a plain `AbortController`, or
defers its first boot to `DOMContentLoaded`, which fires after every deferred
and module script.

Stability: Experimental — the attribute name, the global's name and the
one-undeclared-script-disqualifies rule are all new with the morph path, and
no first-party package has migrated yet.

## Not part of this contract, on purpose

- `@rheo/feeds`'s and `@rheo/rookery`'s own package-level API — see their own
  repos.

## Asset precedence

A package's declared `css_stylesheet`/`js_scripts` are **additive**: they never
suppress the project's own conventional `style.css`/`index.js` at the project
root. Only rheo's embedded fallback stylesheet (`rheo-default.css`) is
suppressed, and only when the project supplies no CSS of its own while a
package does. `AssetResolver::resolve`
(`crates/core/src/assets/mod.rs`) decides the project default's emptiness from
user-declared pairs alone, so a package dependency — an additive third scope,
outside the CLI > `rheo.toml` > defaults chain — cannot answer the question of
whether the project overrode its own default.

Package stylesheets and scripts are linked **before** the project's own,
whether the project names them in `[[html.assets]]` or relies on the
`style.css`/`index.js` convention, so the project's rules win the CSS cascade
over a package's rules of equal specificity.

### Transitive package imports

The scan that finds package assets is **transitive**: a package's own
`@`-imports contribute their declared assets too. A project importing
`@rheo/notebox` gets the assets of whatever `@rheo/notebox` itself imports,
without repeating that import in its own content. This is what makes a shared
helper package possible — a package can depend on one without every consuming
project having to know it exists.

The order is **project-first, then transitive**: every spec a project imports
directly keeps its position ahead of anything reached only through a package,
and within each level first sight wins. Asset injection order is script
execution order on the page, so adding a dependency to a package can never
reorder the scripts a project already had.

The one exception is `js_first = true` (see the manifest key table): a package
declaring it has its scripts emitted ahead of every other script, and without
`defer`, wherever it sits in the import order. Several `js_first` packages keep
their import order among themselves.

A transitive spec that resolves to no package is **skipped silently**. A
dependency rheo cannot locate costs that package's assets and nothing else; it
never fails a build that would otherwise have succeeded. Discovering a
package's own imports means reading its `.typ` files, so a package must be on
disk to be descended into — a namespace served from a releases host therefore
contributes its transitive dependencies from the build after the one that first
cached it.
