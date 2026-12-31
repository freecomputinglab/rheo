# @rheo/feeds

Syndication feeds for Rheo projects, in pure Typst — Atom 1.0, RSS 2.0 and JSON
Feed 1.1 from one config. This package replaces the Rust feed generator retired
from rheo core, the same way `@rheo/blogfeed` and `@rheo/sidebar` moved other
project-shaped concerns out of the engine before it; that generator emitted Atom
alone, so the other two formats are new here rather than restored.

```typst
#import "@rheo/feeds:0.1.3": feed, configure, spine

#configure(feeds: (
  feed(
    title: "My Site",
    base-url: "https://example.com",
    sources: (spine(),),
  ),
))
```

Call this once, from any vertebra, and every vertebra in the spine becomes a
candidate entry in `feed.xml` — the same default the retired Rust generator
had. Everything below fills in what that example glosses over: the two ways to
register a feed, what a feed config's fields mean, how to write your own
source instead of the built-in one, and how to migrate a project off the old
`[html]` feed keys. Every piece described here — the entry model, both entry
points, the built-in sources, the beacon protocol, and the Atom serializer —
is implemented and exercised end to end by `demo/` and `verify/`, both
described near the bottom of this file.

## Requirements

- typst >= 0.15.
- **rheo >= 0.6.0, and this one is not optional.** Unlike `@rookery/core`, which
  is a real Typst package that rheo merely enhances, this package has no
  standalone mode worth having: a feed of nothing is nothing. Three rheo
  surfaces carry it, all three landed together after v0.5.2, and none is
  emulable in Typst:

  | Surface | What it does here | Engine |
  | --- | --- | --- |
  | `<rheo-meta:HANDLE>` beacon | per-vertebra title/date/keywords, read by `spine()` | `crates/core/src/util/typst_source.rs` |
  | `<rheo-content page= select= as=>` | splices a page's rendered body into `<content>` | `crates/core/src/transclude.rs` |
  | `.rheo/head.html` control asset | autodiscovery `<link>`s appended to every page's `<head>` | `crates/core/src/transclude.rs`, `crates/core/src/util/constants.rs` |

  As of 2026-08-20 the latest rheo RELEASE is 0.5.2, which has none of them, so
  this package needs a rheo built from the `feat/transclusion` line until 0.6.0
  ships. `[tool.rheo] min_version = "0.6.0"` in `typst.toml` records the floor,
  but nothing in rheo reads that key yet — so the package also asserts the floor
  itself, at `configure(...)` and `emit(...)`. On too old a rheo you get:

  ```
  error: assertion failed: @rheo/feeds: needs rheo >= 0.6.0, but this rheo
  predates it. […] Upgrade rheo: https://rheo.ohrg.org
  ```

  **The guard exists because every one of those three surfaces fails silently.**
  OBSERVED, running `demo/` on rheo 0.5.2 (built from source at tag `v0.5.2`)
  with the guard temporarily removed — `rheo compile demo` **exited 0** and
  emitted not one warning about any of it:

  - **`build/html/feed.xml` was never written.** The beacon query found nothing,
    so every `spine()` entry lost its date, `resolve-entries` dropped all of
    them, `atom()` returned `none`, and the feed was skipped. A project would
    have shipped with its main feed simply missing.
  - **`build/html/.rheo/head.html` landed as an ordinary file** — 0.5.2 takes the
    leading-dot path without complaint — holding
    `<link rel="alternate" type="application/atom+xml" …>` that reached no page.
    Zero pages carried an autodiscovery link; the one that should have been
    spliced sat orphaned on disk.
  - **Worst, a `content:`-configured feed shipped the placeholder verbatim:**
    `<content type="html"><rheo-content page="ideas/alpha.html" as="escaped"/></content>`
    — well-formed XML, unreadable content, delivered to whatever subscribed to it.
    On rheo 0.6.0 the identical project emits the note's real escaped body there.

  A rookery on too old a rheo is visibly empty. A feed on too old a rheo is a
  live endpoint serving markup nobody can read, which is why this package fails
  the build rather than documenting the hazard and hoping.

  Plain `typst compile` is a different case and stays supported: with no rheo at
  all `sys.inputs` carries no `rheo-context`, the guard never fires, and
  `test/units.typ` compiles as before. The floor applies to building *under*
  rheo, not to the package's unit surface.

## Two entry points: `configure(...)` and `emit(...)`

There are two independent ways to register a feed, and a project uses exactly
one of them.

**(a) `configure(...)`, called from any vertebra.** This is the path the
example above takes. `configure` appends onto a document-wide `state`; this
package's own `.marrow.typ` — spliced into rheo's bundle root automatically,
no `rheo.toml` entry needed — reads that state once, at the end of the build,
and mints every feed it finds:

```typst
#import "@rheo/feeds:0.1.3": feed, configure

#configure(feeds: (
  feed(title: "My Site", base-url: "https://example.com", sources: (...)),
))
```

**(b) `emit(...)`, called from your own project's `.marrow.typ`.** For a
project that would rather assemble its feeds itself than rely on the package's
minted one:

```typst
// content/.marrow.typ
#import "@rheo/feeds:0.1.3": feed, emit

#context {
  emit(feeds: (
    feed(title: "My Site", base-url: "https://example.com", sources: (...)),
  ))
}
```

The `#context` here is for `emit` itself, which may run sources (`spine()`,
`items()`) that query the document. `configure` needs no such wrapping at
your call site, because it only appends to a state — the context-requiring
read of that state happens once, inside this package's own `.marrow.typ`, not
wherever you call `configure`. Use (a) unless you already have a reason to
write your own bundle-root marrow; a project picks one path, not both.

## The shapes: entry, source, feed config

Three shapes make up the whole surface, and `resolve-entries` is what turns a
source's sparse output into the first of them.

### Entry

A source need not fill every field — only `title` is mandatory on the way in.
`resolve-entries` fills or defaults the rest, per this table:

| Field | Type | Required | Default |
| --- | --- | --- | --- |
| `title` | `str` or `content` | yes | — |
| `url` | `str`, absolute | one of `url`/`page` | built from `base-url` + `page` when absent |
| `page` | `str`, plugin-output-relative | one of `url`/`page` | — |
| `published` | `datetime` | one of `published`/`updated`* | — |
| `updated` | `datetime` | one of `published`/`updated`* | falls back to `published` when only that is given |
| `id` | `str`, stable and globally unique | no | falls back to `url` |
| `select` | `str`, a region selector passed to rheo | no | `none` |
| `summary` | `str` | no | `none` |
| `categories` | array of `str` | no | `()` |
| `author` | `str` | no | falls back to the feed's own `author` |
| `calendar` | JSCalendar `dictionary` with a string `@type` | no | `none`; read only by `format: "ics"` |

\* An entry with neither `published` nor `updated` is not an error — it is
silently dropped from the feed. See "Migrating" below for why, and for what
this replaces.

Every one of those types is checked, and the error names this package and the
field rather than surfacing from somewhere inside the XML serializer. Three are
worth calling out because the wrong value looks plausible: a `url` must be
ABSOLUTE (a page-relative path belongs in `page`, which is joined onto
`base-url` for you); `categories` must be an array even for a single tag, so
`("note",)` and never `"note"`; and a date must be a real
`datetime(year: .., month: .., day: ..)`, never a string — see
"Migrating" below, since the variable this field replaces did take one.

### Source

A source is not a shape with fields to fill in — it is a plain function of one
argument, `cfg => (entries)`, where `cfg` is the resolved feed config (the same
dict `feed(...)` returns) and the return value is an array of entries. There is
no source registry and no descriptor dict. A built-in source such as `spine`
takes its own options and *returns* the source, so it reads as an ordinary call
at the call site — `spine(select: "main")` — and a hand-written source is any
function of the same shape, with nothing package-specific about it:

```typst
#let my-source(cfg) = ((title: "Hello", url: cfg.base-url + "/hi"),)
```

`.with(...)` does **not** work here, and the mistake is an easy one: a source
takes its `cfg` positionally, while `spine` itself takes none, so
`spine.with(select: "main")` yields a function that still refuses a positional
argument and fails with `error: unexpected argument` the moment
`resolve-entries` calls it. Write `spine(select: "main")`.

A Typst `state` can hold a function and still call it after `.final()`, which
is why a `sources` array survives all the way from `configure(...)`'s call
site to `.marrow.typ`'s own read of it, functions and all — you never lose the
closure over whatever the source captured.

### Feed config

What `feed(...)` builds and validates, and what every source's `cfg` argument
is:

| Field | Type | Required | Default |
| --- | --- | --- | --- |
| `title` | `str`, non-empty | yes | — |
| `base-url` | `str`, absolute (a scheme, e.g. `https://`) | yes | — |*
| `sources` | array of functions, at least one | yes | — |
| `path` | `str` | no | `"feed.xml"` |
| `author` | `str` | no | `"Rheo"` |
| `subtitle` | `str` or `none` | no | `none` |
| `format` | `"atom"`, `"rss"`, `"json"`, or `"ics"` | no | `"atom"` |
| `content` | `"html"`, `"xhtml"`, `none`, or `auto` | no | `auto`: `none` for `"json"` and `"ics"`, `"html"` otherwise |
| `limit` | positive integer or `none`; must be `none` for `"ics"` | no | `none` (no limit) |
| `advertise` | `bool` or `auto` | no | `auto`: `false` for `"ics"`, `true` otherwise |

`advertise: false` (the default for an `ics` feed, which feed readers do not
autodiscover; link calendars from a subscribe modal instead) still writes the feed at its `path` but leaves it out of
`.rheo/head.html`, so it is not autodiscovered. rheo's `head.html` is global to
the build, so a site with many narrow feeds (one per kind, one per course
section, calendar files) can keep them off every page and link each from the
page where it belongs, with an ordinary
`<link rel="alternate">` or a plain hyperlink to `base-url + "/" + path`. When
no feed advertises, no `.rheo/head.html` is written.

\* `base-url` does double duty: besides prefixing an entry's `page` into an
absolute URL, it is emitted as the feed's own
`<link rel="alternate">` — the site a reader "visits" from a subscription,
distinct from `rel="self"`, which is the feed file itself.

`content` governs what an entry's `<content>` element resolves to: `"html"`
and `"xhtml"` both splice in the entry's own `page` via rheo's
`<rheo-content>` transclusion (`"xhtml"` wraps it in the XHTML content model
Atom's `type="xhtml"` requires); `none` skips `<content>` entirely. A
`summary`, where an entry supplies one, is always emitted — alongside
`<content>` rather than instead of it, which Atom permits and readers use for
list previews. `<rheo-content>` and rheo's
other build-time control assets are rheo's own contract, not this package's —
see [rheo.ohrg.org](https://rheo.ohrg.org) for that half.

## Three formats, and what does not transfer between them

`format` picks the serializer: `"atom"` emits Atom 1.0, `"rss"` emits RSS 2.0,
`"json"` emits JSON Feed 1.1. One project can register the same sources at
three paths and get all three, from one `configure(...)` call:

```typst
#import "@rheo/feeds:0.1.3": feed, configure, spine

#let posts = spine(filter: e => e.handle.starts-with("posts:"))

#configure(feeds: (
  feed(path: "feed.xml", title: "My Site", base-url: "https://example.com", sources: (posts,)),
  feed(path: "rss.xml", title: "My Site", base-url: "https://example.com", sources: (posts,), format: "rss"),
  feed(
    path: "feed.json",
    title: "My Site",
    base-url: "https://example.com",
    sources: (posts,),
    format: "json",
    content: none,
  ),
))
```

Every page's `<head>` then carries one autodiscovery `<link>` per feed, each
with its own type — `application/atom+xml`, `application/rss+xml`,
`application/feed+json`.

The entry model is shared, but the formats are not equivalent, and the
differences are mappings rather than omissions:

- **RSS has one date per item.** Atom's `published`/`updated` distinction has no
  RSS slot, so `pubDate` takes `published` when present and `updated`
  otherwise. The channel's `lastBuildDate` carries the newest `updated`.
- **RSS's own `<author>` element must hold an email address.** This package's
  `author` is a plain name, so it goes in `<dc:creator>` — a name in
  `<author>` produces a feed validators reject. It is emitted on every item,
  because RSS has no channel-to-item author inheritance the way Atom does.
- **`content: "xhtml"` is Atom-only**, being Atom's own `type="xhtml"` content
  model. Pairing it with another format fails the build rather than being
  quietly reinterpreted.
- **JSON Feed is summary-only for now**, and this is a rheo limitation rather
  than a package one: `<rheo-content>` transclusion has no JSON-safe encoding,
  so there is no way to put a page's compiled HTML inside a JSON string
  without either breaking the JSON or leaving the placeholder unresolved.
  JSON therefore carries no content, and `content` defaults to `none` for it;
  an explicit non-`none` value fails the build rather than silently dropping
  your content. Tracked in the rheo repo as bead `rheo-rheo-content-json-vxv`.
- **Only Atom keeps a full-text entry's relative URLs working.** A transcluded
  body is full of URLs written to resolve against the page's own host — a
  `./sibling.html` link, a `/static/img/x.png` image, the `ideas/<slug>.html`
  permalinks `@rookery/core` generates. A reader resolves those against ITS
  host, so without a base every one of them lands somewhere else, silently, and
  invisibly to the author who only ever sees the page. Atom's `<content>`
  therefore carries `xml:base` set to the ENTRY'S OWN url — not `base-url`,
  because a relative link in a page at `posts/deep/three.html` is relative to
  that directory. Since `xml:base` supplies scheme and authority too, the
  root-relative image resolves as well.

  **RSS gets nothing here, and cannot.** RSS 2.0 has no base mechanism, and
  `<description>` holds escaped HTML with no XML infoset to attach one to.
  Fixing it would mean parsing and rewriting the transcluded HTML, which this
  package does not do. A full-text RSS feed's relative URLs are broken in a
  reader; use Atom if that matters. JSON Feed carries no content at all today,
  so the question does not arise there.

- **A `guid`'s `isPermaLink` is `false` when an entry's `id` is not a URL** —
  rookery-sourced ids like `idea:beta` are the common case. This is why an `id`
  need not be a URL at all; a reader would otherwise try to follow it.

## Calendars

`format: "ics"` writes an iCalendar file (RFC 5545) a calendar application can
subscribe to. An entry needs `updated` (or `published`, which stands in for it),
since that becomes each component's `DTSTAMP`; an entry with neither is skipped
even when its `calendar` has a `start`. An ics feed takes no `limit`, because
entries are ordered by when they were posted, not when they happen. An entry's
`calendar` holds a JSCalendar object (RFC 8984); the serializer lowers each one to a `VTODO` (`@type: "Task"`) or a `VEVENT`
(`@type: "Event"`), and a `Group` to one component per entry. Entries without
a `calendar` are skipped; Atom, RSS and JSON ignore the field. Like JSON, an
ics feed requires `content: none`, which is its default. Any other `@type`, a `priority` outside
0-9, an Event with no `start`, a Task `progress` or Event `status` outside its
JSCalendar values, a recurrence rule with no `frequency`, and a recurrence rule
or override key with no lowering below, a Group entry with no `uid`, and a `UID` shared by two components each fail the build, naming the entry or the `UID`.

| JSCalendar | iCalendar |
| --- | --- |
| `uid` | `UID` (default: the entry's `id`) |
| `title` | `SUMMARY` (default: the entry's title) |
| `description` | `DESCRIPTION` (default: the entry's `summary`, not for Group entries) |
| `start` | `DTSTART` |
| `due` (Task) | `DUE` |
| `duration` (Event) | `DURATION`, verbatim; `PT0S` is omitted |
| `showWithoutTime: true`, or a value with no time | dates written `;VALUE=DATE:YYYYMMDD` |
| otherwise | floating `YYYYMMDDTHHMMSS`; a `Z` value stays UTC |
| `timeZone` | `;TZID=<zone>` on `DTSTART`, `DUE`, `RECURRENCE-ID` and `EXDATE`; a UTC-like zone (`UTC`, `Etc/UTC`, `GMT`, `Etc/GMT`, `Zulu` and their aliases) writes those as UTC `...Z` with no `TZID`; a Group's own `timeZone` is not inherited, so each entry names its own |
| `recurrenceRules[]` | one `RRULE` each: `FREQ`, `INTERVAL`, `BYDAY` (`nthOfPeriod` as a prefix, e.g. `-1FR`), `BYMONTHDAY`, `BYMONTH`, `BYHOUR`, `BYMINUTE`, `UNTIL` (UTC when `until` ends in `Z`; a local `until` is floating without a `timeZone`, written as UTC for a UTC-like zone, converted to UTC for `Etc/GMT±N`, and a build failure for any other zone), `COUNT`, `WKST` |
| `recurrenceOverrides` key -> `{excluded: true}` | `EXDATE` in `DTSTART`'s form |
| `recurrenceOverrides` key -> other patch | a second component with the same `UID` and `RECURRENCE-ID`, carrying the patched `start`, `duration`, `title`, `locations` |
| `relatedTo` | `RELATED-TO;RELTYPE=PARENT` for `parent`, `CHILD` for `child`, `SIBLING` for any other relation; plain `RELATED-TO` when none is set |
| `@type: "Group"` | each of `entries` lowered on its own, with the Group's `title` added to its `CATEGORIES` and the Group's `uid` as `RELATED-TO;RELTYPE=PARENT` unless it names a parent; each entry must have its own `uid`. The Group's `uid` appears only as that parent reference: no component carries it, and clients ignore the dangling reference |
| `priority` | `PRIORITY`, omitted when 0 |
| `progress` (Task) | `STATUS`: `NEEDS-ACTION`, `IN-PROCESS`, `COMPLETED`, `CANCELLED`; `failed` is `CANCELLED` |
| `status` (Event) | `STATUS`, upper case |
| `keywords` | one `CATEGORIES` line (default: the entry's `categories`) |
| `locations` | `LOCATION`, names joined with `, ` |
| `participants` | `ATTENDEE;CN=<name>`, `mailto:<email>` when there is an email, else `urn:x-feeds:<id>` |
| `created` / `updated` | `CREATED` / `LAST-MODIFIED` (UTC) |
| keys containing `:` | dropped, including inside recurrence rules and override patches |

The envelope is `VCALENDAR` with `PRODID:-//rheo//feeds//EN` and
`X-WR-CALNAME` set to the feed title; the entry's URL is `URL`. Every
component needs a `DTSTAMP` and Typst has no clock, so it is the entry's
`updated`, which RFC 5545 section 3.8.7.2 permits for a calendar without
`METHOD`. Lines end in CRLF, TEXT values are escaped, and lines are folded at
75 octets.

No `VTIMEZONE` is written: RFC 5545 asks for one per `TZID`, but Google
Calendar, Apple Calendar and Thunderbird all resolve an IANA zone name without
one. Recurrence is not expanded; calendar applications do that.

RFC 5545 requires `UNTIL` to be UTC when `DTSTART` has a `TZID`, and Typst has
no time-zone rules to convert a local `until` in an arbitrary zone, so a
recurrence rule with a local `until` in such a zone fails the build: end the
`until` in `Z`, or use `count`.

A subscription URL is usually offered as `webcal://` rather than `https://`;
the file itself is served as `text/calendar`.

## The built-in `spine()` source

`spine(filter: none, select: none)` reproduces what the retired Rust generator
did by default: every vertebra in the spine is a candidate entry. `filter`,
when given, is a predicate over the spine entry (`handle`, `path`, `title`),
run before anything else — `demo/`'s posts feed narrows to one directory this
way, depth-independent because the check is against the handle, not the
path:

```typst
feed(
  path: "feed.xml",
  title: "Feeds Demo — Posts",
  base-url: "https://demo.example.org",
  sources: (spine(filter: e => e.handle.starts-with("posts:")),),
)
```

Each entry's `title` prefers the vertebra's own authored `#set
document(title: ...)` over the filename-derived fallback rheo's spine data
otherwise carries. `published` and `updated` both come from that same
vertebra's `#set document(date: ...)`, and `categories` from its `keywords`.
`select`, when given, is passed through to every entry from this source
unchanged. A vertebra with no `#set document(date: ...)` of its own, and
nothing else supplying a date, yields an entry with neither `published` nor
`updated` — dropped by the skip rule above, which is how a cover page or index
falls out of a spine-sourced feed. See "Migrating" below for what this
replaces.

## Sourcing from another package: the `ideas(tags:)` recipe

Reach for this first whenever the data you want to syndicate already has a
synchronous accessor — a function you can call, right now, that hands back an
array. `@rookery/core`'s (formerly `@rheo/rookery`'s) `ideas(tags:)` is
exactly that. The worked example below shows the pattern:

```typst
#import "@rheo/feeds:0.1.3": feed, configure, spine
#import "@rookery/core:0.1.0": ideas

// rookery's `href` is depth-relative; this source runs at bundle root, where
// the ambient handle is not the site root, so the leading `../` run has to go.
#let root-relative(h) = {
  let out = h
  while out.starts-with("../") { out = out.slice(3) }
  out
}

#let from-ideas(tags: none, match: "any") = cfg => (
  ideas(tags: tags, match: match)
    .filter(e => e.href != none and e.created != none)
    .map(e => (
      id: e.id,
      title: e.text,
      // rookery calls it `href`; the feeds entry model calls it `page`.
      page: root-relative(e.href),
      // rookery has NO `updated` field — an Atom entry requires one, so
      // `created` feeds both.
      updated: e.created,
      published: e.created,
      summary: e.body,
      categories: e.tags,
    ))
)

#configure(feeds: (
  feed(
    path: "notes.xml",
    title: "Feeds Demo — Notes",
    base-url: "https://demo.example.org",
    author: "The Rookery",
    content: "html",
    sources: (from-ideas(tags: "note"),),
  ),
))
```

Neither package imports the other, in either direction. `ideas()` is
rookery's own public API, called here by the *project*; `from-ideas` is
nothing more than a plain function shaped `cfg => (entries)`, the same shape
every source has, and `@rheo/feeds` never sees `@rookery/core` at all. The
parentheses wrapping the `.filter(...).map(...)` chain are load-bearing, not
decorative: written across several lines without them, the chained calls fall
outside the `#let`'s single expression and back into markup, which renders as
a literal paragraph of code rather than binding a function.

The `.filter(...)` ahead of the `.map(...)` matters too. It drops any note
with no minted page or no date before it ever becomes a candidate entry — the
same skip rule `resolve-entries` enforces on every source's output, just
applied a step earlier here, so an unminted or undated note never reaches
`@rheo/feeds`'s own validation at all.

Two details in that recipe are the kind you only find by building it, and both
generalise beyond rookery.

**The two packages spell the same thing differently.** A rookery row calls the
minted page `href`; the entry table above calls it `page`. Reshaping one
vocabulary into the other is the *project's* job — it is what a source function
is for — but getting it wrong is not caught until build time, and the error
(`dictionary does not contain key "page"`) names the key you asked for rather
than the one that exists. Read the accessor's own documented row shape rather
than assuming it matches this table.

**A minted page's content CAN be syndicated, as of rheo 0.6.0.** This used to
be the package's sharpest limitation and it no longer is. A rookery note's page
is an `#asset(...)` rather than a compiled vertebra, and `<rheo-content>` once
transcluded only vertebrae — asking for content anyway failed the build with
`<rheo-content> references unknown page 'ideas/alpha.html'; available output
paths include: ...`, listing only the real pages. On 0.6.0 the same
`content: "html"` compiles clean and each entry carries the note's real body,
with no literal placeholder anywhere in the output. The `notes.xml` this
recipe used to build, back when this repo carried a working copy of
`@rookery/core` to demo against, did exactly this.

Give such a feed a `summary` as well and it carries both: a reader showing
summaries gets rookery's plain-text `body`, one showing content gets the note.
Atom permits the pair.

On a rheo BELOW 0.6.0 none of this holds, and the failure is silent rather than
loud — which is what this package's own floor guard refuses to let happen. See
"Requirements".

This generalises past rookery: anything with its own array-returning
accessor — another package's registry, a hand-rolled list of dictionaries,
`query()` over your own beacons — becomes a source the same way, wrapped in a
few lines that reshape its fields into the entry table above. Reach for the
beacon protocol below only when there is no such accessor to call.

## The `<feeds:item>` beacon protocol

This is the fallback, not the first thing to reach for: use it when the data
has no `ideas()`-style accessor to call — an arbitrary hand-authored page with
no registry behind it, or a package that holds its own data but exposes no
synchronous function for `@rheo/feeds` (or anything else) to call into.

The protocol is a label. Emit `#metadata((...)) <feeds:item>` anywhere in
the bundle, with the metadata value shaped as an entry (the table above).
rheo compiles a whole project in one pass, so `items()` sees every beacon in
the bundle, not only the vertebra currently calling it:

```typst
#metadata((
  id: "idea:etal",
  title: "Et al.",
  page: "notes/etal.html",
  published: datetime(year: 2026, month: 1, day: 1),
  updated: datetime(year: 2026, month: 1, day: 2),
  categories: ("note",),
)) <feeds:item>
```

`item(...)` is the same thing without hand-writing the metadata dict:

```typst
#import "@rheo/feeds:0.1.3": item

#item(
  title: "Et al.",
  page: "notes/etal.html",
  published: datetime(year: 2026, month: 1, day: 1),
  updated: datetime(year: 2026, month: 1, day: 2),
  categories: ("note",),
)
```

and `items(filter:, label-name:)` is the source that reads them back:

```typst
feed(..., sources: (items(),))
```

The label is `feeds:item` by default; pass a matching `label-name` to both
`item(...)` and `items(label-name: ...)` to use one of your own. `filter`,
when given, is a predicate over the parsed value — the dict — not over the
beacon itself. Every beacon `items()` finds is validated on the spot: a value
that isn't a dictionary, or a dictionary with no non-empty `title`, fails the
build naming the label and what was found, rather than being silently
dropped.

`@rookery/core` (formerly `@rheo/rookery`, now published from its own
repository, `freecomputinglab/rookery`) was the first emitter this package's
docs pointed to, and an OPT-IN one: with `#show: rookery.with(syndicate:
true)` its `.marrow.typ` attaches a `<feeds:item>` beacon to each minted note
page, carrying that note's id, title, page, dates and tags. It costs a
project that never asks for it nothing.

That does not make the beacon the recommended path to a rookery feed. The
`ideas(tags:)` recipe above goes through the accessor directly, because
rookery HAS an accessor and calling it beats querying for what it emitted.
The beacon earns its place where no such accessor exists — which is exactly
why rookery offers both and defaults to neither.

## The subscribe modal

Everything above mints a feed file. This is the one part of the package that
puts anything on a page — a button, and the `<dialog>` it opens, offering a
reader the feed you just built.

```typst
#import "@rheo/feeds:0.1.3": feeds-modal, mail-icon, calendar-icon

#feeds-modal(
  feed-desc: [Pull each new post into an #link("https://aboutfeeds.com")[RSS/Atom reader].],
  options: (
    (
      icon: mail-icon(),
      label: "Newsletter",
      href: "mailto:news@example.org?subject=subscribe",
      desc: [To subscribe, email #strong[news\@example.org] with #strong[subscribe] in the subject line.],
    ),
    (
      icon: calendar-icon(),
      label: "Calendar",
      href: "webcal://example.org/todos.ics",
      desc: [Subscribe in your calendar app.],
    ),
  ),
)
```

Call it once, wherever the trigger belongs — a site header, usually. It returns
the button and the dialog as SIBLINGS in that order, never nested, so your own
stylesheet can position the trigger without the dialog inheriting the header's
layout or typography.

**The Atom option is pregiven.** It is always the first entry in the list, and
no argument removes it: a feeds package whose modal can omit the feed is
offering the wrong thing. `feed-path` (default `"/feed.xml"`), `feed-label`
(default `"Atom feed"`) and `feed-desc` re-word and re-target it, which is all
a project normally wants.

Everything else goes through `options:`, an array rendered after the Atom entry
in array order. Each is a dictionary:

| Key | Type | Required | Notes |
| --- | --- | --- | --- |
| `label` | `str`, non-empty | yes | the option's own name |
| `href` | `str`, non-empty | yes | `mailto:`, a URL, anything |
| `icon` | `content` | no | `mail-icon()`, `calendar-icon()`, `atom-icon()`, or your own |
| `desc` | `content` | no | arbitrary markup — bolded addresses, links |

`icon` and `desc` are CONTENT rather than strings, which is the point: a mail
option usually wants its address bolded and its instructions written as prose,
and a string could carry neither. A malformed entry fails the build naming the
index it sits at rather than rendering an empty row.

The remaining arguments: `button-label` and `button-title` (both `"Subscribe"`),
`icon-size` (`18`), `id` (`"subscribe-dialog"`), and the two escape hatches
`styles` and `script`, described next. `atom-icon(size:)`, `mail-icon(size:)` and `calendar-icon(size:)`
are exported alongside `feeds-modal` so an `options:` entry has something to put
in its `icon`.

The `webcal://` href is the same URL as the `format: "ics"` feed's path with its
scheme replaced.

### Why this package still ships no bundle

A reader arriving from `@rookery/search` will expect the modal's CSS and JS
to come from a `[tool.rheo.html]` bundle in `typst.toml`, the way that package
ships its own. This one deliberately has no bundle at all, and the modal carries
its `<style>` and `<script>` inline in the content it returns.

The reason is that a bundle is not opt-in. rheo injects an imported package's
bundle into every consumer of that package, whether or not that consumer uses
the feature — and, worse, rheo only auto-injects a project's implicit
`style.css`/`index.js` while NO imported package declares a bundle of its own.
Adding one here would silently strip the default assets from every project that
imports `@rheo/feeds` for `configure(...)` and had not named its own assets in
`rheo.toml`. Emitting inline instead means a project that never calls
`feeds-modal` produces exactly the output it produced before this function
existed — which `demo/check.sh` pins directly, by asserting that the demo's
`posts/one.html` carries no modal markup, no stylesheet and no script.

Pass `styles: false` or `script: false` to suppress either, for a project that
would rather write its own. With `script: false` the dialog still closes on
Escape and on its own ✕ button — those are `<dialog>` and
`<form method="dialog">` behaviour, needing no script — but nothing opens it.

### Theming

The default rules sit in `@layer feeds-modal`. Unlayered CSS beats layered CSS
whatever the source order, so your own plain `.subscribe-dialog { ... }` wins
without `!important` and without depending on where your stylesheet is linked.

For smaller adjustments, set the custom properties instead:
`--feeds-modal-fg`, `--feeds-modal-muted`, `--feeds-modal-border`,
`--feeds-modal-accent`, `--feeds-modal-hover`, `--feeds-modal-backdrop`,
`--feeds-modal-shadow`, `--feeds-modal-font`, `--feeds-modal-small`. Each falls
back to a neutral default, so setting none of them still looks deliberate.

The TRIGGER is deliberately under-styled — the button reset every project needs,
and nothing else. Positioning and typography are left to you, because the sites
this was lifted from genuinely disagree: one absolutely positions the trigger
against a centred title, the others run it as uppercase mono in a flex row. A
package guessing between those would be wrong more often than right.

The class names are `subscribe-btn`, `subscribe-dialog`,
`subscribe-dialog-close-form`, `dialog-close`, `subscribe-options`,
`subscribe-option`, `subscribe-option-link` and `subscribe-option-desc`.

## Per-entry overrides: no more `rheo-feed-title`/`rheo-feed-updated`

The retired generator let a vertebra override its own feed title or timestamp
with `rheo-feed-title`/`rheo-feed-updated` document variables, read back by
the plugin per output. There is no equivalent variable here — the same effect
comes from composing a small function over a built-in source (`spine()`,
`items()`, or any other) rather than annotating the page itself:

```typst
#import "@rheo/feeds:0.1.3": feed, configure, spine

#let with-overrides(s) = spine()(s).map(e => if e.page == "a.html" {
  e + (title: "Override", updated: datetime(year: 2026, month: 6, day: 1))
} else {
  e
})

#configure(feeds: (
  feed(
    path: "feed.xml",
    title: "My Site",
    base-url: "https://example.com",
    sources: (with-overrides,),
  ),
))
```

`e + (..)` merges just the keys being overridden into the entry `spine()`
already built for that page — every other field (`published`, `categories`,
`author`, ...) passes through untouched. This composes with any source, not
only `spine()`, and needs no `#set document` on the overridden page at all.
See `verify/override/` for a working fixture — its `content/index.typ` is
this exact pattern, adjusted only to that fixture's own page names.

## Migrating from the retired Rust feed generator

`@rheo/feeds` pins parity against the Rust Atom generator retired from rheo
core (`rheo/crates/html/src/feed.rs`), but it is not a drop-in replacement.
Every `[html]` key and per-vertebra variable the old generator read has a home
here, but a few things are deliberate simplifications or genuine fixes, not
oversights.

### Config keys

| Retired (`rheo.toml`) | Here |
| --- | --- |
| `[html] feed_base_url` | the feed config's `base-url` |
| `[html] feed_title` | `title` |
| `[html] feed_author` | `author` |
| `[[html.feed_include]]` | no longer needed — a source already lists exactly what it lists |

### Per-vertebra variables

| Retired (`#let` in a vertebra) | Here |
| --- | --- |
| `#let rheo-feed-title = "..."` | the entry's `title` — usually `#set document(title: ...)`, which `spine()` reads back |
| `#let rheo-feed-updated = "..."` | `#set document(date: datetime(...))`, or a composed override — see "Per-entry overrides" above |
| `#let rheo-feed-exclude = true` | omit the page from every source's selection, or leave it undated — either drops it from the feed |

**`title` is required, with no fallback chain.** The retired generator fell
back from an explicit title, to the HTML spine's own title, to the project's
directory name. `feed(...)` here panics instead
(`@rheo/feeds: feed's \`title\` must be a non-empty string.`) — a deliberate
simplification someone migrating will come looking for, not a gap. See
`verify/no-title/` for a fixture that pins exactly this failure.

**An undated entry is dropped, not dated.** Atom requires `<updated>` (RFC
4287 §4.2.15), and Typst has no way to stat a compiled output file, so the
retired generator's mtime fallback has no equivalent here: a `spine()` entry
with no `#set document(date: ...)` — and no `published`/`updated` from
anywhere else — is silently excluded from the feed rather than timestamped
some other way. This doubles as the replacement for `rheo-feed-exclude`
above: an undated cover page or index simply never becomes a candidate entry.

**`<published>` is a genuine addition, not parity.** The retired generator
never emitted `atom:published` at all, mapping a page's date onto
`atom:updated` only. Here, an entry with a `published` value gets both
elements, with their own distinct values when they differ — see "Per-entry
overrides" above for a fixture where they do.

**`datetime.today()` is a trap.** It resolves to whatever date the build
happens to run on, so a vertebra dated with it produces a feed timestamp that
changes on every build — every reader re-surfaces that entry as "updated" on
every deploy, forever. Write a literal `datetime(year: ..., month: ...,
day: ...)` for a post's own `#set document(date: ...)` instead.

**A string date is rejected outright.** `rheo-feed-updated` took one; this
does not. `updated: "2026-01-01"` fails the build naming the field, rather
than being parsed on your behalf — the same reasoning as the trap above, since
a package guessing at a date format is a package getting it wrong quietly.

**Within one date, entries keep their source's order.** Dates from `spine()`
are day-granular — one `#set document(date: ...)` per vertebra — so two posts
published on one day are common, and the feed lists them in the order the
source produced them rather than reversing them. Where that matters, give the
two posts distinct dates rather than relying on source order.

## Local development

Pure Typst, no build step: `typst.toml`'s entrypoint points straight at
`src/lib.typ`, so editing `src/` takes effect immediately — no `dist/`, no
copy step to forget to re-run.

The demo and `verify/` need no cache link: their `rheo.toml` files point
`[packages.rheo] path` at this checkout. A separate project that wants to use
this checkout links the namespace view once per machine, from `packages/`:

```sh
just namespace-view   # builds .namespace/rheo/<name>/<version>, prints its path
ln -s "$PWD/.namespace/rheo" ~/.cache/typst/packages/rheo
```

Typst looks for `@rheo/feeds:<version>` at `rheo/feeds/<version>/`, and the
repo keeps each package flat at `<name>/`, so the view's symlink farm supplies
the version directory. Link the whole view, not this package on its own, and
re-run `just namespace-view` after a version bump.

No package-specific devShell either: this repo's own root `flake.nix`/
`.envrc` already provide `just` and `typst`, and direnv finds them by walking
up from anywhere under this directory.

## Demo

`demo/` is a runnable proof of this package's headline capability: a project
building an Atom feed from a subset of its own site, with each entry's full
page content transcluded in.

- `feed.xml` — the three dated posts under `demo/content/posts/`, selected by
  filtering the spine on each vertebra's handle (the `spine()` example
  above). One of them (`posts/deep/three.typ`) is nested a directory deep, to
  show the entry model doesn't care.

The demo does not pin a MINTED (rather than compiled) page being transcluded
into a feed entry. The worked example of a feed sourced through `ideas(tags:)`
from `@rookery/core` is in "Sourcing from another package" above.

`demo/rheo.toml` sets `[packages.rheo] path` to this checkout's `packages/`
directory, so the demo builds the in-tree `@rheo/feeds`, released or not.

Needs the same rheo >= 0.6.0 the PACKAGE needs — see "Requirements" at the top
for the floor and the evidence; it is not a constraint peculiar to this demo.
Below the floor the package's own guard fails the compile, so `rheo compile demo`
on an older rheo reports the version problem rather than the demo appearing to
half-work. With a rheo at or above the floor on `PATH`:

```sh
rheo compile demo   # from the package root — or: just demo
./demo/check.sh     # asserts on the output — or: just check
```

OBSERVED (rheo 0.6.0, this package's own build — `just check` prints
`demo OK`): the feed compiled to valid, non-empty Atom. Every page's
`<head>` — the root vertebra and every nested one alike — carried the feed's
autodiscovery `<link rel="alternate" type="application/atom+xml">` tag,
minted once as `.rheo/head.html` and spliced into every page rheo compiled,
not just the one vertebra that called `configure(...)`. `feed.xml`'s posts
are compiled vertebrae, so each entry's `<content>` was resolved to the real
escaped HTML of its page (carrying an `xml:base` set to the entry's own URL,
not the site root — needed for `posts/deep/three.typ`'s relative link to its
sibling to resolve at all) and retained no `<rheo-content>` placeholder.

## Verify

Like the demo, every fixture's `rheo.toml` points the `rheo` namespace at this
checkout's `packages/` directory, so `demo/` and `verify/` build the in-tree
version of this package, released or not.

`verify/` pins the parity cases that `demo/` above cannot exercise without changing
what that demo demonstrates: a `feed(...)` call missing `title` (must fail the
build), a project that imports the package but never calls `configure(...)`
(must mint nothing), and per-entry overrides composed over `spine()` (see
"Per-entry overrides" above). `demo/check.sh` itself pins the rest of the
matrix — feed/entry authorship, the feed title doubling as the autodiscovery
link's own `title=`, autodiscovery on every page, entry URL correctness, an
excluded page still being built, and an entry's timestamp tracking its own
`#set document(date: ..)`. The `id`-is-not-a-url exception a rookery-sourced
entry takes (row 6) is no longer exercised here now that `demo/` ships only
`feed.xml` — see "Sourcing from another package" above for where that half
of the recipe lives on.

Same rheo >= 0.6.0 floor as `demo/` above, for the same reason — it is the
package's floor, not the fixtures'. MEASURED on 0.5.2 with the guard removed:
rows 4 (`no-title`) and 7 (`no-configure`) still passed, because both are pure
Typst with no feed minted, while `override` failed with the unhelpful
`could not find b.html's entry` — the beacon's absence surfacing three layers
from its cause. With the guard in place the same run names the version instead.

```sh
just verify   # builds its own fixtures — some of them are SUPPOSED to fail
```

`verify/EXPECTED.md` records the observed output of every row in the matrix,
row by row.
