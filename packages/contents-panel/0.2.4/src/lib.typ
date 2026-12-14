// @rheo/contents-panel — a sticky contents box with per-section scroll progress.
//
// Applied per vertebra as a document show rule:
//
//     #import "@rheo/contents-panel:0.2.4": contents
//     #show: contents
//
// This is NOT a view over the spine, which is why it is not a fourth view in
// `@rheo/sitemap`: every other navigation package in this repo derives from
// `rheo-context`'s spine and answers "where is this page in the site", and this
// one reads the CURRENT DOCUMENT'S OWN HEADINGS and answers "where am I in this
// page". Nothing here touches `rheo-context` at all, and the scoping below is
// plain Typst rather than anything rheo publishes, so the box also renders
// under bare `typst compile --format html`.
//
// ---- Scoping: a bare `query()` sees the WHOLE PROJECT -------------------
//
// rheo compiles an entire project in ONE `typst::compile` pass — the same fact
// `@rheo/feeds`'s beacon protocol relies on to see a `#metadata` label from any
// vertebra — so `query(..)` inside one vertebra returns matches from EVERY
// OTHER PAGE as well as its own.
//
// MEASURED, in this package's own demo: a probe vertebra owning no headings at
// all saw 13 from `query(heading)`, belonging to two other pages. Unfiltered,
// a page's contents box is a list of somebody else's sections linking to ids
// that exist nowhere in it.
//
// The fix is the `region` counter in `contents` below, which brackets the
// page. The two approaches that did NOT work are recorded there, at the point
// where someone would be tempted to reach for them again.
//
// ---- Why the anchors are ours -------------------------------------------
//
// MEASURED against rheo 0.6.4: the HTML build emits a bare `<h2>` with NO `id`
// attribute, so there is nothing in the page for a contents link to point at.
// rheo core does have heading-slugging — `HtmlDom::collect_headings` in
// `crates/core/src/html_dom.rs` derives an id per `h2`–`h6` and stamps it onto
// the element — but the only callers are in the EPUB crate
// (`crates/epub/src/lib.rs`, `crates/epub/src/xhtml.rs`). The HTML pipeline
// never calls it.
//
// So this package stamps its own anchors, and the id it links to is an id it
// wrote. That is a feature rather than a workaround: core's `text_to_id` maps
// whitespace to `-` and lowercases and otherwise keeps the text as-is, so a
// heading ending in `!` yields an id ending in `!` and two headings with the
// same text yield the SAME id. Neither is usable as a link target. `_slug` below
// drops punctuation and `_ids` deduplicates.

// ---- The frame -----------------------------------------------------------
//
// Re-exported, so `frame` is importable from this package's entrypoint and a
// project can take the box's shape without its list — see `panel.typ`, which
// owns everything the two halves share. A frame is a panel, drawn by `stack`
// below.
#import "panel.typ": frame, _frame, _classes, _SPACE, _plain

// ---- Text extraction -----------------------------------------------------

// `_plain`, content -> plain string, lives in `panel.typ` with the frame, which
// needs it for a hat's `data-label`; it is imported above.
//
// EVERY HELPER HERE IS `_`-PREFIXED. Typst has no export list, so anything
// top-level in this file is importable from the package; the underscore is how
// this package says which names are not its API. The public names are
// `contents`, `panel`, `stack`, `frame`, `entry-title` and `entry-depth`.

// Content -> content, for the row's label, keeping the heading's own inline
// markup: a `raw` stays a `<code>`, an `emph` stays an `<em>`. The label used
// to be `plain(..)`, which threw all of it away and rendered
// "Enter:Typst" where the heading reads "Enter: _Typst_".
//
// LINKS ARE UNWRAPPED, and that is the one thing this cannot pass through: a
// row IS an `<a>`, and an `<a>` inside an `<a>` is invalid HTML that browsers
// repair by closing the outer one early — which would break the row's own
// jump-to-section behaviour. MEASURED on waterline's ohrg.org, where six
// headings across three posts are a bare `#link(..)[..]`. So a link
// contributes its body and loses its href, which a reader loses nothing by:
// the destination is one click away in the section the row points at.
//
// THE POLICY IS AN ALLOWLIST, and it has to be that way round. A row is a
// `<span>` inside an `<a>`, so only INLINE content may survive; anything
// structural is unwrapped to its body. Passing unrecognised elements through
// untouched was tried first and is wrong — `separator:` can point at
// anything, and this package's own `sections.typ` demo points it at a figure
// whose label is a `figure.caption`, which rendered a `<figcaption>` inside
// the row. Unwrapping by default cannot produce that class of bug; the cost
// is that an unlisted inline element loses its markup rather than its text.
//
// `_INLINE` is therefore the set of wrappers worth rebuilding. Extend it
// rather than adding another branch.
#let _INLINE = (emph, strong, underline, strike, highlight, super, sub)

#let _rich(c) = {
  if type(c) == str {
    c
  } else if type(c) != content {
    []
  } else if c.func() == _SPACE or c.has("text") {
    // Text and `raw` both carry `text`, so a `raw` keeps its `<code>` — which
    // is the case that prompted all this: `== Planning with \`beads\``.
    c
  } else if c.func() in _INLINE {
    (c.func())(_rich(c.body))
  } else if c.has("children") {
    c.children.map(_rich).join()
  } else if c.has("body") {
    // Unwrapped: `link` (an `<a>` inside an `<a>` is invalid HTML that
    // browsers repair by closing the outer one early, breaking the row's own
    // jump-to-section), `figure.caption`, and every other structural
    // wrapper. MEASURED on waterline's ohrg.org: six headings across three
    // posts are a bare `#link(..)[..]`. A link contributes its body and
    // loses its href, which costs a reader nothing — the destination is one
    // click away in the section the row points at.
    _rich(c.body)
  } else {
    c
  }
}

// Heading text -> url fragment. Letters and numbers of ANY script survive
// (`\p{L}`/`\p{N}`, not `a-z0-9`): a fragment id may hold non-ASCII per HTML5,
// and restricting to ASCII would collapse a whole Greek or Cyrillic heading to
// the empty string. Every other run of characters becomes a single `-`.
#let _slug(s) = {
  let t = lower(s).replace(regex("[^\\p{L}\\p{N}]+"), "-").trim("-")
  // A heading of nothing but punctuation still needs a target to link to.
  if t == "" { "section" } else { t }
}

// ---- The two derived arrays ----------------------------------------------
//
// THE CENTRAL INVARIANT OF THIS PACKAGE: the `id` stamped on a heading and the
// `href` in the contents list must agree, or a link scrolls nowhere and the
// progress bar for that section never fills. They agree here by CONSTRUCTION
// rather than by coincidence — both sides call `_ids` on the same page-local
// heading array and index into the result, the show rule finding its index by
// the heading's own location. `demo/rheo/check.sh` asserts on the built output
// that every href resolves, across two pages whose headings deliberately
// collide.

// Deduplicated slugs, in document order. A repeat gets `-2`, `-3`, … — the
// first occurrence keeps the bare slug, so an existing link to it survives a
// later heading being added with the same text.
//
// An entry carrying its own `id` (an idea, see `_idea-entries`) links to that
// instead, and gets no anchor of its own.
#let _ids(all) = {
  let seen = (:)
  let out = ()
  for h in all {
    let own = h.at("id", default: none)
    if own != none {
      out.push(own)
      continue
    }
    let base = _slug(_plain(h.title))
    let n = seen.at(base, default: 0) + 1
    seen.insert(base, n)
    out.push(if n == 1 { base } else { base + "-" + str(n) })
  }
  out
}

// Section numbers (`1`, `1.1`, `1.2`, `2`, …) over the TRACKED levels only, so
// numbering stays contiguous when `levels:` skips a depth. A counter per level
// index, and descending it resets everything below it. Every level is a real
// level: nothing is flattened into a second rung.
#let _numbers(all, levels) = {
  let counts = levels.map(_ => 0)
  let out = ()
  for h in all {
    let i = levels.position(l => l == h.depth)
    counts.at(i) += 1
    for j in range(i + 1, counts.len()) {
      counts.at(j) = 0
    }
    out.push(counts.slice(0, i + 1).map(str).join("."))
  }
  out
}

// ---- Reading an entry ----------------------------------------------------
//
// `separator:` lets a project point the box at something other than `heading`,
// so these two have to work for whatever it names. Both are overridable.

// An entry's label. `heading` keeps its text in `body`; a `figure` in
// `caption`; an element with an explicit `title` field uses that.
// `caption` is tried BEFORE `body`, which matters for the one case that has
// both: a `figure`'s body is the whole figure, so reading it as the label
// would put an entire section into one row of the contents list.
#let entry-title(e) = {
  if e.has("title") and e.title != none {
    e.title
  } else if e.has("caption") and e.caption != none {
    e.caption
  } else if e.has("body") {
    e.body
  } else {
    []
  }
}

// An entry's rung in the hierarchy. `heading` calls it `depth` (its ABSOLUTE
// level, which is what nesting means here, rather than the relative `level`);
// other elements that nest tend to call it `level`. Anything with neither is
// flat, and a flat set of entries is a perfectly good one-level contents list.
#let entry-depth(e) = {
  if e.has("depth") { e.depth } else if e.has("level") { e.level } else { 1 }
}

// ---- `separator: idea`, the rookery sugar --------------------------------
//
// A rookery's sections are not headings and are not reachable by a plain
// `query(selector)` either, so this is a whole ENTRY RESOLVER rather than a
// different selector. It is nonetheless only sugar: everything it does, a
// caller could do by hand, and nothing here is imported from `@rookery/core`
// — this package has no dependency on that one and must not grow one. What is
// hardcoded is rookery's published shape, restated as three constants.
//
// Mirrors `@rookery/core`'s own `core/0.1.0/src/outline.typ`, which is the
// authority for all of it:
//
//   - an idea is a `figure(kind: "rheo-idea")`;
//   - `_bracket` wraps every idea AND every window in `<rookery-edge>`
//     metadata markers, so walking the two selectors together in document
//     order gives containment depth without parsing anything;
//   - an idea's authored title is a `metadata` payload among the figure body's
//     children, NOT rendered text. MEASURED: walking the figure's body for
//     text returns the empty string for every idea on a weeknote, which is
//     what makes a generic `title-of:` useless here and this resolver
//     necessary.
#let _IDEA-KIND = "rheo-idea"
#let _idea-selector = figure.where(kind: _IDEA-KIND)

// ---- Walking the page, skipping replayed content -------------------------
//
// THE ONE WALK BOTH ENTRY RESOLVERS SHARE: every element matching `sel` that
// sits inside the page brackets and is NOT replayed content, in document
// order, each with the idea depth it sits at.
//
// `region`/`v` are the page brackets; see `contents`.
//
// A `#window` replays a note's whole stored body, headings and ideas
// included, and those are really rendered on this page: they sit inside the
// page brackets and `query()` returns them, so a bracket test alone cannot
// tell them from the page's own sections. MEASURED on waterline's ohrg.org,
// before the plain path had this guard: on a minted idea page rookery renders
// the Backlinks block as folded windows, so `/ideas/jensen-suther-novel-
// organism-form` listed five sections of which four belonged to the post
// citing it, and 15 of that site's 30 panelled pages were wrong the same way.
// A `show figure.where(..)` rule does not remove the original figure from
// `query()` either, so a windowed note re-exposes every idea its stored body
// ever contained; rookery's own outline carries the same guard.
//
// The walk reads `@rookery/core`'s `<rookery-edge>` markers, which `_bracket`
// wraps around every idea AND every window, told apart by
// `rookery-container`. Anything that is not an idea is treated as a window:
// the guard's job is to notice we are inside SOMETHING that replays stored
// content, and erring that way skips an entry rather than listing a
// duplicate. A project with no rookery queries a label that never occurs,
// leaves both depths at zero, and gets the plain bracket-filtered list.
//
// THE GUARD IS RELATIVE to the window depth the PANEL ITSELF sits at, which is
// not always zero: a `#window` replays a note's whole stored body, and in
// rookery mode this panel is part of that body, so a weeknote windowed onto
// another page brings its panel along inside the window. MEASURED on the
// weeknotes index, which is one `#window(tagged: "weeknote")`: with an
// absolute `window-depth > 0` every idea in the window was read as an echo,
// every panel there resolved to zero entries, and the page rendered no panels
// at all. Relative, a windowed panel lists its own window's ideas and still
// skips anything a window NESTED inside it replays. `base` is read off the
// first element of this panel's own region, before that element's own
// bracket is applied — `#window`'s open edge is emitted outside the body it
// replays, so by then the depth is already right.
//
// Idea depth is an idea's LITERAL containment — one `#idea` written inside
// another's body — read off the same markers, because a figure is seen before
// its own bracket opens and so counts only its enclosing ideas.
#let _walk(region, v, sel) = {
  let idea-depth = 0
  let window-depth = 0
  let base = none
  let out = ()
  for el in query(selector(<rookery-edge>).or(sel)) {
    if base == none and region.at(el.location()) == v { base = window-depth }
    // Told apart by the label rather than by `metadata`, so a `separator`
    // that itself selects metadata still gets its matches back as entries.
    if el.has("label") and el.label == <rookery-edge> {
      let m = el.value
      if type(m) != dictionary { continue }
      let edge = m.at("rookery-edge", default: none)
      let step = if edge == "open" { 1 } else if edge == "close" { -1 } else { 0 }
      if m.at("rookery-container", default: none) == _IDEA-KIND {
        idea-depth += step
      } else {
        window-depth += step
      }
      continue
    }
    if window-depth > (if base == none { 0 } else { base }) { continue }
    if region.at(el.location()) != v { continue }
    out.push((el: el, idea-depth: idea-depth))
  }
  out
}

// Entries for every idea inside the page brackets, with real nesting depth.
#let _idea-entries(region, v) = {
  let out = ()
  for x in _walk(region, v, _idea-selector) {
    let el = x.el
    // The payload sits among the figure body's immediate children.
    let payload = el.body.children.find(x => x.func() == metadata)
    if payload == none { continue }
    let pv = payload.value
    if type(pv) != dictionary { continue }
    // `title` is the authored one; `label` is rookery's fallback for a note
    // with none, its opening words. An idea with neither has no name to list.
    let name = pv.at("title", default: none)
    if name == none { name = pv.at("label", default: none) }
    if name == none { continue }
    // The idea's own id, already on its heading wherever it renders. A
    // minted page replays the note's stored body under rookery's own inner
    // `show figure` rule, which claims each figure before the anchor rule
    // below can, so an anchor stamped there is never emitted.
    out.push((title: name, depth: x.idea-depth, loc: el.location(), id: pv.at("id", default: none)))
  }
  out
}

// Entries for every `separator` match inside the page brackets.
#let _plain-entries(region, v, separator, label-of, rung-of) = {
  _walk(region, v, separator).map(x => (
    title: label-of(x.el),
    depth: rung-of(x.el),
    loc: x.el.location(),
  ))
}

// ---- The tree --------------------------------------------------------------

// Depths as a tree level. An entry is one level below the nearest earlier
// entry that is shallower than it, so a jump of more than one (depth 4 straight
// after depth 1) is exactly one level deeper, and a first entry is level 1
// whatever depth it says.
#let _levels(entries) = {
  let stack = ()
  let out = ()
  for e in entries {
    while stack.len() > 0 and stack.last() >= e.depth { let _ = stack.pop() }
    out.push(stack.len() + 1)
    stack.push(e.depth)
  }
  out
}

// The rows of indices `from..to` that sit at tree level `level`, each followed
// by its own nested list when it has children. Recursive: a row's children are
// the run after it that is deeper than `level`.
//
// AN ITEM WITH CHILDREN IS OPEN OR CLOSED, and the base state is written here,
// at build time, so the page is right before any script runs: closed from
// tree depth `fold` down, open above it, all open with `fold: none`.
// `contents.js` then opens the active row's ancestors and whatever the reader
// toggles. The child list sits in a `.rheo-contents-kids` wrapper because the
// fallback animation (`grid-template-rows: 0fr` -> `1fr`) needs a grid
// container around the thing it collapses; the list's own padding stays on the
// list, inside that wrapper, or every closed list would leak it.
#let _rows(entries, levels, from, to, level, class, fold) = {
  let items = ()
  let i = from
  while i < to {
    let j = i + 1
    while j < to and levels.at(j) > level { j += 1 }
    let e = entries.at(i)
    let number = e.at("number", default: none)
    let kids = j > i + 1
    let open = fold == none or level < fold
    let attrs = (
      class: _classes(
        "rheo-contents-item",
        if kids { if open { "rheo-contents-open" } else { "rheo-contents-closed" } },
      ),
      "data-level": str(level),
      // This row's number column is its tree level's width, which `stack` sets
      // on the `<aside>` as `--rheo-contents-num-width-<level>`.
      style: "--rheo-contents-num-width: var(--rheo-contents-num-width-" + str(level) + ", 0px)",
    )
    if e.at("id", default: none) != none { attrs.insert("data-id", e.id) }
    items.push(html.elem("li", attrs: attrs, {
      // The `<a>` `link()` makes takes no attributes, so the row's class sits
      // on a span around it.
      html.elem("span", attrs: (class: "rheo-contents-link"), link(e.target, {
        if number != none {
          html.elem("span", attrs: (class: "rheo-contents-num"), number)
        }
        // `_rich`, not `_plain`: the row keeps the heading's own inline markup.
        html.elem("span", attrs: (class: "rheo-contents-label"), if type(e.title) == str { e.title } else { _rich(e.title) })
      }))
      if kids {
        // The manual disclosure. A sibling of the row rather than inside it,
        // since the row is the `<a>`'s grid and a button inside a link is
        // invalid. Its glyph is drawn by `contents.css`.
        html.elem(
          "button",
          attrs: (
            class: "rheo-contents-toggle",
            type: "button",
            "aria-expanded": if open { "true" } else { "false" },
            "aria-label": "Subsections of " + _plain(e.title),
          ),
        )
        html.elem(
          "div",
          attrs: (class: "rheo-contents-kids"),
          _rows(entries, levels, i + 1, j, level + 1, "rheo-contents-children", fold),
        )
      }
    }))
    i = j
  }
  html.elem("ol", attrs: (class: class), items.join())
}

// One panel — the hat, then the rows as a tree — from entries the caller
// supplies. It never queries the page, so a site can draw the panel of
// ANOTHER page by passing that page's sections as data. `contents` draws its
// own rows through this.
//
// Like `frame`, which it is built on, it returns a PANEL for `stack` to lay
// out, not a finished box: `stack(panel(..), panel(..))`.
//
// `entries` — an array of dictionaries
//   `(title: content | str, target: str | label, depth: int, number: content
//   | str | none, id: str | none)`; only `title`, `target` and `depth` are
//   required.
//   `depth` is 1 for top-level rows, 2 for their children, and so on; an
//   entry deeper than the one before by more than one is one level deeper.
//   `target` is the row's link: a string is the `href` verbatim, a label is
//   resolved by Typst (and by rheo across pages).
//   `number` is drawn in the number column, `id` is reported as `data-id`.
// `title` — the hat's text, or `none` for no hat.
// `href` — when given, the hat's title links there ("go to that page").
// `min-entries` — with fewer entries than this the panel is `none`, which
//   `stack` skips. `0` draws a hat with no rows.
// `top` — the jump-to-top arrow in the hat.
// `aria-label` — the body's name when it has no hat; `auto` is "Contents".
// `rookery` — adopt the rookery's `--idea-*` palette (see `frame`).
// `progress` — this hat is the PAGE-PROGRESS TRACK: it fills as the reader
//   scrolls the page. Set it on the panel of the page being read, and on no
//   other; `contents` sets it on the panel it draws.
// `state` / `open` — see `frame`. A `"read"` panel draws every row as passed.
// `fold` — `none`, or the tree depth from which an item's children start
//   closed. The active row's ancestors open as the reader reaches them, and an
//   item the reader toggles stays as they left it until the page is left.
#let panel(
  entries: (),
  title: none,
  href: none,
  state: none,
  open: auto,
  fold: none,
  min-entries: 1,
  top: false,
  aria-label: auto,
  rookery: false,
  progress: false,
) = {
  if entries.len() < min-entries { return none }
  assert(
    fold == none or (type(fold) == int and fold >= 1),
    message: "@rheo/contents-panel: `fold` must be none or an int from 1 — got " + repr(fold),
  )
  let levels = _levels(entries)
  let cap = if title != none and href != none { link(href, title) } else { title }
  // The widest number at each tree level, in characters: index `k` is level
  // `k + 1`, 0 where that level has no number. `stack` sizes each level's
  // number column to the widest of these across its panels.
  let num-widths = ()
  for (e, level) in entries.zip(levels) {
    let n = e.at("number", default: none)
    let w = if n == none { 0 } else { (if type(n) == str { n } else { _plain(n) }).clusters().len() }
    while num-widths.len() < level { num-widths.push(0) }
    num-widths.at(level - 1) = calc.max(num-widths.at(level - 1), w)
  }
  _frame(
    title: cap,
    label: if title == none { none } else { _plain(title) },
    state: state,
    open: open,
    top: top,
    aria-label: if aria-label == auto { "Contents" } else { aria-label },
    rookery: rookery,
    body-class: "rheo-contents-box",
    hat-class: if progress { "rheo-contents-hat" },
    body-attrs: if fold != none { ("data-fold": str(fold)) } else { (:) },
    toggle: entries.len() > 0,
    if entries.len() > 0 {
      _rows(entries, levels, 0, entries.len(), 1, "rheo-contents-list", fold)
    },
  ) + (paged: none, num-widths: num-widths)
}

// ---- The stack -------------------------------------------------------------
//
// ONE PLACED BOX holding one or more panels, which scrolls on its own. Every
// placement behaviour this package has lives here and nowhere else: a panel
// says what it is, and the stack says where it goes.
//
//     #stack(frame(cap-text: "first")[..], frame(cap-text: "second")[..])
//
// THE MARKUP IS FLAT. `<aside class="rheo-stack">` is the positioned element,
// `<nav class="rheo-stack-scroll">` inside it scrolls, and inside that each
// panel is its hat and then its body, as SIBLINGS, both carrying
// `data-panel="<index>"`:
//
//     aside.rheo-stack > nav.rheo-stack-scroll >
//       div.rheo-panel-header[data-panel=0], div.rheo-panel-body[data-panel=0],
//       div.rheo-panel-header[data-panel=1], div.rheo-panel-body[data-panel=1]
//
// A panel is not a wrapper element because a hat is pinned to the
// scroller's edges with `position: sticky`, and a sticky element is clamped
// inside its parent: MEASURED in `docs/spikes/contents-stack/`, hats inside a
// per-panel box float mid-stack. `display: contents` on a wrapper would also
// work and was not taken, for its accessibility quirks.
//
// `..panels` — what `panel(..)` and `frame(..)` return, in order. `none`, such
//   as a panel below its `min-entries`, is skipped. With no panels left the
//   stack emits nothing at all, its responsive rules included.
//
// WHERE THE STACK SITS:
//
// `side` — which edge the stack is pinned to, `right` (the default) or
//   `left`. It mirrors the frame of every panel in the stack (see
//   `contents.css`'s `side: left` block) AND picks the side `reserve` pads,
//   so the room made for the box is on the side the box is actually on.
// `breakpoint` — a CSS length, or `none`. BELOW this viewport width the stack
//   drops out of its pinned column and into the flow above the content: a
//   rail beside the text has nowhere to sit on a phone. Below it too, a tap
//   on a FOLDED panel's hat opens that panel's rows in place instead of
//   following the hat's link; a tap on an open hat follows it. Emits
//   `data-breakpoint`.
//
//   `none` emits no width-keyed CSS at all and hands the whole responsive
//   decision to the project's own stylesheet — including `reserve`, which is
//   width-keyed too. Worth doing wherever the project ALSO has its own rules
//   at the same width (a two-column layout, say), because the breakpoint
//   cannot be a custom property and would otherwise be written twice with
//   nothing keeping the two copies in step.
//
//   This is a Typst parameter and not a CSS variable because A CUSTOM PROPERTY
//   CANNOT BE USED IN AN `@media` QUERY — `@media (max-width: var(--x))` does
//   not work in any browser. So the breakpoint rule is the one rule this
//   package emits per page instead of shipping in `contents.css`.
// `reserve` — a CSS selector to pad on the side the stack is on, so the page's
//   own content stays clear of it, or `none`. The stack is `position: fixed`
//   (see `contents` on why it cannot be a column in a flex row), so it takes
//   no space in the flow and something has to make room for it.
//
//   `auto` (the default) is `"body"` for a pinned stack, and `none` where
//   nothing is pinned — under `wrap`, whose container places the stack, and
//   under `breakpoint: none`, where the project owns the reservation. An
//   explicit selector with either of those is an error rather than ignored.
//
//   THE PADDING IS THE BOX'S ROOM, AND THE BOX IS SEATED IN IT. It is the
//   panel's width plus ONE `--rheo-panel-gap`, and `contents.js` places the box
//   a gap beyond the element's content edge, so the box ends flush with the
//   element's outer edge. An element that centres itself (`max-width` and
//   `margin: auto`) therefore centres text and box as one group, without this
//   package knowing the column's width.
// `offset-selector` — optional CSS selector for the project's own sticky
//   header. When given, the script measures that element, pins the box flush
//   beneath it, and scrolls a clicked section to just below it. When `none`,
//   `--rheo-panel-top` is used as-is.
// `align-selector` — optional CSS selector for something the stack should line
//   up with BEFORE the reader has scrolled, typically the first section's own
//   header. The script takes whichever of this and the sticky-header offset is
//   lower on the page, so the stack starts level with that element and then
//   rises with it until it pins under the header — which is what `position:
//   sticky` would do if the stack could be a column, and it cannot.
// `wrap` — a function applied to the finished stack (the aside) before it is
//   emitted, so a caller can place it in a container of its own choosing
//   instead of the package pinning it with `position: fixed`. When given, the
//   stack carries `data-rheo-panel-wrapped` and the CSS drops it back into the
//   flow, since its container now decides where it sits.
//
// HOW IT SCROLLS:
//
// `scroll` — one of three:
//   - `"follow"` (default): the stack is a scroll container, and it keeps the
//     active row on the focal line as the reader scrolls the page.
//   - `"free"`: a scroll container that stays where the reader puts it.
//     Folding still never moves the row under them. Emits
//     `data-follow="false"`.
//   - `"none"`: not a scroll container at all — no height cap, no overflow,
//     hats not sticky, so a wheel or touch over it scrolls the page. The
//     stack is as tall as its content. Emits `data-scroll="false"`.
//   The fourth combination the two flags this replaced allowed — not
//   scrolling, yet following — had no meaning, which is why it is one
//   argument.
// `focal` — where the active row is held under `scroll: "follow"`, as a
//   fraction of the scroller's height from its top (default `0.33`).
// `fit` — `false` (default) or `true`. True fits the stack to a SHORT WINDOW:
//   when the window is not tall enough to show the whole stack, its inactive
//   parts collapse to thin SLIVERS, one level at a time from the top down,
//   until it fits. Fit level 1 turns every non-current panel's hat into a
//   grey bar strip (even under `strips: "row"`); level 2 also slivers every
//   inactive row at `data-level="1"`; level k+1 every inactive row at
//   `data-level="k"`, down to the deepest. The pass stops at the first level
//   that fits, so a tall enough window changes nothing. A reader's own unfold
//   always wins: a row or hat opened with its fold arrow, and everything in
//   it, is never slivered. When the deepest level still does not fit, the
//   stack scrolls instead, capped to the window, even under `scroll: "none"`.
//   A sliver is still its link, and shows its title on hover and focus.
//   Nothing changes in the topbar (below `breakpoint`) or when the stack is
//   folded to its bar. Emits `data-fit="true"`.
//
// HOW IT LOOKS:
//
// `bar` — `none` (default), the bar's label as content (e.g. `[contents]`),
//   or `(label: .., icon: ..)` to put an icon (e.g. `">_"`) in the accent
//   before the label. Given, the stack opens with a small BAR above all its
//   panels: the icon, the label, and at the right edge an up-arrow link to
//   the top of the page and, last, a fold button (`.rheo-stack-bar-fold`)
//   whose click area is the whole bar: it folds the stack down to the bar and
//   unfolds it again (see `contents.js` for `data-autofold`). The bar sits
//   OUTSIDE the scroller, so it never scrolls away and never offsets a sticky
//   hat; a scrolling stack's height cap makes room for it. Emits
//   `data-bar="true"`.
// `joined` — `false` (default) draws each panel as a box of its own with a gap
//   between them. `true` draws the whole stack as ONE compact box: the bar (if
//   any) is its header and every panel follows with no gap, separated by
//   hairlines inside a single outer border. Emits `data-joined="true"`.
// `compress` — `none`, or how many panels either side of the current one keep
//   a full hat. Further than that a hat is a STRIP, `--rheo-panel-strip-height`
//   tall with its title shown on hover, so a long book's stack stays short.
//   Needs a panel with `state: "current"`; without one nothing is a strip.
// `strips` — how a strip looks, under `compress` or `fit`: `"bar"` (default)
//   is the grey bar described under `compress`; `"row"` draws it as a SLIM ROW
//   on the page background, a little taller than the bar, with the panel's
//   title visible and clickable (its `href`). On hover a row only fills with a
//   light wash: no label drops down and the height never changes. Emits
//   `data-strips="row"`.
// `aria-label` — the name of the scroller's `nav` landmark.
//
// A BOOK:
//
// `live` — for a whole book printed on ONE page (default `false`). The
//   script, not the build, then decides which panel is current: the one whose
//   part of the page holds the reading position. A panel's part runs from its
//   START — the element its `href` points at when that is a same-page `#id`,
//   else its first row's target — to the next panel's start; a panel with
//   neither has none and keeps its build-time state. As the reader crosses
//   into a panel's part it becomes current and opens, earlier panels turn
//   read and fold, later ones unread and fold, and strips, sticky offsets and
//   the page-progress hat follow. A panel forced `open: true` stays open.
//   The build writes the same thing for the page's top: the panel with
//   `state: "current"`, or the first, is current, with every state derived
//   from it, so the HTML is right before any script runs. Emits
//   `data-live="true"` and, with `compress`, `data-compress` on the stack.
//
// A SITE SETS THESE ONCE. Every page of a site places its stack the same way,
// so the intended use is a configured stack defined in one place and handed to
// every caller — `#let site-stack = stack.with(..)`, then `site-stack(..)` for
// a hand-built stack and `contents.with(stack: site-stack)` for a page's own.
//
// EVERY HAT IS STICKY AT BOTH ENDS. Its `top` is the summed height of the hats
// before it and its `bottom` of those after, so earlier pages' hats pile at
// the top of the scroller and later pages' at the bottom. Both are pure
// functions of the hat's position and the hat heights, so they are written
// here as counts (see `frame`'s `place`) and `contents.css` multiplies them
// out. Measured in `docs/spikes/contents-stack/`: it only works because every
// hat is a direct child of the scroller.
// Named arguments `stack` took before 0.2.1, with what replaced each.
#let _STACK-RENAMED = (
  follow: "`scroll: \"free\"` for `follow: false`",
  bar-icon: "`bar: (label: .., icon: ..)`",
)

#let stack(
  ..panels,
  side: right,
  breakpoint: "64rem",
  reserve: auto,
  offset-selector: none,
  align-selector: none,
  wrap: none,
  scroll: "follow",
  focal: 0.33,
  fit: false,
  bar: none,
  joined: false,
  compress: none,
  strips: "bar",
  aria-label: "Contents",
  live: false,
) = {
  for (old, new) in _STACK-RENAMED {
    assert(
      old not in panels.named(),
      message: "@rheo/contents-panel: `stack`'s `" + old + "` is gone; use " + new,
    )
  }
  assert(type(fit) == bool, message: "@rheo/contents-panel: `fit` must be true or false — got " + repr(fit))
  assert(
    strips in ("bar", "row"),
    message: "@rheo/contents-panel: `strips` must be \"bar\" or \"row\" — got " + repr(strips),
  )
  assert(
    panels.named().len() == 0,
    message: "@rheo/contents-panel: `stack` takes no named argument "
      + repr(panels.named().keys()) + " — a panel's own options go to `panel` or `frame`",
  )
  // Caught here rather than left to produce a stack that silently stays on the
  // right: `side: "left"` (the string, which is the natural guess) and
  // `side: start` (the logical alignment, which is the other one) are both
  // wrong in a way nothing downstream would report.
  assert(
    side == left or side == right,
    message: "@rheo/contents-panel: `side:` must be `left` or `right`, got " + repr(side),
  )
  assert(
    wrap == none or type(wrap) == function,
    message: "@rheo/contents-panel: `wrap` must be none or a function — got " + repr(wrap),
  )
  assert(
    wrap == none or reserve in (auto, none),
    message: "@rheo/contents-panel: `wrap` and `reserve` cannot be combined — a wrapped "
      + "stack is in the flow and reserves nothing",
  )
  assert(
    breakpoint != none or reserve in (auto, none),
    message: "@rheo/contents-panel: `reserve` is width-keyed, so under `breakpoint: none` "
      + "the project reserves the column itself",
  )
  let reserve = if reserve != auto { reserve } else if wrap == none and breakpoint != none { "body" }
  assert(
    compress == none or (type(compress) == int and compress >= 0),
    message: "@rheo/contents-panel: `compress` must be none or a non-negative int — got " + repr(compress),
  )
  assert(
    scroll in ("follow", "free", "none"),
    message: "@rheo/contents-panel: `scroll` must be \"follow\", \"free\" or \"none\" — got " + repr(scroll),
  )
  // `bar` as one value: its label alone, or the label and an icon.
  let (bar, bar-icon) = if type(bar) == dictionary {
    assert(
      "label" in bar and bar.keys().all(k => k in ("label", "icon")),
      message: "@rheo/contents-panel: `bar` as a dictionary is `(label: .., icon: ..)` — got " + repr(bar),
    )
    (bar.label, bar.at("icon", default: none))
  } else {
    (bar, none)
  }
  assert(type(live) == bool, message: "@rheo/contents-panel: `live` must be true or false — got " + repr(live))
  assert(
    type(focal) in (int, float) and focal >= 0 and focal <= 1,
    message: "@rheo/contents-panel: `focal` must be a number from 0 to 1 — got " + repr(focal),
  )
  let ps = panels.pos().filter(p => p != none)
  for p in ps {
    assert(
      type(p) == dictionary and p.at("rheo-panel", default: false) == true,
      message: "@rheo/contents-panel: `stack` takes what `panel(..)` or `frame(..)` return — got "
        + repr(p),
    )
  }
  if ps.len() == 0 { return none }

  // Where each hat sits relative to the current panel, and whether it is a
  // strip. Panels with no hat take no part: they have no height to sum.
  //
  // `contents.js` RECOMPUTES ALL OF THIS for a live stack each time the
  // current panel changes (its `placesFor`), by the same rule: change one,
  // change both.
  let current = ps.position(p => p.at("state", default: none) == "current")
  // A live stack's page loads at its top, so with no panel marked current
  // the first is, and every state follows from that one.
  if live and current == none { current = 0 }
  let places = ps.enumerate().map(((i, p)) => (
    has: p.hat != none,
    strip: p.hat != none and compress != none and current != none and calc.abs(i - current) > compress,
    side: if current == none or i == current { none } else if i < current { "before" } else { "after" },
  ) + if live {
    (live: true, state: if i < current { "read" } else if i == current { "current" } else { "unread" })
  } else { (:) })
  let count(xs, strip) = xs.filter(x => x.has and x.strip == strip).len()
  let places = places.enumerate().map(((i, x)) => x + (
    offsets: (
      hats-before: count(places.slice(0, i), false),
      strips-before: count(places.slice(0, i), true),
      hats-after: count(places.slice(i + 1), false),
      strips-after: count(places.slice(i + 1), true),
    ),
  ))

  // Both rules are emitted here rather than living in `contents.css` because
  // both are keyed to `breakpoint:`, which cannot be a custom property —
  // `@media (max-width: var(--x))` does not work in any browser. They are
  // exact complements, so there is no width at which both apply.
  let breakpoint-css = if breakpoint == none {
    // `breakpoint: none` — THE PROJECT OWNS THE RESPONSIVE BEHAVIOUR. Nothing
    // keyed to a width is emitted: not the rule that drops the stack into the
    // flow, and not `reserve:`, which is also width-keyed and so cannot stand
    // without it. The project then owns all four things this would have
    // emitted: making the stack `static`, hiding the hats, lifting the
    // scroller's height cap, and reserving the column.
    ""
  } else {
    // BELOW THE BREAKPOINT THE STACK GOES BACK INTO THE FLOW, above the
    // content, rather than disappearing — a pinned rail has no room beside the
    // text on a phone, and the markup is already in the right place to read as
    // an ordinary block, because the stack is emitted BEFORE the document.
    (
      "@media (max-width: " + breakpoint + ") {"
        + " .rheo-stack { position: static; width: auto; max-width: none;"
        + " margin: 0 0 1.5rem; }"
        // NO STICKY HATS: with no height budget there is no scroller for them
        // to pile against, and a sticky hat in the flow would stick to the
        // viewport instead.
        + " .rheo-stack .rheo-panel-header { position: relative; top: auto; bottom: auto; }"
        // NO HAT ON A PHONE FOR A STACK OF ONE. In the flow, directly under the
        // page's own title, it repeats that title and the rule reads as a
        // stray mark; the page-progress fill goes with it, and is no loss. A
        // stack of several keeps its hats — they are the other pages' names,
        // and a folded panel is nothing else.
        + " .rheo-stack-scroll > .rheo-panel-header:first-child:nth-last-child(2) { display: none; }"
        // In the flow there is no viewport to budget against: the stack is as
        // tall as what it holds.
        + " .rheo-stack-scroll { max-height: none; overflow: visible; } }"
    )
    // Above it: keep the page's own content clear of the fixed stack. PADDED
    // ON THE SIDE THE STACK IS ON. Parenthesised, because a `+` at the START
    // of a line inside a code block is read as a unary plus.
    if reserve != none {
      (
        "@media not all and (max-width: " + breakpoint + ") { " + reserve
          + " { " + (if side == left { "padding-left" } else { "padding-right" })
          + ": calc(var(--rheo-panel-width, 18rem)"
          + " + var(--rheo-panel-gap, 2.5rem)); } }"
      )
    }
  }

  let attrs = (
    class: _classes(
      "rheo-stack",
      // Only the non-default side gets a class: `.rheo-stack` already
      // describes the right-hand stack.
      if side == left { "rheo-panel-side-left" },
      if ps.any(p => p.at("rookery", default: false)) { "rheo-panel-rookery" },
    ),
  )
  // `wrap:` hands the stack to a container of the caller's own choosing, and
  // `contents.css` drops a stack carrying this back into the flow.
  if wrap != none { attrs.insert("data-rheo-panel-wrapped", "wrapped") }
  // Each tree level's number column is as wide as the widest number at that
  // level anywhere in the stack, so siblings line up without every row
  // reserving the deepest number's width.
  let num-widths = ()
  for p in ps {
    for (k, w) in p.at("num-widths", default: ()).enumerate() {
      while num-widths.len() <= k { num-widths.push(0) }
      num-widths.at(k) = calc.max(num-widths.at(k), w)
    }
  }
  let num-styles = num-widths
    .enumerate()
    .filter(((k, w)) => w > 0)
    .map(((k, w)) => "--rheo-contents-num-width-" + str(k + 1) + ": " + str(w) + "ch")
  if num-styles.len() > 0 { attrs.insert("style", num-styles.join("; ")) }
  // Read by `contents.js`'s follow loop. Only the non-defaults are written.
  // `"none"` writes only `data-scroll`: the script never follows in a stack
  // that does not scroll, so a second attribute would say nothing new.
  if scroll == "free" { attrs.insert("data-follow", "false") }
  if scroll == "none" { attrs.insert("data-scroll", "false") }
  if bar != none { attrs.insert("data-bar", "true") }
  if joined { attrs.insert("data-joined", "true") }
  if strips == "row" { attrs.insert("data-strips", "row") }
  if fit { attrs.insert("data-fit", "true") }
  if focal != 0.33 { attrs.insert("data-focal", str(focal)) }
  if live {
    attrs.insert("data-live", "true")
    if compress != none { attrs.insert("data-compress", str(compress)) }
  }
  // Read by `contents.js` off the stack.
  if offset-selector != none { attrs.insert("data-offset-selector", offset-selector) }
  if align-selector != none { attrs.insert("data-align-selector", align-selector) }
  // The element `reserve:` pads is the room the stack sits in, so the script
  // seats the stack against it. Only where this package emits that padding:
  // under `breakpoint: none` the project owns the reservation.
  if breakpoint != none and reserve != none { attrs.insert("data-reserve-selector", reserve) }
  // Below the breakpoint a tap on a folded hat opens its rows rather than
  // following the link, so the script needs the width too.
  if breakpoint != none { attrs.insert("data-breakpoint", breakpoint) }

  // Numbers the stacks, so every hat id is unique on its page.
  let n = counter("rheo-contents-stack")
  context if target() != "html" {
    // Paged and EPUB targets get each panel's paged form — a frame's body, a
    // list panel nothing — and no placement at all.
    ps.map(p => p.at("paged", default: none)).filter(x => x != none).join()
  } else {
    n.step()
    context {
      let k = n.get().first()
      // The CSS holds no `<` or `&`, so Typst's text escaping cannot corrupt
      // it. Skipped under `breakpoint: none` rather than hoisting an empty
      // `<style>` into the head.
      if breakpoint-css != "" {
        html.elem("rheo-head", html.elem("style", breakpoint-css))
      }
      let out = html.elem(
        "aside",
        attrs: attrs,
        {
        // The bar comes BEFORE the scroller, outside it.
        if bar != none {
          html.elem("div", attrs: (class: "rheo-stack-bar"), {
            if bar-icon != none {
              html.elem("span", attrs: (class: "rheo-stack-bar-icon", "aria-hidden": "true"), bar-icon)
            }
            html.elem("span", attrs: (class: "rheo-stack-bar-label"), bar)
            html.elem(
              "a",
              attrs: (class: "rheo-stack-bar-top", href: "#", title: "Top", "aria-label": "Back to top"),
              html.elem("svg", attrs: (
                width: "12", height: "12", viewBox: "0 0 24 24", fill: "none",
                stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round",
                "stroke-linejoin": "round", "aria-hidden": "true",
              ), {
                html.elem("path", attrs: (d: "M12 5l0 14"))
                html.elem("path", attrs: (d: "M18 11l-6 -6"))
                html.elem("path", attrs: (d: "M6 11l6 -6"))
              }),
            )
            // Last, so it is the rightmost item. Its `::after` stretches over
            // the whole bar; the top link sits above it.
            html.elem("button", attrs: (
              class: "rheo-stack-bar-fold",
              type: "button",
              "aria-expanded": "true",
              "aria-controls": "rheo-stack-" + str(k) + "-scroll",
              "aria-label": "Fold the contents",
            ), "")
          })
        }
        html.elem("nav", attrs: (class: "rheo-stack-scroll", id: "rheo-stack-" + str(k) + "-scroll", "aria-label": aria-label), {
          for (i, p) in ps.enumerate() {
            let id = if p.hat != none { "rheo-stack-" + str(k) + "-hat-" + str(i) }
            if p.hat != none { (p.hat)(i, id, place: places.at(i)) }
            (p.body)(i, id, place: places.at(i))
          }
        })
        },
      )
      if wrap != none { wrap(out) } else { out }
    }
  }
}

// ---- The show rule -------------------------------------------------------
//
// `contents` does the two things only a show rule over the page CAN do: it
// finds the page's own sections, and it stamps an anchor before each one for
// its row to link to. Then it hands the page's panel to `stack`.
//
// It does NOT take the stack's arguments. Where the stack sits and how it
// behaves are the business of `stack:`, a function from this page's panel to
// the finished stack — `stack` itself by default, or a configured one:
//
//     #let site-stack = stack.with(breakpoint: none, offset-selector: ".site-header")
//     #show: contents.with(stack: site-stack)
//
// Other panels go in the same function, around the page's own:
//
//     #show: contents.with(stack: own => site-stack(..before, own, ..after))
//
// A page whose rows are DATA rather than its own sections has nothing for this
// function to find, and draws them with `stack(panel(entries: .., progress:
// true))` directly.
//
// THE PAGE'S OWN SECTIONS:
//
// `title` — the box's own header text, or `auto` for the document's own title
//   (`set document(title: ..)`), which is what the page is called and so what
//   the panel describing it should be called too. Falls back to "contents"
//   where the document sets no title. MEASURED: `document.title` resolves per
//   vertebra under rheo, not to some bundle-wide value, despite the whole
//   project compiling as one Typst document.
// `separator` — the Typst SELECTOR whose matches become the rows.
//   `heading.where(outlined: true)` by default, so a heading Typst's own
//   `#outline` would skip gets no row either. The reason it is a parameter at
//   all is that a vertebra's sections are not always headings.
//
//   MEASURED against waterline's weeknotes: that template hands its body to
//   rookery's `#ideate` with `separator: heading.where(level: 2)`, which
//   CONSUMES those headings and re-emits each section title as a raw
//   `html.elem("h2", ..)`. rookery's own `core/0.1.0/src/outline.typ` states
//   the rule — an idea "only ever becomes [a heading] on the PAGED target ...
//   never on html/epub". So on the html target that page has eight visible
//   sections and `query(heading)` finds none of them, and no default this
//   package could pick would fix that.
//
//   Passing the selector those sections DO match — for a rookery, the figure
//   its ideas are built from — points the box at them instead:
//
//       #show: contents.with(separator: figure.where(kind: <rookery-idea>))
//
//   The selector is supplied by the CALL SITE, not imported here: this package
//   has no dependency on `@rookery/core` and must not grow one. `entry-title`
//   and `entry-depth` above read whatever it names, and `title-of:`/`depth-of:`
//   override them for an element they do not fit.
// `title-of` — entry -> label content. `auto` uses `entry-title`.
// `depth-of` — entry -> integer rung. `auto` uses `entry-depth`.
// `levels` — entry depths to include, outermost first, or `auto`.
//
//   `auto` (the default) takes EVERY DEPTH THE PAGE ACTUALLY USES, each one a
//   level of the tree. A fixed `(1, 2)` was the first design and is wrong for a large class
//   of real vertebrae: a project whose template supplies the page title
//   typically starts its sections at `==`, never using `=` at all. MEASURED
//   against waterline's weeknotes, where every section is a `==` — with a fixed
//   `(1, 2)` every row came out as an indented SUBSECTION hanging off a thread
//   with no parent, numbered `0.1`, `0.2`, because the depth-2 heading was
//   being read as the second level of a hierarchy whose first level was empty.
//   Deriving from what the page uses is right for both conventions, and for a
//   flat `separator:` whose entries all sit at one depth, with no
//   configuration in any of the three cases.
//
//   An explicit list is still honoured, and is also normalised against the
//   depths present: passing `(1, 2)` to that same weeknote yields the same
//   result `auto` does rather than reinstating the bug.
// `numbered` — the number drawn beside each row: `true` (the default) for the
//   package's own counting (`1`, `1.1`, …, over the tracked levels), `false`
//   for none, or a function from an entry to its number, a string or content.
//   The function receives the resolved entry, `(title, depth, loc)` with
//   `depth` as `depth-of` read it, so a caller whose sections already carry
//   their own numbers (a book's `2.1`) can put them where the rows line up
//   rather than baking them into the label.
//
// THE PAGE'S OWN PANEL — see `panel`:
//
// `top` — draw the jump-to-top arrow in the hat.
// `state` / `open` / `fold` — its state is `"current"` unless the caller says
//   otherwise, since a page is what the reader is reading.
//
// WHERE IT GOES:
//
// `stack` — a function taking this page's panel (or `none`, for a page with
//   no sections) and returning the stack to draw; see above. `stack` by
//   default, so a call with no arguments draws a stack of one with every
//   placement default.
#let _CONTENTS-MOVED = (
  "entries": "draw rows given as data with `stack(panel(entries: .., progress: true))`",
  "before": "pass `stack: own => stack(..before, own, ..after)`",
  "after": "pass `stack: own => stack(..before, own, ..after)`",
  "number-of": "pass the function as `numbered:`",
)

#let contents(
  title: auto,
  separator: heading.where(outlined: true),
  title-of: auto,
  depth-of: auto,
  levels: auto,
  numbered: true,
  top: true,
  state: "current",
  open: auto,
  fold: none,
  stack: stack,
  ..rest,
) = {
  // `..rest` is there to name what moved, rather than leave Typst's bare
  // "unexpected argument". Every placement argument `contents` used to pass
  // through now belongs to `stack:`.
  for k in rest.named().keys() {
    let why = _CONTENTS-MOVED.at(k, default: none)
    assert(
      false,
      message: "@rheo/contents-panel: `contents` takes no `" + k + "` — "
        + if why != none { why } else {
          "placement and behaviour are the stack's, so pass `stack: stack.with(" + k + ": ..)`"
        },
    )
  }
  assert(
    rest.pos().len() == 1,
    message: "@rheo/contents-panel: `contents` is a show rule: `#show: contents.with(..)`",
  )
  let doc = rest.pos().first()
  assert(
    type(stack) == function,
    message: "@rheo/contents-panel: `stack` must be a function from the page's panel to a stack — got "
      + repr(stack),
  )
  assert(
    type(numbered) == bool or type(numbered) == function,
    message: "@rheo/contents-panel: `numbered` must be true, false or a function — got " + repr(numbered),
  )

  // ---- Which headings are on THIS output page --------------------------
  //
  // `region` brackets the page: stepped once just before the document and once
  // just after it, so every heading rendered in between reads the same value
  // and everything outside reads a different one. A counter's value AT A
  // LOCATION is monotonic in document order, which is what makes this a usable
  // "is it inside my brackets" test, and it is plain Typst — no rheo needed.
  //
  // Two earlier attempts are worth not repeating:
  //
  //   `state("rheo-handle")` at the heading's location gives the handle of the
  //   VERTEBRA THAT AUTHORED the heading, which is not the same thing as the
  //   page that renders it. MEASURED against waterline's weeknotes, whose
  //   template transcludes each section from an idea vertebra of its own: the
  //   page renders eight `==` sections and the handle filter admitted three
  //   headings, none of them those eight.
  //
  //   Walking the `doc` content tree misses any heading produced inside a
  //   `context` block, which is unresolved content until layout. Same page,
  //   same measurement: zero headings found, box absent entirely.
  //
  // Both steps and every read happen at the top level, so nothing here puts
  // `doc` inside a container — see the note further down on why that matters.
  let region = counter("rheo-contents-region")
  let label-of = if title-of == auto { entry-title } else { title-of }
  let rung-of = if depth-of == auto { entry-depth } else { depth-of }

  // `separator: idea` is sugar, recognised by NAME. `idea` is a plain function
  // rather than an element, so it cannot be queried and cannot be compared
  // against anything this package is allowed to import; `repr` of a named
  // function is its name (measured: `repr(heading)` is "heading"), which is
  // enough to spot the one case worth sugaring without a dependency.
  //
  // The call site still imports `idea` from `@rookery/core` itself — passing
  // it is what says "this is a rookery" — and a project that would rather be
  // explicit can always write the resolver's two halves out by hand.
  let rookery = type(separator) == function and repr(separator) == "idea"
  // What the anchor show rule attaches to. For a rookery that is the figure an
  // idea is built from; `separator` itself is not a selector there.
  let anchor-on = if rookery { _idea-selector } else { separator }

  // Must be called from a context INSIDE the brackets, where `region.get()` is
  // this page's own value. Returns the page's tracked headings, their ids, and
  // the depths those headings actually occupy.
  let resolve() = {
    let v = region.get()
    // Entries are `(title, depth, loc)` whichever resolver produced them, so
    // everything downstream — ids, numbering, rows, anchors — is shared.
    let mine = if rookery {
      _idea-entries(region, v)
    } else {
      _plain-entries(region, v, separator, label-of, rung-of)
    }

    // The depths the page actually uses, shallowest first. Everything is
    // indexed against THIS rather than against the `levels` argument, so a
    // level nobody wrote never occupies a rung of the hierarchy.
    let used = mine.map(h => h.depth).dedup().sorted()
    // EVERY depth the page uses; each is a real level of the tree.
    let wanted = if levels == auto { used } else { used.filter(d => d in levels) }
    let all = mine.filter(h => h.depth in wanted)
    (all: all, ids: _ids(all), levels: wanted)
  }

  // Each tracked heading gets an empty anchor div immediately BEFORE it, rather
  // than an `id` written onto the heading itself. Replacing the heading would
  // mean re-emitting it — `html.elem("h" + str(it.depth + 1), ..)` — and that
  // discards whatever the project's own `show heading` rule does to it, which
  // for a template that numbers or decorates its headings is the visible half.
  // Returning `it` unchanged after the anchor leaves every other rule intact
  // and still gives the script something to measure.
  //
  // The id is looked up in the SAME `ids` array the links are built from, by
  // the heading's own location, so the two cannot disagree. `resolve()` runs
  // again per heading rather than being computed once and captured: the value
  // it needs is only correct inside the brackets, and the show rule is the only
  // thing here that runs there.
  let body = {
    show anchor-on: it => {
      context {
        let r = resolve()
        let i = r.all.position(h => h.loc == it.location())
        if i != none and r.all.at(i).at("id", default: none) == none {
          html.elem("div", attrs: (class: "rheo-contents-anchor", id: r.ids.at(i)))
        }
      }
      it
    }
    doc
  }

  // ---- Why `doc` is NOT wrapped in anything -----------------------------
  //
  // The obvious layout for this is the one the reference design uses: a flex
  // row wrapping the article in one column and the box in the other. It cannot
  // be done here, and the reason is a hard Typst rule rather than a preference.
  //
  // MEASURED against waterline's weeknotes: `#show: contents` at the top of a
  // vertebra composes OUTSIDE the project's own template, so the template's
  // content — including its `set document(title: ..)` — lands inside whatever
  // this function wraps `doc` in, and Typst fails the compile outright with
  // "document set rules are not allowed inside of containers". ANY element
  // around `doc` triggers it, so an entire class of real vertebrae — every one
  // whose template sets the document title, which is most of them — could not
  // use this package at all.
  //
  // So `doc` stays exactly where it was, at the top level, and the box is
  // emitted as its SIBLING and positioned by CSS alone. `contents.css`
  // declares its variables on `:root` for the same reason: there is no wrapper
  // element to hang them on.
  context {
    if target() != "html" {
      // PDF and EPUB get the document untouched, and no brackets either. A
      // sticky box with a scroll progress bar has no meaning on a page that
      // does not scroll, and both those targets have their own outline
      // mechanisms — EPUB's is core's `collect_headings`, cited at the top of
      // this file.
      doc
    } else {
      region.step()
      // Inside the brackets, so `resolve()` sees this page.
      context {
        let r = resolve()
        let nums = _numbers(r.all, r.levels)
        let list = r.all.enumerate().map(((i, h)) => (
          title: h.title,
          target: "#" + r.ids.at(i),
          depth: r.levels.position(l => l == h.depth) + 1,
          number: if type(numbered) == function { numbered(h) } else if numbered { nums.at(i) },
          id: r.ids.at(i),
        ))
        let heading-text = if title == auto {
          let t = document.title
          if t == none { "contents" } else { t }
        } else {
          title
        }
        // The page's own panel, drawn by `panel`, inside the stack `stack:`
        // draws. Nothing about where it sits is decided here.
        //
        // An empty page has no panel of its own (`panel` returns `none` below
        // one entry); `stack` still gets called with it, so a stack of other
        // panels still draws, and a stack with nothing in it emits nothing at
        // all rather than an empty box.
        stack(panel(
          entries: list,
          title: heading-text,
          top: top,
          state: state,
          open: open,
          fold: fold,
          // In rookery mode the stack is emitted INSIDE the idea box it lists
          // the sections of, so it inherits that box's inline `--idea-*`
          // theme; `rookery:` adds the class `contents.css` maps them under.
          rookery: rookery,
          // The page-progress track is this panel's hat, and no other's.
          progress: true,
        ))
      }
      body
      region.step()
    }
  }
}
