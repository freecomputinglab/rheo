// @rheo/contents-panel — the frame, on its own.
//
// The box `contents` draws is two objects, not one. There is a FRAME — a left
// rule with the content padded off it, a bottom rule closing it, and a hat
// hanging over the top of that rule with a name sitting on the end of it — and
// there is a LIST inside the frame that tracks the reader. Only the second has
// anything to do with contents.
//
// Every fiddly part of this package is in the first: the hat's lift, the corner
// it makes with the left rule, the negative margin pulling it back over that
// rule, the track offset that starts at the rule's tip rather than the header's
// left edge. A project wanting that frame around something else — an
// about-the-author note beside a homepage, say — had to restate all of it. So
// it is a function here, and `contents` is one caller of it:
//
//     #import "@rheo/contents-panel:0.2.2": frame, stack
//     #stack(frame(title: "about the author")[
//       Lachlan Kermode writes here.
//     ])
//
// The frame carries NO script and no state of its own. `contents.js` places
// the stack it sits in, and tracks rows only in a panel that has
// `.rheo-contents-link`s, of which a bare frame has none.

// Class attribute from parts, dropping the absent ones. `frame`'s callers pass
// their own classes as `none` when they have none, and `none` in a class list
// would land in the html as the word "none".
#let _classes(..names) = names.pos().filter(n => n != none and n != "").join(" ")

// ---- Text extraction -----------------------------------------------------

// A markup space, as an element function. Typst gives a run of whitespace in
// markup its own element rather than folding it into the neighbouring text,
// and that element carries NO fields at all — no `text`, no `children`, no
// `body` — so every branch below misses it.
#let _SPACE = [ ].func()

// Content -> plain string, for the slug and a hat's `data-label`. Private,
// like every `_` name here. Same shape as `@rheo/sitemap`'s
// `core.typ` `plain`, restated rather than imported: this package deliberately
// has no dependency on that one.
//
// THE SPACE CASE IS NOT AN EDGE CASE. Any heading mixing text with inline
// markup is a sequence whose word gaps are `_SPACE` elements, and without the
// branch below they vanish: `== Planning with \`beads\`` came out
// "Planning withbeads", both as the row's label and — worse, because it is a
// url — as the anchor `#planning-withbeads`. MEASURED on waterline's
// ohrg.org: 5 rows across 3 posts, every one of them a heading carrying a
// `raw` or an `emph`. A heading of plain text has no `_SPACE` children to
// lose, which is why this survived the demo.
//
// `linebreak` collapses to a space for the same reason a browser does it: a
// row is one line, and the two halves of a broken heading must not run
// together into one word.
#let _plain(c) = {
  if type(c) == str {
    c
  } else if type(c) != content {
    ""
  } else if c.func() == _SPACE or c.func() == linebreak {
    " "
  } else if c.has("text") {
    c.text
  } else if c.has("children") {
    c.children.map(_plain).fold("", (a, b) => a + b)
  } else if c.has("body") {
    _plain(c.body)
  } else {
    ""
  }
}

// WHAT `frame` RETURNS IS A PANEL, NOT A BOX. A panel is a dictionary holding
// its two parts — the hat and the body — as functions of the panel's index in
// a stack, and it is drawn only when it is handed to `stack` (in `lib.typ`),
// which owns everything about where the panels sit. The two parts are built
// late, by the stack, because each carries the panel's `data-panel` index and
// the body is labelled by an id on the hat, and only the stack knows either.
//
// Why two parts and no wrapper: a stack pins each hat to an edge of its
// scroller with `position: sticky`, and a sticky element is clamped inside its
// PARENT. So a hat must be a direct child of the scroller, and a panel exists
// in the markup only as the `data-panel` index its hat and body share. See
// `docs/spikes/contents-stack/readme.md`.
//
//     #import "@rheo/contents-panel:0.2.2": frame, stack
//     #stack(frame(title: "about the author")[Some prose.])
//
// The keys are `rheo-panel` (a marker `stack` checks), `hat` (`none`, or
// `(index, id, place: (:)) => content`), `body` (`(index, hat-id, place: (:))
// => content`), `state`, `open`, `rookery`, and `paged`, what the panel is on a
// target that is not html. `place` is what the stack decided about the hat:
// `strip` (draw it as a strip), `side` (`"before"` or `"after"` the current
// panel, or `none`) and `offsets`, the counts of full hats and strips before
// and after it, which `contents.css` turns into its sticky `top` and `bottom`.
// A LIVE stack (`stack(live: true)`) also passes `live: true` and the
// panel's `state` as the stack derived it, which then replaces the panel's
// own for both parts; see `stack`.
//
// `title` — the name on the hat, or `none` for no hat at all. `panel` calls
//   it the same thing.
// `label` — the hat's name as plain text, for `data-label` (a strip shows it
//   on hover). `auto` derives it from `title`.
// `state` — `"read"`, `"current"`, `"unread"` or `none`: where the panel sits
//   in the reader's progress through a book. Set as `data-state` on the hat
//   and the body, which is all it does here; `contents.css` styles it, and
//   `stack` finds the current panel by it.
// `open` — `true`, `false` or `auto`. A folded panel is its hat alone, its
//   body collapsed out of the stack. `auto` is open when `state` is
//   `"current"` or `none`, so a book's other pages fold to their titles.
// `top` — draw the jump-to-top arrow at the right of the hat. A plain `<a
//   href="#">`, so it works with no script; `contents.js` upgrades it to a
//   smooth scroll.
// `aria-label` — the body's accessible name when it has no hat. A body with a
//   hat is named by it, through `aria-labelledby`.
// `rookery` — adopt `@rookery/core`'s `--idea-*` palette. A stack holding a
//   rookery panel carries `.rheo-panel-rookery`; see "Adopting the rookery's
//   theme" in `contents.css`.
// `class` — the panel's own class, on BOTH its elements, since there is no
//   element wrapping the two to hang it on.
// `hat-class` — extra classes on the hat alone.
// `body-class` / `body-attrs` — extra classes and attributes on the body
//   alone.
//
// WHERE THE PANEL SITS IS NOT HERE. `side`, `offset-selector`,
// `align-selector`, the reserved column and `wrap` are all `stack`'s: two
// panels in one placed box cannot sit in two places.
#let _STATES = ("read", "current", "unread")

#let _frame(
  title: none,
  label: auto,
  state: none,
  open: auto,
  top: false,
  aria-label: none,
  rookery: false,
  class: none,
  hat-class: none,
  body-class: none,
  body-attrs: (:),
  toggle: false,
  body,
) = {
  assert(
    state == none or state in _STATES,
    message: "@rheo/contents-panel: `state` must be \"read\", \"current\", \"unread\" or none — got "
      + repr(state),
  )
  assert(
    open == auto or type(open) == bool,
    message: "@rheo/contents-panel: `open` must be auto, true or false — got " + repr(open),
  )
  let is-open = if open == auto { state == none or state == "current" } else { open }
  // What the stack decided wins over the panel's own state: a live stack
  // derives every panel's state from which one is current (see `stack`).
  let state-in(place) = place.at("state", default: state)
  let folded-in(place) = {
    let s = state-in(place)
    let o = if open == auto { s == none or s == "current" } else { open }
    if o { none } else { "rheo-panel-folded" }
  }
  // An `open:` the caller forced, written for a live stack's script, which
  // otherwise folds every panel but the current one.
  let forced(attrs, place) = {
    if place.at("live", default: false) and type(open) == bool {
      attrs.insert("data-open", if open { "true" } else { "false" })
    }
    attrs
  }
  let name = if label != auto { label } else if title == none { none } else { _plain(title) }
  (
    rheo-panel: true,
    rookery: rookery,
    state: state,
    open: is-open,
    // PAGED AND EPUB TARGETS GET THE BODY ALONE. A hat and two rules are a
    // pinned box's furniture, and there is nothing to pin on a page.
    paged: body,
    hat: if title == none { none } else {
      (index, id, place: (:)) => {
        let state = state-in(place)
        let folded = folded-in(place)
        let strip = place.at("strip", default: false)
        let side = place.at("side", default: none)
        let attrs = (
          class: _classes(
            "rheo-panel-header",
            hat-class,
            class,
            folded,
            if strip { "rheo-panel-strip" },
            if side != none { "rheo-panel-" + side },
          ),
          id: id,
          "data-panel": str(index),
        )
        if state != none { attrs.insert("data-state", state) }
        if name != none { attrs.insert("data-label", name) }
        let attrs = forced(attrs, place)
        // THE HAT'S STICKY OFFSETS, as counts. Each is a pure function of
        // where the hat sits and how tall the hats around it are, so they are
        // written here and combined with the two height properties in
        // `contents.css`: no script measures anything.
        let o = place.at("offsets", default: none)
        if o != none {
          attrs.insert(
            "style",
            "--rheo-panel-hats-before: " + str(o.hats-before)
              + "; --rheo-panel-strips-before: " + str(o.strips-before)
              + "; --rheo-panel-hats-after: " + str(o.hats-after)
              + "; --rheo-panel-strips-after: " + str(o.strips-after),
          )
        }
        html.elem("div", attrs: attrs, {
          html.elem("span", attrs: (class: "rheo-panel-title"), title)
          if top {
            html.elem(
              "a",
              attrs: (
                class: "rheo-panel-top",
                href: "#",
                title: "Top",
                "aria-label": "Back to top",
              ),
              "\u{2191}",
            )
          }
          // The fold arrow, last so it sits after the top arrow. Its glyph
          // is drawn by `contents.css` and its click is wired by
          // `contents.js`, which owns the panel's fold from then on.
          if toggle and open != false {
            html.elem(
              "button",
              attrs: (
                class: "rheo-panel-toggle",
                type: "button",
                "aria-expanded": if folded == none { "true" } else { "false" },
                "aria-label": "Sections of " + if name == none { "" } else { name },
              ),
            )
          }
        })
      }
    },
    body: (index, hat-id, place: (:)) => if body == none { none } else {
      let state = state-in(place)
      let attrs = (class: _classes("rheo-panel-body", body-class, class, folded-in(place)), "data-panel": str(index))
      if state != none { attrs.insert("data-state", state) }
      let attrs = forced(attrs, place)
      if hat-id != none {
        attrs.insert("role", "group")
        attrs.insert("aria-labelledby", hat-id)
      } else if aria-label != none {
        attrs.insert("role", "group")
        attrs.insert("aria-label", aria-label)
      }
      html.elem("div", attrs: attrs + body-attrs, body)
    },
  )
}

// `frame` is `_frame` without `toggle`, the hat's fold arrow. A frame's body is
// anything at all, so only `panel`, whose body is rows, knows there is
// something to fold, and it alone passes `toggle`.
//
// The names `frame` took before 0.2.1 are caught here with the new name in the
// message, rather than left to Typst's bare "unexpected argument".
#let _RENAMED = (
  "cap-text": "title",
  "aside-class": "class",
  "box-class": "body-class",
  "box-attrs": "body-attrs",
)

#let frame(..args) = {
  assert(
    "toggle" not in args.named(),
    message: "@rheo/contents-panel: `frame` takes no `toggle`; a panel with rows gets its fold arrow by itself",
  )
  for (old, new) in _RENAMED {
    assert(
      old not in args.named(),
      message: "@rheo/contents-panel: `frame`'s `" + old + "` is now `" + new + "`",
    )
  }
  _frame(..args)
}
