// Unit fixture for the entry model, feed config, and `resolve-entries` in
// `/src/lib.typ`. No runner and no JS: `assert`/`assert.eq` fail the compile
// with a line number, and a passing compile is the green light.
//
// Run with `just test` from `feeds/0.1.3`.
//
// SCOPE: this bead lands data modelling only — no concrete source, no XML
// serialization, no `.marrow.typ` — so this fixture covers exactly that:
// `feed(...)`'s validation and defaults, and `resolve-entries`'s normalise
// -> sort -> dedupe -> limit pipeline, including the skip rule for entries
// with neither `published` nor `updated`.
//
// PANICS ARE NOT ASSERTABLE in Typst, so the invalid-input paths are only
// documented here, not exercised:
//   - `feed(...)` panics on: empty/missing `title`; empty/missing
//     `base-url`; a `base-url` with no scheme (e.g. "example.com"); an empty
//     `sources`; a non-function `sources` entry; a `content` other than
//     "html"/"xhtml"/none; a `path` that is not a non-empty string; an
//     `author` that is not a non-empty string; a `subtitle` that is neither a
//     string nor none; a `limit` that is not a positive integer or none
//     (`limit: 0` used to empty the feed silently, `limit: -1` to drop its
//     oldest entry); a `limit` on a `format: "ics"` feed (entries are ordered
//     by posting time, so a cut would keep the wrong events); a `format`
//     other than "atom"/"rss"/"json"/"ics"; a
//     `content: "xhtml"` paired with a non-atom `format` (xhtml is Atom's own
//     content model); a `format: "json"` without `content: none` (JSON Feed
//     content needs a JSON-safe `<rheo-content>` encoding rheo lacks, so a
//     json feed is summary-only and must say so).
//   - `ics(...)` panics on: a Group entry with no `uid`; two base components
//     sharing a `UID`.
//   - the ONE non-empty-title rule (`_expect-title`) panics wherever a title
//     arrives from outside the package — a source's entry, an
//     `<feeds:item>` beacon read by `items()`, or an `item(...)` call — when
//     that title is neither a string nor content, or flattens to "". All
//     three sites share the checker, so the rule cannot differ between them.
//   - `resolve-entries` (via `_normalize-entry`) panics on: a non-dictionary
//     entry from a source; an entry with
//     neither `url` nor `page`; a `categories` that is not an array, or an
//     array holding a non-string (`categories: "note"` used to emit one
//     `<category>` per LETTER, silently); a `published` or `updated` that is
//     neither a datetime nor none — a STRING date especially, since the
//     retired `rheo-feed-updated` variable this package's readme migrates
//     from took one, and an unchecked string used to die inside `_rfc3339`
//     instead; a `url` that is RELATIVE (it used to reach `<link href>`
//     verbatim, silently) or not a string; a non-string `id`, `page` or entry
//     `author`; a `select`/`summary` that is neither a string nor none.
//   - `ics` panics when a recurrence rule in a zoned object (a `timeZone`
//     that is neither UTC-like nor `Etc/GMT±N`) has a local `until`: RFC 5545
//     wants UTC there and Typst has no zone rules to convert it.
//   - `ics` panics on an Event with no `start`, a Task `progress` outside
//     the five JSCalendar values, an Event `status` outside confirmed,
//     tentative, cancelled, and a recurrence rule with no `frequency`.
//   - `resolve-entries` panics when a source's return value is not an array.
//   - `items()` panics (at query time) on a `<feeds:item>` (or custom
//     `label-name`) beacon whose value is not a dictionary. Its beacon
//     `title` is checked by the shared rule above.
//   - `_mint-plan` panics when two feeds in its input share the same `path`.
//   - `configure`/`emit`/`_mint-plan` panic when `feeds` is not an array, or
//     is an array holding a dictionary that did not come from `feed(..)` —
//     which used to surface at the bundle root as `dictionary does not contain
//     key "sources"`, with no page or line behind it.
//
// `_mint-plan` itself IS testable here, unlike `emit`/`.marrow.typ`: it
// returns plain `(path, data)` pairs rather than minting with `#asset(...)`
// — see its own doc comment in `/src/lib.typ` — so it needs no bundle target
// and nothing calling it here ever gets shown/laid out. `emit(...)` calls
// `#asset(...)` directly and so is only exercisable under a real rheo build
// (this fixture compiles to `--format pdf`, where `asset` bails if shown).

#import "/src/lib.typ": _rheo-ctx, _clean-page, _too-old-ctx, _mint-plan, _plain-text, _rfc822, atom, calendar-icon, feed, item, items, ics, json-feed, resolve-entries, rss, spine

// ---- _clean-page — no double slash whichever way a source spells `page` ---
#assert.eq(_clean-page("two.html"), "two.html")
#assert.eq(_clean-page("/two.html"), "two.html")
#assert.eq(_clean-page("./two.html"), "two.html")

// ---- _plain-text — flatten CONTENT titles (the metadata beacon's own
// shape, and any hand-written source forwarding `document.title`) to plain
// strings, passing a plain string straight through. See `/src/lib.typ`'s
// own doc comment on `_plain-text` for the MEASURED content shapes this
// covers `c.text`/`c.children`/`c.body`/space-like leaves.
#assert.eq(_plain-text(none), "")
// A plain string passes through unchanged — no content involved at all.
#assert.eq(_plain-text("Plain Str"), "Plain Str")
// A single-word bracket title is one `text` leaf — the `c.text` field path.
#assert.eq(_plain-text([Word]), "Word")
// A multi-word bracket title with markup is a `sequence` of
// `text`/`space`/`emph` children — the `c.children` recursion path, and
// `emph`'s own `c.body` recursion nested inside it. This is the exact
// fixture the bead itself names.
#assert.eq(_plain-text([Two, #emph[emphatically]]), "Two, emphatically")
// A run of markup with an explicit paragraph break — `parbreak` is one of
// the space-like leaves that flattens to a single " ".
#assert.eq(_plain-text([Para one

Para two]), "Para one Para two")
// An apostrophe or quote typed inside markup is its OWN `smartquote` element,
// not part of the surrounding `text` node, and it carries only a `double`
// field. Before it had a branch of its own it fell to the final `else` and
// flattened to "" — DELETING the character: a real title authored as
// `[Mladen Dolar: What's in a Name?]` came out as "Whats in a Name?".
#assert.eq(_plain-text([It's a test]), "It's a test")
#assert.eq(_plain-text([She said #emph[hello] to "everyone"]), "She said hello to \"everyone\"")
// A title that is CONTENT but carries no text at all (just a space)
// flattens to "" once trimmed — this is what `_normalize-entry`'s own
// non-empty check relies on to still catch an effectively-empty title.
#assert.eq(_plain-text([ ]), "")

// `feed(...)` requires at least one source (panics otherwise — see the top
// comment), so every config below needs one even where its entries do not
// matter to the assertion at hand.
#let _empty-source(cfg) = ()

// ---- feed — defaults, and the trailing-slash trim on `base-url` -----------
// Two configs, two different `path`s — proves `feed(...)` is not a singleton
// and each call is independent.
#let feed1 = feed(
  path: "feed1.xml",
  title: "Feed One",
  // Trailing slash: `feed(...)` must trim it so `resolve-entries` never
  // joins a page onto a double slash.
  base-url: "https://example.com/",
  sources: (_empty-source,),
)
#let feed2 = feed(
  path: "feed2.xml",
  title: "Feed Two",
  base-url: "https://example.org",
  sources: (_empty-source,),
)
#assert.eq(feed1.path, "feed1.xml")
#assert.eq(feed2.path, "feed2.xml")
#assert.eq(feed1.base-url, "https://example.com")
// Untouched when there was nothing to trim.
#assert.eq(feed2.base-url, "https://example.org")
// Defaults: `author` "Rheo", `content` "html", `subtitle`/`limit` none.
#assert.eq(feed1.author, "Rheo")
#assert.eq(feed1.content, "html")
#assert.eq(feed1.subtitle, none)
#assert.eq(feed1.limit, none)

// The four fields validated in `feed(...)`'s returned dict pass VALID values
// through untouched — the validators annotate, they never rewrite. (Their
// invalid values panic, and a panic is not assertable here; see the top
// comment.)
#let feed-opts = feed(
  path: "opts.xml",
  title: "Opts Feed",
  base-url: "https://example.com",
  sources: (_empty-source,),
  author: "Someone",
  subtitle: "A subtitle",
  limit: 5,
)
#assert.eq(feed-opts.path, "opts.xml")
#assert.eq(feed-opts.author, "Someone")
#assert.eq(feed-opts.subtitle, "A subtitle")
#assert.eq(feed-opts.limit, 5)
// `format` defaults to atom, so every pre-existing config is unchanged, and
// carries through when set.
#assert.eq(feed1.format, "atom")
#assert.eq(
  feed(
    path: "r.xml",
    title: "R",
    base-url: "https://example.com",
    sources: (_empty-source,),
    format: "rss",
  ).format,
  "rss",
)
#assert.eq(
  feed(
    path: "j.json",
    title: "J",
    base-url: "https://example.com",
    sources: (_empty-source,),
    format: "json",
    content: none,
  ).format,
  "json",
)

// ---- path — normalized like an entry's `page`, so no feed URL doubles a
// slash and two spellings of one output file collide as they should ----------
#let _stub-path-slash(cfg) = (
  (
    title: "Any Entry",
    url: "https://example.com/any",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-path-slash = feed(
  path: "/feed.xml",
  title: "Leading Slash Feed",
  base-url: "https://example.com",
  sources: (_stub-path-slash,),
)
#assert.eq(cfg-path-slash.path, "feed.xml")
#assert(
  atom(cfg-path-slash).contains("<id>https://example.com/feed.xml</id>"),
  message: "a feed path written \"/feed.xml\" must not double the slash",
)
// `"feed.xml"` and `"./feed.xml"` name ONE output file, and now normalize to
// one string — which is what makes `_mint-plan`'s plain-equality collision
// assert catch them. (That panic itself is not assertable; see the top
// comment.)
#let cfg-path-dot = feed(
  path: "./feed.xml",
  title: "Dot Slash Feed",
  base-url: "https://example.com",
  sources: (_stub-path-slash,),
)
#assert.eq(cfg-path-dot.path, cfg-path-slash.path)

// ---- resolve-entries — normalise, the skip rule, order, id/url fill -------
//
// Four hand-written entries from one stub source:
//   "one"   — dated (published AND updated), explicit url
//   "two"   — dated (published AND updated), url built from a leading-slash
//             `page` (exercises `_clean-page` through the real pipeline)
//   "three" — PUBLISHED ONLY — must get `updated` filled from it
//   "four"  — NO DATES AT ALL — must be DROPPED by the skip rule
#let _stub-dated(cfg) = (
  (
    title: "Entry One",
    url: "https://example.com/one",
    published: datetime(year: 2026, month: 1, day: 10),
    updated: datetime(year: 2026, month: 1, day: 12),
  ),
  (
    title: "Entry Two",
    page: "/two.html",
    published: datetime(year: 2026, month: 3, day: 5),
    updated: datetime(year: 2026, month: 3, day: 6),
  ),
  (
    title: "Entry Three",
    url: "https://example.com/three",
    published: datetime(year: 2026, month: 2, day: 1),
  ),
  (
    title: "Entry Four",
    url: "https://example.com/four",
  ),
)

#let cfg-dated = feed(
  path: "dated.xml",
  title: "Dated Feed",
  base-url: "https://example.com",
  sources: (_stub-dated,),
)
#let dated = resolve-entries(cfg-dated)

// The undated entry ("Entry Four") is gone: 3 kept, not 4.
#assert.eq(dated.len(), 3)
// Newest-first: Two (Mar 5) > Three (Feb 1) > One (Jan 10).
#assert.eq(dated.map(e => e.title), ("Entry Two", "Entry Three", "Entry One"))
// `url` built from `page`, with the leading slash stripped — no double slash.
#assert.eq(dated.at(0).url, "https://example.com/two.html")
// `id` defaults to the (possibly built) `url` when a source gives none.
#assert.eq(dated.at(0).id, "https://example.com/two.html")
#assert.eq(dated.at(2).id, "https://example.com/one")
// "Entry Three" had only `published`; `updated` must be filled from it.
#assert.eq(dated.at(1).published, datetime(year: 2026, month: 2, day: 1))
#assert.eq(dated.at(1).updated, datetime(year: 2026, month: 2, day: 1))

// An entry's OWN absolute `url` passes through untouched — asserted explicitly
// rather than left implicit in the fixture above, because the check that makes
// a RELATIVE url fail runs on this same path.
#assert.eq(dated.at(2).url, "https://example.com/one")

// `limit: 2` keeps the 2 most recent, post-sort.
#let cfg-limited = feed(
  path: "limited.xml",
  title: "Limited Feed",
  base-url: "https://example.com",
  sources: (_stub-dated,),
  limit: 2,
)
#assert.eq(
  resolve-entries(cfg-limited).map(e => e.title),
  ("Entry Two", "Entry Three"),
)

// ---- ties — one date, source order preserved ------------------------------
//
// `.sorted` is stable, so `.sorted().rev()` used to reverse EQUAL keys along
// with everything else: three entries sharing a date came out ("Third",
// "Second", "First"). Day-granular dates are the norm (`spine()` reads one
// `#set document(date: ..)` per vertebra), so this is the common case.
#let _stub-ties(cfg) = {
  let d = datetime(year: 2026, month: 1, day: 1)
  (
    (title: "First", url: "https://example.com/1", updated: d),
    (title: "Second", url: "https://example.com/2", updated: d),
    (title: "Third", url: "https://example.com/3", updated: d),
  )
}
#let cfg-ties = feed(
  path: "ties.xml",
  title: "Ties Feed",
  base-url: "https://example.com",
  sources: (_stub-ties,),
)
#assert.eq(
  resolve-entries(cfg-ties).map(e => e.title),
  ("First", "Second", "Third"),
)

// Mixed dates still sort newest-first AROUND a tie group, and the tie group
// itself stays in source order: source order Feb, Jan-a, Jan-b, Mar resolves
// to Mar, Feb, Jan-a, Jan-b.
#let _stub-ties-mixed(cfg) = (
  (
    title: "Feb",
    url: "https://example.com/feb",
    updated: datetime(year: 2026, month: 2, day: 1),
  ),
  (
    title: "Jan A",
    url: "https://example.com/jan-a",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
  (
    title: "Jan B",
    url: "https://example.com/jan-b",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
  (
    title: "Mar",
    url: "https://example.com/mar",
    updated: datetime(year: 2026, month: 3, day: 1),
  ),
)
#let cfg-ties-mixed = feed(
  path: "ties-mixed.xml",
  title: "Ties Mixed Feed",
  base-url: "https://example.com",
  sources: (_stub-ties-mixed,),
)
#assert.eq(
  resolve-entries(cfg-ties-mixed).map(e => e.title),
  ("Mar", "Feb", "Jan A", "Jan B"),
)

// ---- categories — a real array survives; a bare string is rejected --------
//
// The rejection itself is not assertable (see the top comment), so this pins
// the POSITIVE half: an array of two strings arrives intact and serializes to
// exactly two `<category>` elements — the count a bare `categories: "note"`
// used to get wrong silently, emitting one per letter instead.
#let _stub-cats(cfg) = (
  (
    title: "Tagged",
    url: "https://example.com/tagged",
    updated: datetime(year: 2026, month: 1, day: 1),
    categories: ("a", "b"),
  ),
)
#let cfg-cats = feed(
  path: "cats.xml",
  title: "Cats Feed",
  base-url: "https://example.com",
  sources: (_stub-cats,),
)
#assert.eq(resolve-entries(cfg-cats).first().categories, ("a", "b"))
#assert.eq(atom(cfg-cats).matches("<category").len(), 2)

// ---- resolve-entries — dedupe by id keeps the FIRST occurrence ------------
//
// Sorting happens BEFORE deduping, so "first occurrence" of a repeated id is
// whichever copy sorted newest — here, "Dup New".
#let _stub-dup(cfg) = (
  (
    id: "dup",
    title: "Dup Old",
    url: cfg.base-url + "/dup-old",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
  (
    id: "dup",
    title: "Dup New",
    url: cfg.base-url + "/dup-new",
    updated: datetime(year: 2026, month: 6, day: 1),
  ),
)
#let cfg-dup = feed(
  path: "dup.xml",
  title: "Dup Feed",
  base-url: "https://example.org",
  sources: (_stub-dup,),
)
#let dup = resolve-entries(cfg-dup)
#assert.eq(dup.len(), 1)
#assert.eq(dup.first().title, "Dup New")

// Three copies of one id, three different dates: exactly one survives, and it
// is the newest. Pins first-wins over the sorted list with more than the two
// entries the pair above can distinguish.
#let _stub-dup3(cfg) = (
  (
    id: "trip",
    title: "Mid",
    url: cfg.base-url + "/mid",
    updated: datetime(year: 2026, month: 3, day: 1),
  ),
  (
    id: "trip",
    title: "Newest",
    url: cfg.base-url + "/newest",
    updated: datetime(year: 2026, month: 9, day: 1),
  ),
  (
    id: "trip",
    title: "Oldest",
    url: cfg.base-url + "/oldest",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-dup3 = feed(
  path: "dup3.xml",
  title: "Dup Three Feed",
  base-url: "https://example.org",
  sources: (_stub-dup3,),
)
#let dup3 = resolve-entries(cfg-dup3)
#assert.eq(dup3.len(), 1)
#assert.eq(dup3.first().title, "Newest")

// ---- spine — no rheo present, so spine-flat is empty and there's no error -
//
// This fixture runs under plain `typst compile` with no rheo, so
// `sys.inputs` carries no `rheo-context` and `spine()`'s internal
// `_rheo-ctx()` falls back to an empty spine — `entries` is `()`, `.map`
// never runs its body, and the `query()` inside `_meta` is therefore never
// actually reached. Still wrapped in `#context`, both because that's the
// real calling convention (`spine()`'s doc comment: call via
// `resolve-entries` from inside `#context { .. }`) and because `assert`
// failures inside a `context` block still fail the compile — the mechanism
// this whole fixture relies on.
#let cfg-spine = feed(
  path: "spine.xml",
  title: "Spine Feed",
  base-url: "https://example.com",
  sources: (spine(),),
)
#context {
  assert.eq(resolve-entries(cfg-spine), ())
}

// No `rheo-spine` in `sys.inputs` either, so `_rheo-ctx()` returns the
// `rheo-context` stand-in unchanged: the store merge only runs when present.
#assert.eq(_rheo-ctx(), (spine-flat: ()))

// Same, but exercising the argument-accepting shape (`filter`/`select`
// both given) — still `()` with no rheo, since `spine-flat` is empty before
// `filter` ever runs. Proves `spine(...)` itself doesn't choke on its own
// arguments; the `filter`/`select`/date-from-beacon LOGIC can only be
// exercised under a real rheo build (no way to fake `sys.inputs` here).
#let cfg-spine-args = feed(
  path: "spine2.xml",
  title: "Spine Feed 2",
  base-url: "https://example.com",
  sources: (spine(filter: e => true, select: "main"),),
)
#context {
  assert.eq(resolve-entries(cfg-spine-args), ())
}

// ---- items — beacons emitted by THIS document, read back in one pass -----
//
// `query()` sees any beacon in the SAME compile, even under plain `typst
// compile` with no rheo: one document is one introspection pass. This is
// the single-vertebra special case of the same fact rheo's own multi-
// vertebra bundle compile relies on for `spine`'s cross-vertebra
// `<rheo-meta:*>` beacons above. `item(...)` emits the beacons; `items()`
// reads them back — this also covers bead point "assert item(...)'s
// emitted beacon is picked up by items()".
#item(
  title: "Note A",
  page: "notes/a.html",
  updated: datetime(year: 2026, month: 5, day: 1),
  categories: ("note",),
)
#item(
  title: "Note B",
  page: "notes/b.html",
  updated: datetime(year: 2026, month: 5, day: 2),
  categories: ("log",),
)

#let cfg-items = feed(
  path: "items.xml",
  title: "Items Feed",
  base-url: "https://example.com",
  sources: (items(),),
)
#context {
  let all = resolve-entries(cfg-items)
  assert.eq(all.len(), 2)
  assert.eq(all.map(e => e.title).sorted(), ("Note A", "Note B"))
  // `page`/`url`, `author`, `id` were all omitted from the `item(...)`
  // calls above — proves `item(...)`'s sparse-dict emission lets
  // `_normalize-entry`'s own fallbacks (author from the feed, id from the
  // built url) still apply, rather than baking in explicit `none`s that
  // would shadow them.
  assert.eq(all.at(0).author, "Rheo")
  assert.eq(all.at(0).url, "https://example.com/notes/b.html")
  assert.eq(all.at(0).id, "https://example.com/notes/b.html")
}

// A CONTENT title survives the whole round trip: `item(...)` flattens it at the
// emitting end, `items()` reads the beacon back, and the resolved entry carries
// the plain string. This is the shape that used to be rejected outright — the
// entry model accepted `str` or `content` while `items()`/`item(...)` accepted
// `str` only, so `spine()`'s own title shape could not reach a beacon.
//
// Emitted under its OWN `label-name`, for two reasons: it must not perturb the
// `<feeds:item>` counts asserted above, and the matching-custom-label
// contract (pass the same `label-name` to both `item(...)` and `items(...)`)
// otherwise has no coverage at all.
#item(
  title: [Item #emph[Content]],
  page: "notes/c.html",
  updated: datetime(year: 2026, month: 5, day: 3),
  label-name: "units:custom-item",
)
#let cfg-items-content = feed(
  path: "items-content.xml",
  title: "Items Feed Content",
  base-url: "https://example.com",
  sources: (items(label-name: "units:custom-item"),),
)
#context {
  let one = resolve-entries(cfg-items-content)
  assert.eq(one.len(), 1)
  assert.eq(one.first().title, "Item Content")
  assert.eq(one.first().url, "https://example.com/notes/c.html")
}

// An `item(...)` with no `categories:` argument leaves the key OUT of the
// beacon entirely — the sparse-emission promise in its own doc comment — and
// the entry still arrives with `()` because `_normalize-entry` supplies that
// default downstream. So "omitted" and "empty" mean the same thing to the feed.
#item(
  title: "No Cats",
  page: "notes/nocats.html",
  updated: datetime(year: 2026, month: 5, day: 4),
  label-name: "units:nocats",
)
#let cfg-items-nocats = feed(
  path: "items-nocats.xml",
  title: "Items Feed No Cats",
  base-url: "https://example.com",
  sources: (items(label-name: "units:nocats"),),
)
#context {
  let one = resolve-entries(cfg-items-nocats)
  assert.eq(one.first().categories, ())
  assert.eq(atom(cfg-items-nocats, entries: one).matches("<category").len(), 0)
}

// `filter` over the parsed item VALUE keeps only the "note"-tagged beacon.
#let cfg-items-filtered = feed(
  path: "items-filtered.xml",
  title: "Items Feed Filtered",
  base-url: "https://example.com",
  sources: (items(filter: it => "note" in it.at("categories", default: ())),),
)
#context {
  let filtered = resolve-entries(cfg-items-filtered)
  assert.eq(filtered.len(), 1)
  assert.eq(filtered.first().title, "Note A")
}

// ---- atom — Atom 1.0 XML serialization (bead rheo-packages-serialize-yyv) -
//
// None of the stub sources below call `query()` (that's `spine()`/`items()`,
// already covered above) — so every `atom(cfg)` call here uses the default
// `entries: none` path with NO `#context` wrapper needed.

// ---- structural shape: XML decl, feed namespace, entry count --------------
#let _stub-atom-struct(cfg) = (
  (
    title: "Struct One",
    url: "https://example.com/struct-one",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
  (
    title: "Struct Two",
    url: "https://example.com/struct-two",
    updated: datetime(year: 2026, month: 1, day: 2),
  ),
)
#let cfg-atom-struct = feed(
  path: "struct.xml",
  title: "Struct Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
)
#let xml-struct = atom(cfg-atom-struct)
#assert(
  xml-struct.starts-with("<?xml version=\"1.0\" encoding=\"utf-8\"?>"),
  message: "atom(...) must start with the XML declaration",
)
#assert(
  xml-struct.contains("<feed xmlns=\"http://www.w3.org/2005/Atom\">"),
  message: "atom(...) must declare the Atom namespace",
)
#assert.eq(xml-struct.matches("<entry>").len(), 2)

// ---- escaping: `&` first, then `<`/`>`, no double-escaping -----------------
#let _stub-atom-escape(cfg) = (
  (
    title: "Tom & Jerry <3",
    url: "https://example.com/tom-and-jerry",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-escape = feed(
  path: "escape.xml",
  title: "Escape Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-escape,),
)
#let xml-escape = atom(cfg-atom-escape)
#assert(
  xml-escape.contains("Tom &amp; Jerry &lt;3"),
  message: "title must be escaped & first, then <",
)
#assert(
  not xml-escape.contains("&amp;amp;"),
  message: "escaping & before </> must not double-escape the &",
)

// ---- published vs updated: distinct, and omitted when only `updated` ------
//
// This is the fix for the retired Rust generator's real defect (bead body):
// it never emitted `atom:published` at all. One entry carries both dates
// (distinct) so `<published>` must appear once with its OWN value, separate
// from `<updated>`; a second entry carries only `updated` so it must
// contribute NO `<published>` at all.
#let _stub-atom-pub(cfg) = (
  (
    title: "Has Both",
    url: "https://example.com/has-both",
    published: datetime(year: 2026, month: 1, day: 1),
    updated: datetime(year: 2026, month: 1, day: 15),
  ),
  (
    title: "Updated Only",
    url: "https://example.com/updated-only",
    updated: datetime(year: 2026, month: 1, day: 20),
  ),
)
#let cfg-atom-pub = feed(
  path: "pub.xml",
  title: "Pub Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-pub,),
)
#let xml-pub = atom(cfg-atom-pub)
// Exactly one `<published>` in the whole document — only "Has Both" gets one.
#assert.eq(xml-pub.matches("<published>").len(), 1)
#assert(
  xml-pub.contains("<published>2026-01-01T00:00:00Z</published>"),
  message: "published must carry its own distinct RFC 3339 value",
)
#assert(
  xml-pub.contains("<updated>2026-01-15T00:00:00Z</updated>"),
  message: "updated must keep its own distinct value alongside published",
)

// ---- content: `<rheo-content>` placeholder, `select` present/absent -------
#let _stub-atom-select(cfg) = (
  (
    title: "With Select",
    page: "a.html",
    select: "main",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-select = feed(
  path: "select.xml",
  title: "Select Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-select,),
)
#let xml-select = atom(cfg-atom-select)
#assert(
  xml-select.contains(
    "<content type=\"html\" xml:base=\"https://example.com/a.html\"><rheo-content page=\"a.html\" select=\"main\" as=\"escaped\"/></content>",
  ),
  message: "select must appear on <rheo-content> when the entry has one",
)

#let _stub-atom-noselect(cfg) = (
  (
    title: "No Select",
    page: "a.html",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-noselect = feed(
  path: "noselect.xml",
  title: "No Select Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-noselect,),
)
#let xml-noselect = atom(cfg-atom-noselect)
#assert(
  xml-noselect.contains(
    "<content type=\"html\" xml:base=\"https://example.com/a.html\"><rheo-content page=\"a.html\" as=\"escaped\"/></content>",
  ),
  message: "select must be OMITTED entirely (not select=\"\") when the entry has none",
)
#assert(
  not xml-noselect.contains("select="),
  message: "absent select must not appear as an empty attribute either",
)

// ---- summary fallback: no `page` -> no `<content>`, `<summary>` instead ---
#let _stub-atom-summary(cfg) = (
  (
    title: "Summary Only",
    url: "https://example.com/summary-only",
    summary: "A short blurb.",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-summary = feed(
  path: "summary.xml",
  title: "Summary Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-summary,),
)
#let xml-summary = atom(cfg-atom-summary)
#assert(
  not xml-summary.contains("<content"),
  message: "an entry with no page must not get a <content> element",
)
#assert(
  xml-summary.contains("<summary type=\"text\">A short blurb.</summary>"),
  message: "an entry with no page but a summary must get <summary type=\"text\">",
)

// ---- content: "xhtml" — the whole XHTML content model ---------------------
//
// Until this block the entire "xhtml" arm of `_content-elem` had no coverage:
// its `as="raw"` attribute and the `<div xmlns=..>` wrapper Atom's
// `type="xhtml"` requires (RFC 4287 §4.1.3.3) could both have been deleted
// with every test still passing.
#let _stub-atom-xhtml(cfg) = (
  (
    title: "Xhtml Entry",
    page: "a.html",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-xhtml = feed(
  path: "xhtml.xml",
  title: "Xhtml Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-xhtml,),
  content: "xhtml",
)
#let xml-xhtml = atom(cfg-atom-xhtml)
#assert(
  xml-xhtml.contains(
    "<content type=\"xhtml\" xml:base=\"https://example.com/a.html\"><div xmlns=\"http://www.w3.org/1999/xhtml\"><rheo-content page=\"a.html\" as=\"raw\"/></div></content>",
  ),
  message: "xhtml content must wrap an as=\"raw\" placeholder in the XHTML div",
)
#assert(
  not xml-xhtml.contains("as=\"escaped\""),
  message: "xhtml content must NOT escape — the div is the content model",
)

// ---- subtitle — emitted when set, absent when not -------------------------
#let cfg-atom-subtitle = feed(
  path: "subtitle.xml",
  title: "Subtitle Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
  subtitle: "A subtitle",
)
#assert(
  atom(cfg-atom-subtitle).contains("<subtitle>A subtitle</subtitle>"),
  message: "a configured subtitle must reach the feed",
)
#assert(
  not xml-struct.contains("<subtitle"),
  message: "a feed with no subtitle must emit no <subtitle> at all",
)

// ---- content: none — no <content> even with a page, summary still emitted --
#let _stub-atom-nocontent(cfg) = (
  (
    title: "No Content",
    page: "a.html",
    summary: "Only a blurb.",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-nocontent = feed(
  path: "nocontent.xml",
  title: "No Content Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-nocontent,),
  content: none,
)
#let xml-nocontent = atom(cfg-atom-nocontent)
#assert(
  not xml-nocontent.contains("<content"),
  message: "content: none must suppress <content> even for an entry with a page",
)
#assert(
  xml-nocontent.contains("<summary type=\"text\">Only a blurb.</summary>"),
  message: "content: none leaves the summary as the entry's only body",
)

// ---- entry author — emitted only when it differs from the feed's -----------
//
// RFC 4287 §4.1.2 inheritance: an entry with no author of its own is covered
// by the feed's, so `_entry-elem` suppresses a matching one. Only the
// inherited case had coverage; the branch that EMITS one had none.
#let _stub-atom-author(cfg) = (
  (
    title: "Guest Post",
    url: "https://example.com/guest",
    updated: datetime(year: 2026, month: 1, day: 1),
    author: "Someone Else",
  ),
)
#let cfg-atom-author = feed(
  path: "author.xml",
  title: "Author Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-author,),
)
#let xml-author = atom(cfg-atom-author)
#assert(
  xml-author.contains("<author><name>Someone Else</name></author>"),
  message: "an entry author differing from the feed's must be emitted",
)
// Two <author> elements total: the feed's own, plus this one entry's.
#assert.eq(xml-author.matches("<author>").len(), 2)
// An entry whose author MATCHES the feed's contributes none — one in total.
#assert.eq(xml-struct.matches("<author>").len(), 1)

// ---- _rfc3339 — the arm for a datetime that carries a TIME ----------------
//
// A date-only datetime has `.hour() == none` and gets "T00:00:00Z" spliced on
// by hand; a datetime with a time goes through `.display` instead. Every other
// fixture here is date-only, so that second arm was never run.
#let _stub-atom-timed(cfg) = (
  (
    title: "Timed",
    url: "https://example.com/timed",
    updated: datetime(
      year: 2026,
      month: 1,
      day: 2,
      hour: 3,
      minute: 4,
      second: 5,
    ),
  ),
)
#let cfg-atom-timed = feed(
  path: "timed.xml",
  title: "Timed Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-timed,),
)
#assert(
  atom(cfg-atom-timed).contains("<updated>2026-01-02T03:04:05Z</updated>"),
  message: "a datetime carrying a time must render that time, not midnight",
)

// ---- _esc-attr vs _esc-text — a double quote is escaped in ATTRIBUTES only -
//
// The asymmetry is deliberate: attribute values are double-quoted here, so `"`
// must become `&quot;` there, while element text needs no such escape (XML
// only requires `&`/`<` in text). `_esc-text` was covered by the "Tom & Jerry"
// case above; the `"` replacement that makes `_esc-attr` different was not.
#let _stub-atom-quotes(cfg) = (
  (
    title: "She said \"hi\"",
    page: "q.html",
    select: "a[data-x=\"y\"]",
    updated: datetime(year: 2026, month: 1, day: 1),
    categories: ("say \"hi\"",),
  ),
)
#let cfg-atom-quotes = feed(
  path: "quotes.xml",
  title: "Quotes Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-quotes,),
)
#let xml-quotes = atom(cfg-atom-quotes)
#assert(
  xml-quotes.contains("<category term=\"say &quot;hi&quot;\"/>"),
  message: "a quote inside an attribute must become &quot;",
)
#assert(
  xml-quotes.contains("select=\"a[data-x=&quot;y&quot;]\""),
  message: "select is an attribute too — its quotes must be escaped",
)
#assert(
  xml-quotes.contains("<title>She said \"hi\"</title>"),
  message: "a quote inside element TEXT is left alone, deliberately",
)

// ---- summary AND content together: independent, not either/or -------------
//
// An entry supplying both a `page` and a `summary` gets both elements. Atom
// permits it (RFC 4287 §4.1.2) and readers use the summary for list previews;
// the summary used to be the else-branch of content, so this entry silently
// lost the summary it asked for.
#let _stub-atom-both(cfg) = (
  (
    title: "Both",
    page: "both.html",
    summary: "A preview blurb.",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-both = feed(
  path: "both.xml",
  title: "Both Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-both,),
)
#let xml-both = atom(cfg-atom-both)
#assert(
  xml-both.contains("<summary type=\"text\">A preview blurb.</summary>"),
  message: "an entry with a page must STILL emit its own summary",
)
#assert(
  xml-both.contains("<content type=\"html\" xml:base=\"https://example.com/both.html\"><rheo-content page=\"both.html\" as=\"escaped\"/></content>"),
  message: "the content element is unaffected by the summary beside it",
)

// ---- no entries -> no feed at all ------------------------------------------
//
// Mirrors the retired Rust generator's early return ("Skip feed generation
// if no entries") — the later marrow bead is expected to check for `none`
// and skip minting the asset rather than mint an empty/invalid feed.
#let cfg-atom-empty = feed(
  path: "empty.xml",
  title: "Empty Feed",
  base-url: "https://example.com",
  sources: (_empty-source,),
)
#assert.eq(atom(cfg-atom-empty), none)

// ---- feed <id> and rel="self" link both use base-url + "/" + path ---------
//
// GENERALISED from the retired generator's hardcoded `base-url + "/feed.xml"`
// — proven here with a NON-default `path` so a config that renames the feed
// file is not silently pinned back to "feed.xml".
#let _stub-atom-path(cfg) = (
  (
    title: "Path Entry",
    url: "https://example.com/path-entry",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let cfg-atom-path = feed(
  path: "custom/atom.xml",
  title: "Path Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-path,),
)
#let xml-path = atom(cfg-atom-path)
#assert(
  xml-path.contains("<id>https://example.com/custom/atom.xml</id>"),
  message: "feed <id> must be base-url + \"/\" + path, not a hardcoded feed.xml",
)
#assert(
  xml-path.contains(
    "<link rel=\"self\" href=\"https://example.com/custom/atom.xml\"/>",
  ),
  message: "rel=\"self\" href must match the same base-url + \"/\" + path",
)
// Asserted TOGETHER with the one above, deliberately: the failure this guards
// against is one href being used for both links. `alternate` is the SITE,
// `self` is the feed.
#assert(
  xml-path.contains("<link rel=\"alternate\" href=\"https://example.com\"/>"),
  message: "the feed-level alternate link must be the site root, not the feed URL",
)

// ---- atom(entries:) — a supplied list is normalised like a source's --------
//
// `entries:` is a public parameter, so a hand-built sparse list must work: it
// used to die on the first key `_entry-elem` reached that `_normalize-entry`
// would have filled (`dictionary does not contain key "id"`).
#let cfg-atom-supplied = feed(
  path: "supplied.xml",
  title: "Supplied Feed",
  base-url: "https://example.com",
  sources: (_empty-source,),
)
#let xml-supplied = atom(
  cfg-atom-supplied,
  entries: (
    (
      title: "Hand",
      url: "https://example.com/h",
      updated: datetime(year: 2026, month: 1, day: 1),
    ),
  ),
)
#assert(
  xml-supplied.contains("<title>Hand</title>"),
  message: "a hand-built entry must serialize, not panic on a missing key",
)
#assert(
  xml-supplied.contains("<id>https://example.com/h</id>"),
  message: "a hand-built entry gets `id` defaulted from its url, as any source's would",
)
// The skip rule applies to a supplied list too: one undated entry leaves
// nothing to serialize, so the whole feed comes back `none`.
#assert.eq(
  atom(
    cfg-atom-supplied,
    entries: ((title: "Undated", url: "https://example.com/u"),),
  ),
  none,
)

// ---- rss — RSS 2.0 serialization ------------------------------------------

// `_rfc822` — both arms, unlike `_rfc3339`, whose time-carrying arm went
// untested until it was added deliberately.
#assert.eq(
  _rfc822(datetime(year: 2026, month: 1, day: 5)),
  "Mon, 05 Jan 2026 00:00:00 GMT",
)
#assert.eq(
  _rfc822(datetime(
    year: 2026,
    month: 1,
    day: 5,
    hour: 3,
    minute: 4,
    second: 5,
  )),
  "Mon, 05 Jan 2026 03:04:05 GMT",
)

// Structural shape: declaration, rss/channel envelope, item count.
#let cfg-rss = feed(
  path: "rss.xml",
  title: "Rss Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
)
#let xml-rss = rss(cfg-rss)
#assert(
  xml-rss.starts-with("<?xml version=\"1.0\" encoding=\"utf-8\"?>"),
  message: "rss(...) must start with the XML declaration",
)
#assert(
  xml-rss.contains("<rss version=\"2.0\""),
  message: "rss(...) must declare RSS 2.0",
)
#assert.eq(xml-rss.matches("<item>").len(), 2)
// Channel `<link>` is the SITE; the self-link is the feed. Asserted together,
// so one value cannot be used for both.
#assert(
  xml-rss.contains("<link>https://example.com</link>"),
  message: "the channel link must be the site root",
)
#assert(
  xml-rss.contains(
    "<atom:link rel=\"self\" href=\"https://example.com/rss.xml\" type=\"application/rss+xml\"/>",
  ),
  message: "the self link must be the feed's own URL, with the RSS mime type",
)
// `<description>` is required by RSS 2.0 and falls back to the title.
#assert(
  xml-rss.contains("<description>Rss Feed</description>"),
  message: "channel description must fall back to the title when no subtitle",
)
#let cfg-rss-sub = feed(
  path: "rss-sub.xml",
  title: "Rss Feed",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
  subtitle: "The subtitle",
)
#assert(
  rss(cfg-rss-sub).contains("<description>The subtitle</description>"),
  message: "a configured subtitle must become the channel description",
)
// One date per item: `published` preferred, and no second date element.
#let xml-rss-pub = rss(feed(
  path: "rss-pub.xml",
  title: "Rss Pub",
  base-url: "https://example.com",
  sources: (_stub-atom-pub,),
))
#assert(
  xml-rss-pub.contains("<pubDate>Thu, 01 Jan 2026 00:00:00 GMT</pubDate>"),
  message: "pubDate must prefer `published` over `updated`",
)
#assert.eq(xml-rss-pub.matches("<updated>").len(), 0)
// A plain-name author goes in <dc:creator>, never RSS's email-only <author>.
#assert(
  xml-rss.contains("<dc:creator>Rheo</dc:creator>"),
  message: "an author NAME belongs in dc:creator, not RSS's email-only author",
)
#assert.eq(xml-rss.matches("<author>").len(), 0)

// `guid isPermaLink` — false for a non-URL id (rookery's shape), true when the
// id really is a URL (the default, since `id` falls back to `url`).
#let _stub-rss-guid(cfg) = (
  (
    id: "idea:beta",
    title: "Opaque Id",
    url: "https://example.com/opaque",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let xml-rss-guid = rss(feed(
  path: "rss-guid.xml",
  title: "Rss Guid",
  base-url: "https://example.com",
  sources: (_stub-rss-guid,),
))
#assert(
  xml-rss-guid.contains("<guid isPermaLink=\"false\">idea:beta</guid>"),
  message: "a non-URL id must be marked isPermaLink=\"false\"",
)
#assert(
  xml-rss.contains(
    "<guid isPermaLink=\"true\">https://example.com/struct-one</guid>",
  ),
  message: "an id that IS a url must be marked isPermaLink=\"true\"",
)

// Summary and content both present: the summary takes `<description>` and the
// transclusion placeholder goes to `<content:encoded>`.
#let xml-rss-both = rss(feed(
  path: "rss-both.xml",
  title: "Rss Both",
  base-url: "https://example.com",
  sources: (_stub-atom-both,),
))
#assert(
  xml-rss-both.contains("<description>A preview blurb.</description>"),
  message: "with both, the summary takes the single description slot",
)
#assert(
  xml-rss-both.contains(
    "<content:encoded><rheo-content page=\"both.html\" as=\"escaped\"/></content:encoded>",
  ),
  message: "with both, the content goes to content:encoded",
)
// Content but no summary: the placeholder takes `<description>` itself.
#assert(
  rss(feed(
    path: "rss-content.xml",
    title: "Rss Content",
    base-url: "https://example.com",
    sources: (_stub-atom-select,),
  )).contains(
    "<description><rheo-content page=\"a.html\" select=\"main\" as=\"escaped\"/></description>",
  ),
  message: "content with no summary takes the description slot, select intact",
)

// Zero entries -> no feed, the same contract atom(...) has.
#assert.eq(rss(cfg-atom-empty), none)

// ---- json-feed — JSON Feed 1.1 serialization ------------------------------
//
// Typst cannot parse JSON back out of a string, so the assertions here are
// substring-based; the real parse check is in this bead's VERIFY, which runs
// the output through python's `json.load`.
//
// Every json feed needs `content: none` — the serializer asserts it, because
// full content needs a rheo-core encoding that does not exist yet (see
// `json-feed`'s own doc comment). That panic is not assertable here.
#let _stub-json(cfg) = (
  (
    title: "Says \"hi\"",
    url: "https://example.com/hi",
    summary: "A blurb.",
    published: datetime(year: 2026, month: 1, day: 4),
    updated: datetime(year: 2026, month: 1, day: 5),
    categories: ("a", "b"),
  ),
)
#let cfg-json = feed(
  path: "feed.json",
  title: "Json Feed",
  base-url: "https://example.com",
  sources: (_stub-json,),
  content: none,
  subtitle: "The subtitle",
)
#let js = json-feed(cfg-json)
#assert(
  js.contains("\"version\": \"https://jsonfeed.org/version/1.1\""),
  message: "the 1.1 version member identifies the format",
)
// home_page_url is the SITE, feed_url the feed — asserted together so one
// value cannot be used for both.
#assert(
  js.contains("\"home_page_url\": \"https://example.com\""),
  message: "home_page_url must be the site root",
)
#assert(
  js.contains("\"feed_url\": \"https://example.com/feed.json\""),
  message: "feed_url must be base-url + \"/\" + path",
)
// A quote in a title comes back backslash-escaped — proof the output goes
// through json.encode rather than string concatenation.
#assert(
  js.contains("Says \\\"hi\\\""),
  message: "json.encode must escape a quote inside a value",
)
// `authors` (plural) is the 1.1 spelling; the deprecated singular must be absent.
#assert(js.contains("\"authors\""), message: "1.1 uses `authors`, plural")
#assert(
  not js.contains("\"author\":"),
  message: "the deprecated 1.0 singular `author` must not appear",
)
// RFC 3339 dates, reused from atom — no new date helper for this format.
#assert(js.contains("\"date_published\": \"2026-01-04T00:00:00Z\""))
#assert(js.contains("\"date_modified\": \"2026-01-05T00:00:00Z\""))
// No content_html at all, deliberately — see the serializer's doc comment.
#assert(
  not js.contains("content_html"),
  message: "content_html is not emitted: no JSON-safe transclusion encoding yet",
)

// An entry with no summary and no categories produces NEITHER key, rather than
// a null-littered feed.
#let _stub-json-sparse(cfg) = (
  (
    title: "Bare",
    url: "https://example.com/bare",
    updated: datetime(year: 2026, month: 1, day: 1),
  ),
)
#let js-sparse = json-feed(feed(
  path: "sparse.json",
  title: "Sparse",
  base-url: "https://example.com",
  sources: (_stub-json-sparse,),
  content: none,
))
#assert(not js-sparse.contains("summary"), message: "no summary key when absent")
#assert(not js-sparse.contains("tags"), message: "no tags key when empty")
#assert(
  not js-sparse.contains("description"),
  message: "no description key when the feed has no subtitle",
)

// Zero entries -> no feed, the same contract atom(...)/rss(...) have.
#assert.eq(
  json-feed(feed(
    path: "empty.json",
    title: "Empty Json",
    base-url: "https://example.com",
    sources: (_empty-source,),
    content: none,
  )),
  none,
)

// ---- _mint-plan — the shared marrow/emit minting plan ----------------------

// No feeds at all -> no plan, matching a project that imports the package
// but never calls `configure`/`emit`.
#assert.eq(_mint-plan(()), ())

// One feed with entries -> its XML plus a trailing `.rheo/head.html` link.
#let cfg-mint-one = feed(
  path: "one.xml",
  title: "One & Only",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
)
#let plan-one = _mint-plan((cfg-mint-one,))
#assert.eq(plan-one.len(), 2)
#assert.eq(plan-one.at(0).path, "one.xml")
#assert(
  plan-one.at(0).data.contains("<feed xmlns=\"http://www.w3.org/2005/Atom\">"),
  message: "the feed's own minted file must be its atom(...) output",
)
#assert.eq(plan-one.at(1).path, ".rheo/head.html")
#assert.eq(
  plan-one.at(1).data,
  "<link rel=\"alternate\" type=\"application/atom+xml\" href=\""
    + "https://example.com/one.xml\" title=\"One &amp; Only\">",
  // Title escaped (`&` -> `&amp;`) — proves the head fragment goes through
  // lib.typ's own `_esc-attr` rather than being spliced in raw.
)

// Two feeds, both with entries -> two minted files, ONE head.html carrying
// BOTH links in configured order.
#let cfg-mint-a = feed(
  path: "a.xml",
  title: "Feed A",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
)
#let cfg-mint-b = feed(
  path: "b.xml",
  title: "Feed B",
  base-url: "https://example.org",
  sources: (_stub-atom-pub,),
)
#let plan-two = _mint-plan((cfg-mint-a, cfg-mint-b))
#assert.eq(plan-two.len(), 3)
#assert.eq(plan-two.map(m => m.path), ("a.xml", "b.xml", ".rheo/head.html"))
#assert(
  plan-two.at(2).data.contains(
    "<link rel=\"alternate\" type=\"application/atom+xml\" href=\"https://example.com/a.xml\" title=\"Feed A\">",
  ),
  message: "head.html must carry feed A's link",
)
#assert(
  plan-two.at(2).data.contains(
    "<link rel=\"alternate\" type=\"application/atom+xml\" href=\"https://example.org/b.xml\" title=\"Feed B\">",
  ),
  message: "head.html must carry feed B's link too — multiple feeds is the headline capability",
)

// Three feeds, one per format, from the same source — the headline capability
// the `format:` key buys. Four members: three feed files plus ONE
// `.rheo/head.html` carrying all three autodiscovery links, each `type=`
// paired with its OWN feed's href. Asserted as exact whole tags, so a
// mispaired type and href would fail rather than pass on a substring.
#let cfg-fmt-atom = feed(
  path: "all.xml",
  title: "All Atom",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
)
#let cfg-fmt-rss = feed(
  path: "all-rss.xml",
  title: "All Rss",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
  format: "rss",
)
#let cfg-fmt-json = feed(
  path: "all.json",
  title: "All Json",
  base-url: "https://example.com",
  sources: (_stub-atom-struct,),
  format: "json",
  content: none,
)
#let plan-three = _mint-plan((cfg-fmt-atom, cfg-fmt-rss, cfg-fmt-json))
#assert.eq(
  plan-three.map(m => m.path),
  ("all.xml", "all-rss.xml", "all.json", ".rheo/head.html"),
)
// Each minted file really is its own format, not three copies of one.
#assert(plan-three.at(0).data.contains("<feed xmlns=\"http://www.w3.org/2005/Atom\">"))
#assert(plan-three.at(1).data.contains("<rss version=\"2.0\""))
#assert(plan-three.at(2).data.contains("https://jsonfeed.org/version/1.1"))
#let head-three = plan-three.at(3).data
#for (mime, path, title) in (
  ("application/atom+xml", "all.xml", "All Atom"),
  ("application/rss+xml", "all-rss.xml", "All Rss"),
  ("application/feed+json", "all.json", "All Json"),
) {
  assert(
    head-three.contains(
      "<link rel=\"alternate\" type=\"" + mime + "\" href=\"https://example.com/"
        + path + "\" title=\"" + title + "\">",
    ),
    message: "head.html must pair " + mime + " with " + path + "'s own href and title",
  )
}

// A zero-entry feed among a real one is SKIPPED entirely — no minted XML
// file for it, and no autodiscovery link for it either.
#let cfg-mint-empty = feed(
  path: "empty-mint.xml",
  title: "Empty Mint Feed",
  base-url: "https://example.com",
  sources: (_empty-source,),
)
#let plan-mixed = _mint-plan((cfg-mint-one, cfg-mint-empty))
#assert.eq(plan-mixed.map(m => m.path), ("one.xml", ".rheo/head.html"))
#assert(
  not plan-mixed.at(1).data.contains("empty-mint"),
  message: "a zero-entry feed must not contribute a link either",
)

// ---- _too-old-ctx — the rheo floor, as a pure decision ---------------------
//
// The guard's whole point is a rheo BELOW the floor, which cannot be exercised
// by running this fixture: it would need a v0.5.2 binary kept around forever.
// Splitting the decision out from the `sys.inputs` read makes it testable here
// instead, which is why `_too-old-ctx` exists as its own function.

// No rheo at all is NOT too old — running without rheo is a supported no-op,
// and this is the case `just test` itself runs under.
#assert.eq(_too-old-ctx(none), false)

// A rheo that announces its version is fine, whatever the version says. The
// guard dates the engine by the KEY's presence, not by parsing the number: the
// key arrived with the three surfaces this package needs.
#assert.eq(_too-old-ctx((rheo-version: "0.6.0", spine-flat: ())), false)
#assert.eq(_too-old-ctx((rheo-version: "1.2.3")), false)

// A rheo that does NOT announce its version predates the key, and therefore
// predates the beacon, the transclusion and the `.rheo/` prefix. This is the
// 0.5.2 case, and the one that would otherwise ship a literal
// `<rheo-content .../>` to real feed readers.
#assert.eq(_too-old-ctx((spine-flat: ((handle: "a", path: "b", title: "c"),))), true)
#assert.eq(_too-old-ctx((:)), true)

// An EMPTY SPINE on an old rheo is now caught too. The 0.1.0 probe inspected
// the first spine-flat entry and so could not see this at all; reading a
// top-level key does not care how many vertebrae there are.
#assert.eq(_too-old-ctx((spine-flat: ())), true)

// ---- iCalendar -------------------------------------------------------------

#let cfg-ics = feed(
  path: "calendar.ics",
  title: "Cal, One",
  base-url: "https://example.com",
  sources: (_empty-source,),
  content: none,
  format: "ics",
)
#assert.eq(cfg-ics.format, "ics")

#let _ics-entries = (
  (
    title: "a, b; c",
    url: "https://example.com/t",
    updated: datetime(year: 2026, month: 5, day: 6),
    calendar: (
      "@type": "Task",
      due: "2027-03-04T00:00:00",
      showWithoutTime: true,
      progress: "in-process",
      priority: 2,
      keywords: (x: true, y: true),
      participants: (p1: (name: "Ann", email: "ann@example.com"), p2: (name: "Bob")),
    ),
  ),
  (
    title: "Talk",
    url: "https://example.com/e",
    updated: datetime(year: 2026, month: 5, day: 7, hour: 8, minute: 30, second: 0),
    calendar: (
      "@type": "Event",
      start: "2027-03-04T16:00:00",
      duration: "PT1H",
      locations: (l: (name: "Room 1")),
      "x:vendor": 1,
    ),
  ),
  (
    title: "Plain",
    url: "https://example.com/p",
    updated: datetime(year: 2026, month: 5, day: 8),
  ),
  (
    title: "x".clusters().map(_ => "y").join() + "z" * 99,
    url: "https://example.com/long",
    updated: datetime(year: 2026, month: 5, day: 9),
    calendar: ("@type": "Event", start: "2027-01-01T00:00:00Z"),
  ),
)
#let cal = ics(cfg-ics, entries: _ics-entries)
#assert(cal.starts-with("BEGIN:VCALENDAR\r\n"))
#assert(cal.ends-with("END:VCALENDAR\r\n"))
#assert(cal.contains("X-WR-CALNAME:Cal\\, One\r\n"))
#assert(cal.contains("DUE;VALUE=DATE:20270304\r\n"))
#assert(cal.contains("DTSTART:20270304T160000\r\n"))
#assert(cal.contains("DURATION:PT1H\r\n"))
#assert(cal.contains("SUMMARY:a\\, b\\; c\r\n"))
#assert(cal.contains("STATUS:IN-PROCESS\r\n"))
#assert(cal.contains("PRIORITY:2\r\n"))
#assert(cal.contains("CATEGORIES:x,y\r\n"))
#assert(cal.contains("LOCATION:Room 1\r\n"))
#assert(cal.contains("ATTENDEE;CN=Ann:mailto:ann@example.com\r\n"))
#assert(cal.contains("ATTENDEE;CN=Bob:urn:x-feeds:p2\r\n"))
#assert(cal.contains("DTSTART:20270101T000000Z\r\n"))
#assert(cal.contains("DTSTAMP:20260506T000000Z\r\n"))
#assert(cal.contains("DTSTAMP:20260507T083000Z\r\n"))
#assert(not cal.contains("Plain"))
#assert(not cal.contains("vendor"))
#assert.eq(cal.matches("BEGIN:VTODO").len(), 1)
#assert.eq(cal.matches("BEGIN:VEVENT").len(), 2)
// A 100-character SUMMARY folds after 75 octets.
#assert(cal.contains("SUMMARY:y" + "z" * 66 + "\r\n " + "z" * 33 + "\r\n"))
#for line in cal.split("\r\n") {
  assert(bytes(line).len() <= 75)
}
// Folding never splits a multi-byte character.
#assert.eq(ics(cfg-ics, entries: ((title: "t", url: "https://example.com/m", updated: datetime(year: 2026, month: 1, day: 1), calendar: ("@type": "Event", start: "2027-01-01T00:00:00Z", title: "é" * 50)),)).split("\r\n").filter(l => l.starts-with("SUMMARY") or l.starts-with(" ")).map(l => bytes(l).len()), (74, 35))
// Nothing with a calendar: nothing to write.
#assert.eq(ics(cfg-ics, entries: (_ics-entries.at(2),)), none)

// A date-only `start` without `showWithoutTime` is still a DATE.
#let _ics1(c) = ics(cfg-ics, entries: ((title: "t", url: "https://example.com/r", updated: datetime(year: 2026, month: 1, day: 1), calendar: c),))
#assert(_ics1(("@type": "Event", start: "2027-03-04")).contains("DTSTART;VALUE=DATE:20270304\r\n"))
// Recurrence: one RRULE, UNTIL in DTSTART's form.
#let _weekly = (
  "@type": "Event",
  uid: "w1",
  title: "Seminar",
  start: "2027-03-01T10:00:00",
  duration: "PT2H",
  timeZone: "Europe/Lisbon",
  recurrenceRules: ((
    "@type": "RecurrenceRule",
    frequency: "weekly",
    byDay: ((day: "mo"), (day: "we")),
    until: "2027-05-31T23:59:59Z",
  ),),
  recurrenceOverrides: (
    "2027-03-08T10:00:00": (excluded: true),
    "2027-03-10T10:00:00": (start: "2027-03-10T14:00:00", title: "Seminar (moved)"),
  ),
)
#let cal-w = _ics1(_weekly)
#assert(cal-w.contains("RRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20270531T235959Z\r\n"))
// Vendor (`:`) keys are dropped from rules and override patches, not rejected.
#assert(_ics1(("@type": "Event", start: "2027-03-01T10:00:00", recurrenceRules: ((frequency: "weekly", "example.com:x": 1),))).contains("RRULE:FREQ=WEEKLY\r\n"))
#let _vendor-override = _ics1(("@type": "Event", uid: "v1", title: "Base", start: "2027-03-01T10:00:00", recurrenceRules: ((frequency: "weekly"),), recurrenceOverrides: ("2027-03-08T10:00:00": (title: "Moved", "example.com:y": true))))
#assert(_vendor-override.contains("SUMMARY:Moved\r\n"))
#assert(not _vendor-override.contains("example.com:y"))
#assert(_ics1(("@type": "Event", start: "2027-03-01T10:00:00", recurrenceRules: ((frequency: "weekly", until: "2027-05-31T23:59:59"),))).contains("UNTIL=20270531T235959\r\n"))
#assert(cal-w.contains("DTSTART;TZID=Europe/Lisbon:20270301T100000\r\n"))
// A zoned rule with a UTC-like zone is written as UTC, a fixed offset converts.
#let _zrule(tz, until, start: "2027-03-01T18:00:00") = _ics1(("@type": "Event", start: start, timeZone: tz, recurrenceRules: ((frequency: "weekly", until: until),)))
#let cal-utc = _zrule("Etc/UTC", "2027-06-28T18:00:00")
#assert(cal-utc.contains("DTSTART:20270301T180000Z\r\n"))
#assert(not cal-utc.contains("TZID"))
#assert(cal-utc.contains("UNTIL=20270628T180000Z\r\n"))
#assert(_zrule("GMT", "2027-06-28T18:00:00").contains("DTSTART:20270301T180000Z\r\n"))
#let cal-aoe = _zrule("Etc/GMT+12", "2027-06-28T23:59:59")
#assert(cal-aoe.contains("DTSTART;TZID=Etc/GMT+12:20270301T180000\r\n"))
#assert(cal-aoe.contains("UNTIL=20270629T115959Z\r\n"))
#assert(_zrule("Etc/GMT-5", "2027-06-28T03:00:00").contains("UNTIL=20270627T220000Z\r\n"))
#assert(_zrule("Europe/Lisbon", "2027-06-28T17:00:00Z").contains("UNTIL=20270628T170000Z\r\n"))
#assert(_ics1(("@type": "Event", start: "2027-03-01T18:00:00", timeZone: "Europe/Lisbon", recurrenceRules: ((frequency: "weekly", count: 5),))).contains("COUNT=5"))
#assert.eq(cal-w.matches("EXDATE").len(), 1)
#assert(cal-w.contains("EXDATE;TZID=Europe/Lisbon:20270308T100000\r\n"))
#assert.eq(cal-w.matches("BEGIN:VEVENT").len(), 2)
#assert.eq(cal-w.matches("UID:w1\r\n").len(), 2)
#assert(cal-w.contains("RECURRENCE-ID;TZID=Europe/Lisbon:20270310T100000\r\n"))
#assert(cal-w.contains("DTSTART;TZID=Europe/Lisbon:20270310T140000\r\n"))
#assert(cal-w.contains("SUMMARY:Seminar (moved)\r\n"))
#assert.eq(cal-w.matches("RRULE:").len(), 1)
#let cal-o12 = _ics1(("@type": "Event", start: "2027-03-03T10:00:00", timeZone: "Etc/GMT+12", recurrenceRules: ((frequency: "weekly", count: 4),), recurrenceOverrides: ("2027-03-10T10:00:00": (title: "Moved"),)))
#assert(cal-o12.contains("RECURRENCE-ID;TZID=Etc/GMT+12:20270310T100000\r\n"))
#assert(cal-o12.contains("SUMMARY:Moved\r\n"))
#assert(_ics1(("@type": "Event", start: "2027-03-04", participants: ("a": (name: "Ada \"the Countess\" Lovelace", email: "ada@example.org")))).contains("ATTENDEE;CN=Ada the Countess Lovelace:mailto:ada@example.org\r\n"))
// A UTC `until` stays UTC under a zoned DTSTART.
#assert(_ics1(("@type": "Event", uid: "u1", start: "2027-03-01T10:00:00", timeZone: "Europe/Lisbon", recurrenceRules: ((frequency: "weekly", until: "2027-01-01T00:00:00Z"),))).contains("RRULE:FREQ=WEEKLY;UNTIL=20270101T000000Z\r\n"))
// An all-day rule's UTC `until` is still a DATE.
#assert(_ics1(("@type": "Event", start: "2027-01-04", showWithoutTime: true, recurrenceRules: ((frequency: "weekly", until: "2027-01-01T00:00:00Z"),))).contains("RRULE:FREQ=WEEKLY;UNTIL=20270101\r\n"))
// nthOfPeriod, count and a date-only UNTIL.
#assert(_ics1(("@type": "Event", start: "2027-01-29", showWithoutTime: true, recurrenceRules: ((frequency: "monthly", byDay: ((day: "fr", nthOfPeriod: -1),), until: "2027-12-31T00:00:00"),))).contains("RRULE:FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20271231\r\n"))
// Relations.
#let cal-r = _ics1(("@type": "Task", relatedTo: (a: (relation: (parent: true)), b: (relation: (child: true)), c: (relation: (next: true)), d: (:))))
#assert(cal-r.contains("RELATED-TO;RELTYPE=PARENT:a\r\n"))
#assert(cal-r.contains("RELATED-TO;RELTYPE=CHILD:b\r\n"))
#assert(cal-r.contains("RELATED-TO;RELTYPE=SIBLING:c\r\n"))
#assert(cal-r.contains("RELATED-TO:d\r\n"))
// A Group of one Event and one Task.
#let cal-g = _ics1((
  "@type": "Group",
  uid: "course-1",
  title: "Course One",
  entries: (
    ("@type": "Event", uid: "course-1/meet", title: "Meeting", start: "2027-09-02T09:00:00", recurrenceRules: ((frequency: "weekly"),)),
    ("@type": "Task", uid: "course-1/essay", title: "Essay", due: "2027-10-01T23:59:00", keywords: (writing: true)),
  ),
))
// Members with distinct explicit uids both appear.
#assert(cal-g.contains("UID:course-1/meet\r\n") and cal-g.contains("UID:course-1/essay\r\n"))
#assert.eq(cal-g.matches("BEGIN:VEVENT").len(), 1)
#assert.eq(cal-g.matches("BEGIN:VTODO").len(), 1)
#assert.eq(cal-g.matches("CATEGORIES:Course One\r\n").len(), 1)
#assert(cal-g.contains("CATEGORIES:writing,Course One\r\n"))
#assert.eq(cal-g.matches("RELATED-TO;RELTYPE=PARENT:course-1\r\n").len(), 2)
#assert(cal-g.contains("UID:course-1/essay\r\n"))
// An entry naming its own parent keeps it.
#assert(not _ics1(("@type": "Group", uid: "g", entries: (("@type": "Task", uid: "m", relatedTo: (p: (relation: (parent: true)))),))).contains("PARENT:g"))

// ---- advertise — autodiscovery is per feed ---------------------------------
#let _adv(path, ..a) = feed(path: path, title: "T " + path, base-url: "https://example.com", sources: (_stub-atom-struct,), ..a)
#assert.eq(_adv("d.xml").advertise, true)
#assert.eq(_adv("d.xml").content, "html")
#assert.eq(_adv("d.ics", format: "ics").advertise, false)
#assert.eq(_adv("d.ics", format: "ics").content, none)
#assert.eq(_adv("d.json", format: "json").content, none)
#assert.eq(_adv("d.ics", format: "ics", advertise: true).advertise, true)
#assert.eq(_adv("d.xml", advertise: false).advertise, false)
#let plan-adv = _mint-plan((_adv("yes.xml"), _adv("no.xml", advertise: false)))
#assert.eq(plan-adv.map(m => m.path), ("yes.xml", "no.xml", ".rheo/head.html"))
#let head-adv = plan-adv.at(2).data
#assert(head-adv.contains("https://example.com/yes.xml"))
#assert(not head-adv.contains("no.xml"))
#let plan-none = _mint-plan((_adv("no.xml", advertise: false),))
#assert.eq(plan-none.map(m => m.path), ("no.xml",))

#assert.eq(type(calendar-icon()), content)
