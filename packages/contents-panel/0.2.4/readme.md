# @rheo/contents-panel

A contents box pinned beside a page, each row filling left to right as the
reader moves through the section it names. One `#show` rule at the top of a
vertebra, and nothing else:

```typst
#import "@rheo/contents-panel:0.2.4": contents

#show: contents
```

The rows come from the page's own headings. Clicking one scrolls to it; the
row for the section being read fills in proportion to how far through it the
reader is; rows already passed stay marked. Below a breakpoint the box is not
drawn at all.

Where the box sits, and how it behaves, is the stack's business, not
`contents`'s. `contents` takes `stack:`, a function from the page's own panel
to the finished stack (`stack` by default), so placement is passed as
`#show: contents.with(stack: stack.with(side: left))`. See *Stacks*, and
*A site sets its stack once*.

Modelled on the contents box at [anil.recoil.org](https://anil.recoil.org),
whose `toc.js` is the source of the progress geometry here — a section runs
until the next entry at the same depth or shallower, which is what keeps a
top-level row filling while its own subsections scroll past.

## What it emits

A stack holding the page's own panel, plus one empty
`<div class="rheo-contents-anchor" id="...">` before each entry to scroll to:

```html
<aside class="rheo-stack">
  <nav class="rheo-stack-scroll" aria-label="Contents">
    <div class="rheo-panel-header rheo-contents-hat" id="rheo-stack-1-hat-0" data-panel="0">…</div>
    <div class="rheo-panel-body rheo-contents-box" data-panel="0" role="group"
         aria-labelledby="rheo-stack-1-hat-0"><ol class="rheo-contents-list">…</ol></div>
  </nav>
</aside>
```

Under `separator: idea` there is no anchor: a row links to the idea's own id
(`#idea:26w38-rheo`), which rookery already puts on its heading.

**Three prefixes.** `rheo-stack-*` is the one placed box and its scroller,
and a project's own layout rules belong on `.rheo-stack`. `rheo-panel-*` is
the frame of each panel in it — the two rules, the hat, the title, the arrow —
which is also all a bare `frame` emits; see *The frame on its own*.
`rheo-contents-*` is the list. See *Stacks* for more than one panel.

**The document is not wrapped in anything**, and that is not a stylistic
choice. `#show: contents` at the top of a vertebra composes *outside* the
project's own template, so the template's content — including its
`set document(title: ..)` — would land inside any element this package put
around it, and Typst rejects that outright with *"document set rules are not
allowed inside of containers"*. Measured against waterline's weeknotes: a flex
wrapper, the obvious layout, fails the compile for every vertebra whose
template sets a document title, which is most of them.

So the stack is a *sibling* of the page's content, `position: fixed`, and
the stack's `reserve:` pads the page to keep clear of it. The padding is the box's room:
the script measures the reserved element's content edge on the panel's side and
seats the box one `--rheo-panel-gap` beyond it, so an element that centres
itself (`max-width` and `margin: auto`) centres text and box as one group, with
no dead gutter between them, without the package knowing the column's width. It
is re-measured on resize and once fonts load, and never runs further out than
the viewport's edge. Until the script runs, under `reserve: none`, and wherever
the box is not itself `fixed` (a phone, a `wrap:`), it stays anchored to the
viewport's edge by `--rheo-panel-right` / `-left`, and a project rule that sets
that offset itself keeps it. The practical difference from a sticky column is
that the box is pinned from the first pixel of scroll rather than travelling
with the page. Once it has pinned, the text scrolling up behind it is faded out
over its bottom rule.

## Two progress signals

A row fills to show how far through **that section** the reader is. The hat
fills to show how far through **the whole page** they are — set as
`--rheo-contents-page-progress` on the box and drawn as a gradient behind the
title, so nothing is added to the markup.

`--rheo-panel-hat-pad-top` and `-bottom` give the title room inside the hat,
so the fill does not start flush against the top of the letterforms.

The arrow is centred on the hat rather than sharing the title's baseline —
at 1.5× the text size it would otherwise stand proud of the track and stay
uncovered when the bar reaches the end of the page.

The track covers the whole hat, border box to border box. On a filled hat (read,
or current in a stack of several) the wash is of the page colour instead, since
a wash of the accent on the accent would not show.

`--rheo-contents-page-fill` is that wash, a little darker than a row's fill:
the row fill sits under small type in a narrow band, where the title is a
larger and more open target, so the same value reads lighter there. Fainter
values were tried first and do not read as a bar at all. It has to be mapped
explicitly in rookery mode rather than derived from the accent: a custom
property substitutes its `var()`s where it is **declared**, so the `:root`
default had already resolved against the package's own accent before the
rookery block changed it, and the track came out blue on a green site.

The title defaults to `auto`, meaning the document's own
`set document(title: ..)`. Measured: that resolves per vertebra under rheo,
despite the whole project compiling as one Typst document.

## A closed, padded box

Each panel is a closed box: a 1px hairline on all four sides, the accent on the
one edge facing away from the prose (2px, `--rheo-panel-rule-width`), rounded at
3px. The hat is its header band, with a rule under it and the title and the
way back to the top inside; the body holds the rows. The two are siblings in
the markup, so the hat draws the top of the box and the body the rest. A folded
hat, or a hat with no body, is the whole box on its own and is closed and
rounded all round. Spacing follows the contents box on anil.recoil.org: the hat
is padded `.3rem .5rem`, the body `.35rem .5rem` with `.25rem` more around the
list, and a row `.1rem .3rem`. A title over a list starts on the rows' number
column. Titles and numbers are set in `--rheo-panel-title-font`, monospace by
default, and a long label ends in an ellipsis rather than wrapping.

Three properties colour the box, each defaulting to a mix of the text colour so
it follows the project's theme:

- `--rheo-panel-rule` is the 1px border (14% of the text colour). In rookery
  mode it is `--idea-border-color`.
- `--rheo-panel-surface` is the body's background (3% of the text colour).
- `--rheo-panel-hat-surface` is the background of unread, folded and plain hats
  (5% of the text colour, over the page colour). It is opaque because hats are
  sticky and rows scroll under them.

`--rheo-panel-pad` is the side padding of the hat and the body (`.5rem`),
`--rheo-panel-rule-width` the accent edge's thickness. In rookery mode the
script copies the idea's padding across resolved, in pixels: passing
`--idea-pad: 0.5em` through as a token drew an 8.8px hat against the idea's
12.7px, since the idea's box is set larger than the panel.

The stack's scroller hides its scrollbar (`scrollbar-width: none`, plus the
WebKit pseudo-element): the bar covered the rows' fold arrows. The stack still
scrolls by wheel, touch and keyboard.

One size governs the whole stack: `--rheo-panel-font-size`, set on the
scroller so every hat, number and label inherits it. In rookery mode it
takes `--idea-label-size`, so the panel is sized as an idea's hat is.

## The frame on its own

That shape is a function, and `contents` is one caller of it. A frame is a
panel, and a panel is drawn by putting it in a stack:

```typst
#import "@rheo/contents-panel:0.2.4": frame, stack

#stack(frame(title: "about the author")[
  Prose the page hands it, rather than a list the package derived.
])
```

The reason to want it is that every fiddly part of this package is in the
frame, not the list: the hat's height, the corner it makes with the left rule,
the track that starts at the rule's tip. A project wanting a second panel
beside its pages — an about-the-author note on a homepage, where a contents
list has nothing to report — had to restate all of it and keep the copy in
step.

`frame` returns a dictionary for `stack` to lay out — its hat and its body,
built late because each carries the panel's index in its stack — not content,
so a bare `#frame(..)` in markup is no longer a box. Where it sits is the
stack's business; see *Where it sits*.

| | |
| --- | --- |
| `title` | the name on the hat, or `none` for no hat at all |
| `label` | the hat's name as plain text, for its `data-label` (`auto` derives it from `title`) |
| `state` | `"read"`, `"current"`, `"unread"` or `none` (see *A book*) |
| `open` | `auto` (default), `true` or `false`; a folded panel is its hat alone (see *A book*) |
| `top` | draw the jump-to-top arrow (default `false`) |
| `aria-label` | the body's accessible name when it has no hat (with a hat, the body is `aria-labelledby` it) |
| `rookery` | adopt `@rookery/core`'s `--idea-*` palette |
| `class` | the panel's own class, on both its hat and its body |
| `body-class` / `body-attrs` | extra classes and attributes on the body |
| `hat-class` | extra classes on the hat |

On the paged and EPUB targets a stack emits each frame's body and nothing else
— the hat and the rules are a pinned box's furniture, and there is nothing to
pin on a page.

`demo/rheo/content/frame.typ` is the worked example, asserted in `check.sh`:
the frame comes out a frame, `title` reaches the hat, and none of the list's
classes ride along.

## Stacks

`stack(..panels)` is ONE placed box holding one or more panels, which scrolls
on its own. Every placement and behaviour argument lives on it — `side`, `reserve`,
`breakpoint`, `offset-selector`, `align-selector`, `wrap`, `scroll`, `focal`,
`fit`, `bar`, `joined`, `compress`, `strips`, `live` — with the meanings and
defaults listed under *Arguments*, plus `aria-label`, the name of its `nav`
landmark (default `"Contents"`). Its positional arguments are
what `panel(..)` and `frame(..)` return, in order; `none`, such as a panel
below its `min-entries`, is skipped, and a stack with nothing left emits
nothing, not even its responsive rules.

```typst
#import "@rheo/contents-panel:0.2.4": frame, stack

#stack(
  frame(title: "first")[Some prose.],
  frame(title: "second")[More prose.],
  offset-selector: ".site-header",
)
```

`contents` draws its page's panel inside a stack too. It hands the panel to
its `stack:` argument, a function from that panel to the finished stack, and
`stack` is the default, so a call with no arguments is a stack of one with every
default and looks as a 0.1.1 panel did. Configure the stack by partially
applying it:

```typst
#show: contents.with(stack: stack.with(side: left, bar: [contents]))
```

Other panels above and below the page's own are written in the same function,
which is also where `compress` goes. Only the page's own hat is the
page-progress track.

```typst
#show: contents.with(
  stack: own => stack(
    panel(title: [Chapter one], href: <one>, entries: (..)),
    own,
    panel(title: [Chapter three], min-entries: 0),
    compress: 1,
  ),
)
```

`own` is `none` on a page with no sections, which `stack` skips.

### A site sets its stack once

Every page of a site places its stack the same way, so define one configured
stack in one place and hand it to every caller: `site-stack(..)` for a
hand-built stack, and `contents.with(stack: site-stack)` for a page's own.

```typst
// site.typ
#import "@rheo/contents-panel:0.2.4": stack
#let site-stack = stack.with(side: left, offset-selector: ".site-header", bar: [contents])

// a vertebra
#import "@rheo/contents-panel:0.2.4": contents
#import "site.typ": site-stack
#show: contents.with(stack: site-stack)
```

A page that wants one more difference writes `stack: site-stack.with(compress: 1)`.

**The markup inside the scroller is flat**: each panel is its hat and then its
body, as siblings, both carrying `data-panel="<index>"`, with no element for
the panel itself. That is deliberate. A stack pins each hat to the
top or bottom edge of its scroller with `position: sticky`, so the hats of
earlier panels pile at the top and later ones at the bottom, and a sticky
element is clamped inside its parent: measured, hats inside a per-panel box
float mid-stack.
`display: contents` on a wrapper would also work, and was not taken for its
accessibility quirks.

The scroller's height is the stack's budget: the viewport less
`--rheo-panel-top` and `--rheo-stack-bottom` (2rem), with
`overscroll-behavior: contain` so a wheel at its ends does not scroll the
page. `--rheo-stack-gap` (1.5rem) separates one panel's body from the next
panel's hat. Every hat has an exact `border-box` height,
`--rheo-panel-hat-height` (one line of title, `--rheo-panel-hat-pad-top` and
`--rheo-panel-hat-pad-bottom`, and the hat's two 1px borders), because placing hats means summing their
heights.

Every hat is `position: sticky` at both ends of the scroller, so the hats of
earlier panels pile at its top and later ones at its bottom while the current
panel's rows scroll between them; see *A book* below for that and for what
`stack`'s `compress`, `scroll`, `focal` and `live` do.

### A bar on top

`bar:` gives the stack a small bar above all its panels: the label in the
muted title colour, and at the right edge an up-arrow link back to the top of
the page. It is the label as content, or `(label: .., icon: ..)` to put an icon
before it, in the accent. There is none by default.

```typst
#show: contents.with(stack: stack.with(bar: (label: [contents], icon: ">_")))
```

The bar is drawn from the box's own properties (`--rheo-panel-rule`,
`--rheo-panel-hat-surface`, `--rheo-panel-accent`, `--rheo-panel-title-font`),
sits outside the scroller so it never scrolls away or offsets a sticky hat,
and is followed by `--rheo-stack-gap`. A scrolling stack's height cap makes room
for it (`--rheo-stack-bar-height`). Under `side: left` its accent edge faces the
prose, and inside a rookery window it is hidden with the hats.
`demo/rheo/content/still.typ` is the worked example.

The bar ends in a fold button (`.rheo-stack-bar-fold`, a disclosure arrow, with
`aria-expanded` and `aria-controls` pointing at the scroller's id). Its click
area is the whole bar; the up-arrow link stays clickable above it.

#### Folding the stack

A click on the bar folds the stack down to the bar alone (the class
`rheo-stack-folded` on the stack) and a second click unfolds it. The scroller
is kept at height 0 and clipped rather than `display: none`, so a script can
still read the expanded height from its `scrollHeight`. The reader's choice
wins.

Another script on the page can ask for a fold, for example to make room below
the stack, by setting `data-autofold="true"` on the `<aside class="rheo-stack">`.
Setting it to anything else, or removing it, withdraws the request. The
attribute is watched, so it can change at any time. A fold the reader made is
never undone by it; a stack the reader opened during an automatic fold stays
open until the request is withdrawn, after which it follows the attribute again.

#### Fitting a short window

`stack(fit: true)` (default `false`; the stack carries
`data-fit="true"`) fits the stack to a window too short to show all of it. Its
inactive parts collapse to thin grey slivers, one level at a time from the top
down, and the stack stops at the first level that fits:

1. every hat but the current panel's becomes a 6px bar strip, even under
   `strips: "row"`;
2. then every inactive row at `data-level="1"` becomes a sliver
   (`--rheo-contents-sliver-height`, 4px);
3. then every inactive row at `data-level="2"`, and so on down to the deepest.

An inactive row is any row off the active path that is not the active row
itself. A window tall enough for the whole stack changes nothing, and nothing
is fitted below the breakpoint or while the stack is folded to its bar.

The reader's own unfold always wins: a row or a chapter hat opened by its fold
arrow, and everything inside it, is never slivered. When the stack still does
not fit at the deepest level, because of such an unfold or because the book is
simply long, it scrolls instead, capped to the window (`data-fit-scroll="true"`),
even under `scroll: "none"`. A sliver is still its link, and shows its number and
title on hover and keyboard focus as a label over the rows below, without
moving them. `demo/rheo/content/fit.typ` is the worked example.

A stack that moves from one level to another eases there: its strips and rows
grow and shrink over `--rheo-contents-fold-time`, as the fold to its bar does,
with `rheo-stack-refitting` on the stack while they move. The first fit on load
does not animate, nor does any under `prefers-reduced-motion: reduce`.

The stack fits itself to the window less `--rheo-stack-bottom`, the room it
keeps clear below it (default `2rem`). It refits on resize and once the page
goes still after a scroll. A script that changes that room, or anything else
the stack fits into, can ask for a fit at once by sending `rheo-stack-refit` to
the stack:

```js
stack.style.setProperty("--rheo-stack-bottom", "12rem");
stack.dispatchEvent(new Event("rheo-stack-refit"));
```

### `strips:`, two looks for a compressed hat

With `compress:` set, every hat further than that from the current panel
shrinks to a strip. `strips: "bar"` (the default) draws it as a 6px grey bar
whose title drops down on hover. `strips: "row"` (the stack carries
`data-strips="row"`) draws it as a slim grey row (the
folded hats' grey), about `1.35rem` tall, with the panel's title visible and clickable
(its `href`) in the muted colour and a hairline between rows. The open panel's
body is the white page background, so the grey rows are the closed panels and
the open one stands out. On hover a row only darkens with a light wash of the
accent: nothing drops down and the height never changes. The height is `--rheo-panel-strip-height`, which a
row stack sets itself, so sticky offsets keep summing correctly, and a row
sits inside a joined stack with the same side rules and accent edge as a bar.
`demo/rheo/content/still.typ` is the worked example.

### `joined: true`, one compact box

By default every panel is a closed box of its own, with `--rheo-stack-gap`
between them and below the bar. `joined: true` (the stack carries
`data-joined="true"`) draws the whole stack as one box
instead: the bar, if there is one, is its header, and every strip, folded hat
and the open panel follows with no gap, separated only by a hairline inside a
single outer border with one continuous accent edge. Reach for it in a book
whose other panels are all strips (`compress: 0`), where the gaps between
slivers read as clutter. Hat and strip heights are unchanged, so a joined
`scroll: "follow"` stack still pins its hats correctly.

`demo/rheo/content/stack.typ` (three panels around a page's own) and
`frame-stack.typ` (two frames) are the worked examples; `check.sh` asserts the
flatness by parsing the scroller's direct children.

## A book: states, folding and following

A stack of panels is meant to read top to bottom as a book's contents, one
panel per page: the current page's open and tracking the reader, earlier pages
marked read, later ones faint, all folded to their hats. The three
`book-*.typ` pages in `demo/rheo/content/` are the worked example.

```typst
#show: contents.with(
  fold: 2,
  stack: own => stack(
    panel(title: [Chapter one], href: <one>, state: "read", entries: (..)),
    own,
    panel(title: [Chapter three], href: <three>, state: "unread", entries: (..)),
    compress: 1,
  ),
)
```

**States.** `panel(state: ..)` (and `frame`'s) is `"read"`, `"current"`,
`"unread"` or `none`, written as `data-state` on the hat and the body. A read
hat is filled with the accent and every row in its body is drawn passed. A
current hat is filled with the accent too — in a stack of several only, since a stack
of one has nothing to tell it from and keeps the plain hat it had in 0.1.1. An
unread hat's title is faint. The page's own panel, drawn by `contents`, is
`"current"` unless `state:` says otherwise. Only rows whose targets are on this
page track scroll progress, so another page's panel stays as drawn. In a live
stack (below) every panel's targets are on this page, and only the current
panel's rows track it; the others' are drawn passed (read) or plain (unread).

**Folding a panel.** `open: auto` (the default) is open when `state` is
`"current"` or `none` and folded otherwise; `true` and `false` force it. A
folded panel is its hat alone, and folded hats sit hat on hat with no gap.

**The chapter fold arrow.** Every panel with rows gets a
`<button class="rheo-panel-toggle" aria-expanded=..>` at the right end of its
hat, after the top arrow, and on its strip too under `strips: "row"` (a grey
bar strip hides it with the title). It folds and unfolds the panel in place, at
any width and in any stack. The reader's choice holds until they change it,
even on a live stack, whose switches leave a panel the reader opened or closed
as they left it; like a row's toggle, nothing is stored past the page.

**Folding rows.** `panel(fold: n)` (and `contents`'s) closes every item at tree
depth `n` or deeper, so `fold: 2` shows the top-level rows and their children,
and nothing below. The open and closed classes (`.rheo-contents-open`,
`.rheo-contents-closed`) are written into the HTML, so the page is right before
any script runs. As the reader moves, the ACTIVE PATH — the strict ancestors of
the row being read — opens; the active row's own children stay closed. A new
path opens in the same frame and the old one closes 200ms later, re-checked
then, so a reader sitting on a section boundary does not make rows flap.

**The manual toggle.** Every item with children has a
`<button class="rheo-contents-toggle" aria-expanded=..>` at the end of its row.
An item the reader opens stays open as the path moves on until the page is
left. One they close stays closed, even on the path, only until the reader
reaches another section (the active row changes), and then follows the path
again; nothing is stored. A page shift of a few pixels does not count, so a
fold the browser absorbs by moving the page does not undo itself. A panel's arrow
behaves the same way.

Height animates with `interpolate-size: allow-keywords`, and where that is not
supported with `grid-template-rows: 0fr` → `1fr` on the `.rheo-contents-kids`
wrapper around each child list. A closed list is also `visibility: hidden`, so
its links leave the tab order. Transitions only start after the script's first
frame, so nothing animates in on load, and under `prefers-reduced-motion` rows
snap open and shut. `--rheo-contents-fold-time` (`0.25s`) is the duration.

**Sticky hats.** Each hat's `top` is the summed height of the hats before it
and its `bottom` of those after, written at build time (and, in a live stack,
rewritten by the script on each switch) as counts
(`--rheo-panel-hats-before`, `--rheo-panel-strips-before` and the `-after`
pair, inline on the hat) and multiplied out in CSS against the two exact
heights, `--rheo-panel-hat-height` and `--rheo-panel-strip-height`. No script
measures them, which is why a hat's height must be exact. Hats are painted with
`--rheo-panel-page-bg`, since rows scroll beneath them.

**Strips.** `stack(compress: n)` turns a hat more than `n` panels from the
current one into a strip, `--rheo-panel-strip-height` (`6px`) tall, its title
hidden. Every strip is the same grey, read or unread: only the current panel
stands out. Hovering shows its label, which always hangs DOWN from the strip,
whichever side of the current panel it is on, unless that would take it off the
bottom of the window, when it hangs up instead. The label, a sliver's too, is
drawn by the script on the stack itself (`.rheo-stack-tip`), outside the
scroller, so a strip pinned at the scroller's bottom edge shows its label in
full, past the stack's foot. A strip's label is its title, styled as an open
hat; a sliver's is its row, number and title on the row grid, as it would be
drawn open. Each label carries `data-kind` (`"strip"` or `"row"`) for styling.
Without the script the label is the strip's own `::after`, clipped by a
scrolling stack. Without a current panel nothing is a strip. Strips too are
written at build time, and follow the current panel in a live stack.

**A stack that does not scroll: `scroll: "none"`.** `stack(scroll: "none")`
makes the stack as tall as what it holds: no height cap, no
overflow, hats not sticky. A wheel or touch over it scrolls the page, and the
stack never scrolls on its own, so it does not follow either. States, folding, live switching and progress still run, and the
stack stays placed as before; it writes `data-scroll="false"` on `.rheo-stack`.
Pair it with `compress: 0` so a long book still fits the page height.
`demo/rheo/content/still.typ` is the worked example.

**Following.** Under `scroll: "follow"` (the default) the stack scrolls itself to hold the active row on a focal line,
`stack(focal: 0.33)` of the way down the scroller, easing a fraction of the way
each frame. Scrolling the stack by hand — wheel, touch, or pressing on it,
which also catches its scrollbar — pauses that; the next scroll of the page
resumes it. `scroll: "free"` turns following off, leaving a scroll container that
stays where the reader puts it. Either way, when rows above
the one being held open or close, the stack's scroll is corrected every frame
so that row does not move: the active row, or while paused the topmost row in
view. The spike measured a 143px jump without that correction.

**A whole book on one page: `live`.** A book whose every chapter is printed
on one page has no build-time current panel: which one is current depends on
where the reader is. `stack(live: true)` hands that to the
script.

```typst
#stack(
  panel(title: [One], href: <c1>, progress: true, fold: 2, entries: (..)),
  panel(title: [Two], href: <c2>, fold: 2, entries: (..)),
  panel(title: [Three], href: <c3>, fold: 2, entries: (..)),
  compress: 1,
  live: true,
)
```

Each panel owns the part of the page from its START to the next panel's
start. Its start is the element its hat's `href` points at, when that is a
same-page `#id`, and otherwise its first row's target; a panel with neither
owns no part and is never current. Panels are expected on the page in stack
order: a panel whose start lies below the next panel's is given no part
rather than reordered. The current panel is the last whose start the reading
position has passed, or the first while the reader is above them all. When it
changes, one pass rewrites every panel: `data-state` becomes `read` before it,
`current` on it and `unread` after; only it is open (a panel built with an
explicit `open: true` or `false` keeps that); strips, the sides before and
after it and the four sticky-offset counts are recomputed by the same rule the
build uses; and the page-progress hat (`.rheo-contents-hat`) moves to it, if
any panel was built with `progress: true` — otherwise a live stack draws no page
progress. Only the current panel's rows are active or filling, its last
section ending at the next panel's start. The build writes the same state for
the top of the page — the panel marked `state: "current"`, or else the first —
so the HTML is right before any script runs. A switch writes no url fragment
and no history. `demo/rheo/content/one-book.typ` is the worked example.

All of this runs in one `requestAnimationFrame` loop per stack, which polls the
page's scroll position while it runs and stops when nothing is moving.

On a phone, and in a `wrap:` container, the stack is in the flow with no
height budget, so hats are not sticky and nothing follows; states, folding and
strips still apply, so the stack sits above the article with only the current
panel open. Under `breakpoint: none` the project's own stylesheet decides that:
a stack it drops into the flow should also set its hats to `position:
relative`.

## Colours

Every colour is a custom property, declared on `:root` with a two-step
fallback: a project variable first, then a literal that reads acceptably in a
project defining nothing. Declarations sit on `:root` but every rule that
paints is scoped to a `.rheo-panel-*` or `.rheo-contents-*` class, so the
stylesheet restyles nothing on a page that does not render the box — and a
project overriding a variable in its own `body { .. }` rule wins, which it did
not when the declarations lived on `body:has(.rheo-contents-aside)`.

| variable | falls back to | then |
| --- | --- | --- |
| `--rheo-panel-accent` | `--color-link` | `#2563eb` |
| `--rheo-panel-title-fg` | `--color-muted` | `#9ca3af` |
| `--rheo-panel-rule` | 14% of the text colour | |
| `--rheo-panel-surface` | 3% of the text colour | |
| `--rheo-panel-hat-surface` | 5% of the text colour, on `--rheo-panel-page-bg` | |
| `--rheo-panel-page-bg` | `--color-bg` | `#ffffff` |
| `--rheo-contents-accent` | `--rheo-panel-accent` | |
| `--rheo-contents-fg` | `--color-secondary` | `#6b7280` |
| `--rheo-contents-num-fg` | `--color-muted` | `#9ca3af` |
| `--rheo-contents-num-width-<level>` | set by `stack` as an inline `style` on the aside from the widest number at that tree level across all its panels, in `ch`; not meant to be overridden, since a stylesheet rule loses to the inline style | unset |
| `--rheo-contents-num-width` | set inline on each row's `<li>` from its level's `--rheo-contents-num-width-<level>`; the number column's width; a project overrides it on `.rheo-contents-link`, which sits inside the `<li>` and so wins, e.g. `.rheo-contents-link { --rheo-contents-num-width: 3ch; }`, or for one level `[data-level="2"] > .rheo-contents-link { .. }`; the hover tip copies the row's value | `0px` |
| `--rheo-contents-rule` | `--color-muted` | `#9ca3af` |
| `--rheo-contents-fill` | derived from the accent | |

So `--color-link: rebeccapurple` in a project's `:root` recolours the active
rows with no knowledge of this package, `--rheo-panel-accent: rebeccapurple`
recolours the whole box, and `--rheo-contents-accent: rebeccapurple` just the
rows.

The rows' accent defaults to the frame's rather than to `--color-link` again,
so a project setting one colour gets a box that agrees with itself. The
rookery block redeclares both, because a custom property substitutes its
`var()`s where it is **declared** — the row accent had already resolved
against the frame's default before that block changed it.

**The palette is light by default and the package never switches it.** A
`prefers-color-scheme: dark` block was written and removed: it swapped the
literals on a dark system, so a light-only site got a contents box that went
dark underneath it whenever the *reader's* system was dark — the package
overriding the site's own decision. A project's dark theme still reaches the
box by the route it already takes, since every variable defers to the
project's before its own literal, wherever the project declares it.

Geometry is tunable the same way: `--rheo-panel-width` (18rem), `-gap` (2.5rem),
`-right`, `-top`, `-font-size`, `-hat-height`, the stack's `--rheo-stack-gap`
(1.5rem) and `--rheo-stack-bottom` (2rem), and the list's
`--rheo-contents-radius`.

The breakpoint is **not** a variable, because a custom property cannot be used
in an `@media` query. It is the `breakpoint:` argument, and the two rules keyed
to it are emitted per page into `<head>` rather than shipped in the stylesheet.

### `breakpoint: none`

Emits no width-keyed CSS at all — not the rule that makes the stack static,
not the one hiding the hats, not the one lifting the scroller's height cap,
and not
`reserve:`, which is width-keyed too. The project's own stylesheet owns all
of it.

Worth doing wherever the project already has its own rules at the same width,
such as a two-column layout the panel is a column *of*. A breakpoint cannot be
a custom property, so a package-side one plus the project's own column rules
means the same number written in two files with nothing keeping them in step.

The trick that gets it down to one occurrence is to make the narrow layout the
**default** and the columns the exception: put the static-panel rules at the
top level and override them inside a single `@media (min-width: ..)`. Written
the other way round — columns by default, a `max-width` query to undo them —
the number is needed twice again.

## On a phone it drops into the flow

Below `breakpoint:` (default `64rem`) the stack stops being pinned and becomes
an ordinary block above the article: `position: static`, full width, and as
tall as what it holds.

For a stack of one panel the hat goes with it — on a phone the panel sits
directly under the page's own title, where a hat would repeat that title and
its rule would read as a stray mark. The page-progress fill goes too, being
drawn behind that title, and is no loss: a static block does not track
scrolling. A stack of several keeps its hats, which are the other pages' names,
but they stop being sticky.

It used to be `display: none` there, which left a phone with no contents at
all — only tolerable if something else on the page supplies them, and nothing
generally does. A pinned rail genuinely cannot work at that width, there being
no room beside the prose; but the markup is already in the right place to read
as a block, because the stack is emitted BEFORE the document rather than after
it. So the same list becomes a short static contents above the article, which
is the conventional shape on a phone anyway.

## Where it sits

`position: fixed`, and the script publishes the offset as
`--rheo-panel-top` **on the stack** — not on `body`, where two placed stacks
on one page would fight over the one value. **This is the one part of the
script every stack gets**, a stack of bare frames included: a pinned box has
to clear whatever covers the top of the viewport, and CSS can measure neither
that element nor the thing the box is meant to line up with. Both arguments
are therefore `stack`'s. The script runs once
per stack, and tracks each panel's rows inside it.

Measured on waterline's weeknotes index, whose about panel is a bare frame:
before this, its hat cleared the header by a hand-written `calc()` restating
the header's height, the content's leading and the hat's own overhang, and
still landed a pixel or two off the first card's tab. With the selectors it is
measured, and it rises and pins like a week's.

- `offset-selector:` names a sticky header. The script takes that element's
  **bottom edge**, recomputed every frame — not its height. Measured on
  waterline's weeknotes, whose header is sticky inside a `body` with 50px of
  padding: its height is 57px but its bottom edge is at 107px, so pinning to
  the height put the panel 38px *inside* the header until the reader scrolled.
- `align-selector:` names something to line up with before any scrolling,
  typically the first section's own header. The script takes whichever of the
  two is lower, which reproduces exactly what `position: sticky` would do if
  the panel could be a column: level with that element at rest, rising with it,
  then pinned under the header. It aligns the **hat's** middle to the target's
  middle, both measured live, so the two read as sharing a line whatever
  either is sized at.

`--rheo-panel-top-gap` (0.75rem) is the clearance between the header and
the top of the hat, applied only while pinned — at rest the panel is aligned
to the first section instead, and adding it there would break that alignment.
It is the stack's first hat that has to clear the header.

### Which side, and why that is not a text direction

`side: left` moves the stack to the other edge. It is `stack`'s argument, so a
stack of bare frames takes it too, and it also decides the side its
`reserve:` padding goes on — the side is stated once rather than once in Typst
and again in the project's stylesheet. The offsets are `--rheo-panel-right`
and `--rheo-panel-left`; only the one matching `side:` is read.

What moves with it is the **frame** of every panel: the rule, the padding off
that rule, the end of the hat the rule sits on and the page-progress track's
inset. Those sit on the
edge facing away from the prose, so they mirror when the panel does.

What does **not** move is the **list**. The subsection thread, the indent, the
numbers' alignment and both progress fills follow the reader's script, not the
side of the page — a left-hand rail on an LTR site has its rule on the right
and its rows still running left to right. They are written as
`inset-inline-start`, `padding-inline-start` and `text-align: start`, so they
also mirror correctly under `:dir(rtl)` at either side.

`direction: rtl` on the aside was the first design and is wrong for exactly
this reason: it flips both axes at once, so moving the panel reversed the
labels with it. The one thing logical properties cannot carry is a gradient —
`linear-gradient(to inline-end, …)` is specified and implemented nowhere — so
the two fills read `--rheo-contents-fill-dir`, which a `:dir(rtl)` rule flips.

`demo/rheo/content/side.typ` is the worked case. `check.sh` asserts both
halves of the switch, positively and negatively, because either half alone
compiles and renders: the class without the padding puts the box over the
prose, and the padding without the class clears a column the box is not in.

## Headings left out of the outline

The default separator is `heading.where(outlined: true)`, so a heading marked
`outlined: false` gets no row, exactly as Typst's own `#outline` skips it. That
is how a package can keep a heading it renders but hides out of the panel:
`@rookery/core` marks an idea's References heading `outlined: false` when
horizontal citations replace it with margin notes.

## When the sections are not headings

`separator:` is the escape hatch, and it exists because a vertebra's sections
are not always `heading` elements.

Measured against waterline's weeknotes: that template hands its body to
rookery's `#ideate` with `separator: heading.where(level: 2)`, which **consumes**
those headings and re-emits each section title as a raw `html.elem("h2", ..)`.
rookery's own `core/0.1.0/src/outline.typ` states the rule — an idea "only ever
becomes [a heading] on the PAGED target … never on html/epub". That page has
eight visible sections and `query(heading)` finds none of them.

Point the box at what they are instead. `separator:` takes any Typst selector,
and **replaces** the default rather than adding to it:

```typst
#show: contents.with(separator: figure.where(kind: "demo-section"))
```

`demo/rheo/content/sections.typ` is a worked example over a custom figure kind.
An entry's label is read by `entry-title` — `title`, then `caption`, then
`body` — and its rung by `entry-depth` — `depth`, then `level`, else flat.
`title-of:` and `depth-of:` override either.

### Replayed sections are skipped, whatever the separator

**New in 0.1.1.** A `#window` replays a note's whole stored body onto the page
that windows it, headings and all. Those headings really are rendered there, so
a page-bracket test cannot tell them from the page's own sections, and without a
guard they are listed as though they were.

`separator: idea` has always carried that guard. The plain-selector path did
not, and off a rookery it never mattered, because nothing there replays
anything. It matters on a rookery whose sections happen to *be* headings.

Measured on waterline's ohrg.org — one idea per post, sections left as ordinary
headings, so `separator: heading` — where rookery renders a minted page's
Backlinks block as folded windows:
`/ideas/jensen-suther-novel-organism-form` listed five sections, of which four
belonged to the post that cited it. 15 of the site's 30 panelled pages were
wrong the same way.

Both paths now walk the same `<rookery-edge>` markers and skip anything nested
inside a window relative to the panel's own depth. A project with no such
markers — anything that is not a rookery — is unaffected: the walk finds no
markers, and the list is the bracket-filtered one it always was.

### `separator: idea`, for a rookery

A rookery gets sugar, because a selector alone is not enough there:

```typst
#import "@rookery/core:0.1.0": idea
#show: contents.with(separator: idea, levels: (1,))
```

Measured on `26w38`, that lists the week's seven sections, numbered `1`–`7`,
every anchor resolving. Without `levels: (1,)` you get eight rows, because the
week itself is an idea enclosing all of them — correct containment, but usually
not the contents box you want.

Each row links to the idea's own id rather than to an anchor this package
stamps, so the panel works on a minted `/ideas/<id>` page too. There rookery
replays the note's stored body under its own `show figure` rule, which claims
every idea before an outer rule could put an anchor beside it.

`idea` is a plain function, not an element, so it cannot be queried and this
package cannot compare it against anything it is allowed to import. It is
recognised **by name**: `repr` of a named function is its name. The call site
importing `idea` from `@rookery/core` is what says "this is a rookery"; nothing
is imported here, and this package has no dependency on that one.

It is sugar for an entry *resolver*, not for a selector, because three things
have to happen at once — all of them mirroring `@rookery/core`'s own
`outline.typ`, which is the authority for each:

- an idea is a `figure(kind: "rheo-idea")`;
- its authored title is a `metadata` payload among the figure body's children,
  **not** rendered text. Measured: walking an idea's body for text returns the
  empty string for every idea on a weeknote, which is why a generic `title-of:`
  cannot rescue this case;
- nesting and windowing come from the `<rookery-edge>` markers `_bracket` wraps
  every idea and window in. Walking those together with the figures, in
  document order, gives containment depth without parsing anything — and lets
  a windowed idea be skipped, which it must be: a `show figure.where(kind: ..)`
  rule does not remove the original from `query()`, so a note windowed onto the
  page would otherwise re-list every idea its stored body ever contained.

#### It adopts the rookery's theme

`@rookery/core` publishes its palette as inline custom properties on the
`.idea-box` it wraps each idea in — `--idea-date-color`, `--idea-link-color`,
`--idea-border-color`, `--idea-label-font`. In `separator: idea` mode the stack
is emitted *inside* that box, so it already inherits them, and a panel's
`rookery:` adds `.rheo-panel-rookery` to its stack so `contents.css` can map
them onto its own variables. The accent, the rules, the title and the row face all follow the
rookery; the progress fill takes `--idea-link-color`, which is rookery's own
hover wash of the accent and so is what the fill wants to be anyway.

Nothing is imported and nothing is hardcoded but rookery's published variable
names, every mapping keeps the package default as its fallback, and the class
is absent off a rookery — where there is no theme to adopt.

Where the panel is **not** inside an idea box, the script copies the `--idea-*`
properties onto the stack from an idea that is on the page, since CSS cannot
inherit sideways. Measured (on 0.1.1's aside, now the stack): on a weeknote its parent is the week's own
`.idea-box` and the mapping resolves to the rookery's green, but on a
rookery-minted page (`/ideas/<slug>`) the same element has no idea box above it,
every lookup fell through, and the panel came out blue on a green site.

#### Replayed in a preview or a window

A rookery re-renders an idea's stored body away from the page it was written
on: `@rookery/search`'s preview pane, and `#window`, which transcludes one
note into another. In rookery mode the panel is part of that body, so it
travels into both — which is right, since the contents of a week are as useful
in a preview of that week as anywhere else.

It cannot be a pinned rail there: `position: fixed` escapes any ancestor and
floats it over the whole viewport rather than over the pane. Both containers
therefore get the same compact form a phone gets — in the flow, full width,
no hat. An earlier version hid it in a preview outright, before that form
existed.

Inside a **window** the figure and ground swap. A window paints itself with
`--idea-fold-color` whenever it is hovered or folded, so the ground the panel
sits on is already the wash its own fills are made of: left alone it is a
white block on a tinted field, with two progress fills that have nothing to
read against. In a window the panel therefore takes the wash as its ground
and fills with the page colour — light bars on a tinted panel rather than
tinted bars on a light one. Set unconditionally, not only on hover, so the
panel does not change colour under the pointer while the window does. A
search preview has its own ground and is not tinted, so the page-side
colours stay as they are there.

Two things this needs, both measured:

- The container rules are two classes deep, so they beat a project's own
  `body .rheo-stack` pinning rule. A container is not a width, and
  the viewport is still wide when the pane is not.
- The windowed-echo guard has to be **relative**. The guard exists so a page's
  panel does not list ideas merely echoed onto it by a window; but a panel
  *inside* a window must list that window's own ideas. Measured on the
  weeknotes index, which is one `#window(tagged: "weeknote")`: an absolute
  `window-depth > 0` read every idea there as an echo, so all sixteen panels
  resolved to zero entries and the page rendered none at all.

## Arguments

`contents`'s own, then `stack`'s; `frame`'s are in *The frame on its own*
above. `contents` takes nothing about placement: all of that is `stack`'s,
reached through `stack:`.

| `contents` | |
| --- | --- |
| `title` | the box's header text, or `auto` for the document's own title |
| `separator` | selector whose matches become the rows (default `heading`), or `idea` |
| `title-of` | entry → label content (`auto` uses `entry-title`) |
| `depth-of` | entry → integer rung (`auto` uses `entry-depth`) |
| `levels` | depths to include, or `auto` |
| `numbered` | `true` (default) draws `1`/`1.1` numbers, `false` draws none, or a function entry → the row's number, a string or content |
| `top` | draw the jump-to-top arrow (default `true`) |
| `state` | this page's panel's state (default `"current"`; see *A book*) |
| `open` | this page's panel open, folded, or `auto` (default) |
| `fold` | tree depth from which rows start closed, or `none` (default) |
| `stack` | function from this page's panel (or `none`) to the finished stack (default `stack`; see *Stacks*) |

| `stack` | |
| --- | --- |
| `side` | which edge the stack is pinned to, `right` (default) or `left` |
| `breakpoint` | CSS length below which the stack drops into the flow, or `none` |
| `reserve` | selector to pad on the stack's side. `auto` (default) is `"body"` for a pinned stack and `none` under `wrap` or `breakpoint: none`; an explicit selector with either is an error |
| `offset-selector` | selector for the project's sticky header, if it has one |
| `align-selector` | selector to line the stack up with before scrolling |
| `wrap` | function given the finished stack, to place it in a container of the caller's own; the stack then sits in the flow |
| `scroll` | `"follow"` (default) keeps the active row on the focal line; `"free"` scrolls but stays where the reader puts it; `"none"` is not a scroll container, as tall as its content (see *A book*) |
| `focal` | where the focal line is, as a fraction of the scroller's height (default `0.33`) |
| `fit` | collapse inactive parts to slivers on a short window (default `false`; see *Fitting a short window*) |
| `bar` | `none` (default), the bar's label as content, or `(label: .., icon: ..)` |
| `joined` | draw the stack as one compact box (default `false`) |
| `compress` | panels either side of the current one that keep a full hat, or `none` (default) |
| `strips` | how a strip looks, `"bar"` (default) or `"row"` |
| `aria-label` | the name of the stack's `nav` landmark (default `"Contents"`) |
| `live` | the script picks the current panel from the reading position, for a book on one page (default `false`; see *A book*) |

Row spacing between a number and its label is `--rheo-contents-num-gap`.

`levels: auto` takes every depth the page uses. A fixed `(1, 2)` was the first
design and is wrong for any project whose template supplies the page title and
whose sections therefore start at `==`: measured against the weeknotes, every
row came out as an indented subsection of nothing, numbered `0.1`, `0.2`. An
explicit list is normalised against the depths actually present, so passing
`(1, 2)` to such a page does not reinstate that.

### Every level is a tree level

Rows are a tree: each depth the page uses is a real nested level, however deep,
and a `===` numbers as `1.1.1`. The entry's depth in the tree reaches the
script as `data-level`, so the progress geometry is unchanged: a section runs
until the next entry at its own level or shallower, and an enclosing row keeps
filling while its children scroll past. `demo/rheo/content/nested.typ` is the
worked case, asserted in `check.sh`.

## Rows as data: `panel` and `entries:`

`contents` draws its rows through `panel`, which takes them as data and never
queries the page, so a site can draw the panel of *another* page by passing
that page's sections. `stack(panel(..))` is the way to draw rows given as data;
`contents` takes no `entries:`.

```typ
#import "@rheo/contents-panel:0.2.4": panel, stack

#stack(panel(
  title: "Chapter two",
  href: "two.html",
  state: "current",
  top: true,
  progress: true,
  entries: (
    (title: [Alpha], target: "#alpha", depth: 1, number: "1"),
    (title: [Beta], target: <beta>, depth: 2, number: "1.1"),
  ),
))
```

No anchors are emitted for such rows, since the targets already exist.

An entry is a dictionary `(title, target, depth, number, id)`; only `title`,
`target` and `depth` are required.

| | |
| --- | --- |
| `title` | the row's label, content or a string |
| `target` | where the row links: a string is the `href` verbatim (`"#intro"`, `"other.html#x"`); a `label` is resolved by Typst and rheo, across pages too |
| `depth` | 1 for top-level rows, 2 for their children, and so on. An entry deeper than the one before by more than one is exactly one level deeper |
| `number` | drawn in the number column, if present |
| `id` | the id the row reports for itself (as `data-id`), set for a page's own entries |

`panel(entries:, title:, href:, state:, open:, fold:, min-entries:, top:,
aria-label:, rookery:, progress:)` returns the panel for a stack, or `none` with fewer than `min-entries`
entries (default `1`; `0` draws a hat with no rows). With `href`, the hat's
title is a link. `progress: true` marks the page's own panel, whose hat is the
page-progress track; `contents` sets it on the panel it draws. `state`, `open` and `fold` are
described under *A book*. A panel built with `open: false` gets no fold
arrow on its hat, and neither does one with no rows. With `href`, the title reads as the title, not as a
browser-default link. Where the panel sits is the stack's
business, so `panel` takes no placement arguments.

The tree markup is the same for every kind of target:

```html
<ol class="rheo-contents-list">
  <li class="rheo-contents-item rheo-contents-open" data-level="1">
    <span class="rheo-contents-link">
      <a href="#one"><span class="rheo-contents-num">1</span><span class="rheo-contents-label">One</span></a>
    </span>
    <button class="rheo-contents-toggle" type="button" aria-expanded="true" aria-label="Subsections of One"></button>
    <div class="rheo-contents-kids">
      <ol class="rheo-contents-children">
        <li class="rheo-contents-item" data-level="2">...</li>
      </ol>
    </div>
  </li>
</ol>
```

The class sits on a `<span>` around the `<a>` because `link()` renders a bare
`<a>` that takes no attributes.

## Scoping

rheo compiles a whole project in **one** `typst::compile` pass, so a bare
`query()` inside one vertebra returns every other page's elements too — in this
package's own demo, a probe page owning no headings saw thirteen belonging to
two other pages. The rows here are scoped by a counter stepped either side of
the page's content: an entry is this page's if it reads the same value.

Two other approaches were tried and are worth not repeating. Filtering on
`state("rheo-handle")` gives the handle of the vertebra that *authored* an
entry, which is not the page that *renders* it — on a weeknote, which
transcludes each section from an idea vertebra of its own, it admitted three
entries and none of the eight sections. Walking the `doc` content tree misses
anything produced inside a `context` block, which is unresolved until layout;
on the same page it found nothing at all.

## Other targets

PDF and EPUB get the document untouched — no box, no anchors, no wrapper. A
progress rail is meaningless on a page that does not scroll, and EPUB builds
its own outline from the headings (rheo core's `collect_headings`). Asserted in
`check.sh` against the built EPUB, because the show rule is applied
unconditionally by the vertebra and a regression in that guard would be
invisible in the HTML.

## Changes in 0.2.4

Nothing in 0.2.3 markup, styling or call sites has to change.

| Change | What to do |
| --- | --- |
| A fitted stack eases between fit levels instead of snapping, its strips and rows growing and shrinking over `--rheo-contents-fold-time` | Nothing; under `prefers-reduced-motion: reduce` it still snaps |
| `rheo-stack-refit`, sent to the stack, refits it at once rather than once the page goes still | Nothing; send it from a script that changes `--rheo-stack-bottom` |
| A contents row's link takes keyboard focus, so Tab reaches every row, and a sliver shows its title while focused | Nothing; a row's `<a>` is now a subgrid of its `.rheo-contents-link` row rather than `display: contents`, so project CSS aimed at `.rheo-contents-link > a` styles a real box |
| In a fitted stack, a strip and a sliver are clickable as their link, and the hover or focus label (`.rheo-stack-tip`) is drawn as the open row or hat it stands for: a row tip has `data-kind="row"`, with the number and label on the row grid, and a strip tip has `data-kind="strip"` | Nothing; a project that restyled `.rheo-stack-tip` in 0.2.3 should check its rules against `[data-kind]` |
| Every row's number column is as wide as the widest number at its tree level across the whole stack, so `4.10` no longer pushes its label out of line with `4.9`; `stack` sets `--rheo-contents-num-width-<level>` on the `<aside>` and each row takes its level's value as `--rheo-contents-num-width` | Nothing; see *Colours* for overriding the width |
| Numbers sit at the start of their column (left on a left-to-right page), not the end | Nothing; a project that wants them at the end sets `.rheo-contents-num { text-align: end }` |

## Changes in 0.2.3

Nothing in 0.2.2 markup, styling or call sites has to change.

| Change | What to do |
| --- | --- |
| A strip's or sliver's hover label is drawn on the stack, outside its scroller, so one at the foot of a collapsed or scrolling stack shows in full rather than clipped | Nothing; a project that restyled the `::after` labels restyles `.rheo-stack-tip` instead |

## Changes in 0.2.2

Nothing in 0.2.1 markup, styling or call sites has to change.

| Change | What to do |
| --- | --- |
| A row or chapter the reader folds by its arrow stays folded only until the reader reaches another section, then follows the reading position again; one they unfold still stays open until the page is left | Nothing |

## Changes in 0.2.1

Nothing in 0.2.0 markup or styling has to change, but Typst call sites do:
`contents`, `stack`, `panel` and `frame` lost or renamed arguments. The old
names fail with an assertion that names the replacement.

| Change | What to do |
| --- | --- |
| The bar carries a fold button (`button.rheo-stack-bar-fold`) last in it, and the stack's scroller has an id it controls | Nothing; a site that styled the bar's last child should allow for it |
| A whole row, and a whole hat or row strip, is its link, not only its text | Nothing |
| A folded stack carries `rheo-stack-folded`, and `data-autofold="true"` on the stack asks it to fold | See *Folding the stack* |
| Every chapter hat with section rows carries a fold arrow (`button.rheo-panel-toggle`, with `aria-expanded`) | Nothing; a site that styled the hat's last child should allow for it |
| The stack survives `rheo watch`'s in-place morph, and the manifest asks for rheo 0.6.4 | Upgrade rheo to 0.6.4; see *Requirements* |
| `stack(fit: true)` collapses inactive parts to slivers on a short window | Nothing; opt in with `fit: true` |
| `contents` takes no placement argument (`side`, `breakpoint`, `reserve`, `offset-selector`, `align-selector`, `wrap`, `compress`, `follow`, `scroll`, `focal`, `live`, `bar`, `bar-icon`, `joined`, `strips`, `fit`); it takes `stack:`, a function from the page's panel to the stack | `#show: contents.with(stack: stack.with(side: left))`; define `#let site-stack = stack.with(..)` once and pass `contents.with(stack: site-stack)` |
| `contents` takes no `before:` / `after:` | `stack: own => stack(..before, own, ..after, compress: 1)` |
| `contents` takes no `entries:` | Draw rows given as data with `#stack(panel(title: .., entries: .., state: "current", top: true, progress: true))` |
| `contents`'s `number-of:` is gone, and `numbered:` is `true`, `false` or a function entry → number | Pass the function as `numbered:` |
| `panel(page: true)` is `panel(progress: true)` | Rename it |
| `frame`'s `cap-text`, `aside-class`, `box-class` and `box-attrs` are `title`, `class`, `body-class` and `body-attrs` | Rename them |
| `stack`'s `scroll:` and `follow:` are one `scroll:`, `"follow"` (default), `"free"` or `"none"` | `scroll: true, follow: false` is `scroll: "free"`; `scroll: false` is `scroll: "none"`. The markup is unchanged (`data-follow="false"`, `data-scroll="false"`) |
| `stack`'s `bar-icon:` is folded into `bar:` | `bar: (label: [contents], icon: ">_")`; `bar: [contents]` for a label alone |
| `stack`'s `reserve` defaults to `auto`: `"body"` for a pinned stack, `none` under `wrap` or `breakpoint: none`. An explicit selector with either is an error | Drop `reserve: none` written alongside `wrap` or `breakpoint: none`; drop an explicit selector there |
| `plain`, `rich` and `slug` are private | Import only `contents`, `panel`, `stack`, `frame`, `entry-title` and `entry-depth` |

## Migrating from 0.1.1

The later 0.2.0 changes are listed here, one row per change.

| Change | What to do |
| --- | --- |
| Rows are nested `li > span.rheo-contents-link > a` in `ol.rheo-contents-list` | A stylesheet that assumed `.rheo-contents-list > a` (e.g. waterline's `:has(.rheo-contents-list > a:only-child)` rule hiding one-row panels) should use `min-entries: 2` instead |
| `.rheo-contents-sub` is gone | Depth is `data-level` and nesting (`.rheo-contents-children`) |
| `levels:` no longer flattens depth three and deeper into the second rung | Each level is a real tree level, so numbers can run `1.1.1` |
| `.rheo-panel-aside` and `.rheo-panel-box` are replaced by `.rheo-stack` > `.rheo-stack-scroll` > hats and `.rheo-panel-body` siblings | Placement rules a site wrote for `.rheo-panel-aside` (e.g. `body .rheo-panel-aside`) now target `.rheo-stack`; rules on the box target `.rheo-panel-body`. `.rheo-contents-aside` is gone, and `.rheo-contents-box` is on the body |
| `--rheo-panel-top` is set on `.rheo-stack`, not on `body` | Read it from the stack; a project rule that read it on `body` or on a wrapper of its own no longer sees it |
| `frame`'s placement arguments (`side`, `offset-selector`, `align-selector`, `reserve-selector`, `wrapped`) moved to `stack`, and `element` is gone | Wrap frames in a stack: `#stack(frame(..), frame(..), offset-selector: ..)`. A bare `#frame(..)` no longer draws anything |
| `panel`'s `..frame-args` are gone | Pass placement to the `stack` the panel goes in |
| An item with children carries `.rheo-contents-open` or `.rheo-contents-closed`, a `button.rheo-contents-toggle`, and its child list inside `div.rheo-contents-kids` | A selector that expected `.rheo-contents-children` straight after the row should allow the wrapper |
| `contents`'s own panel has `state: "current"`, so its hat and body carry `data-state="current"` | Pass `state: none` for the 0.1.1 markup |
| Hats inside the scroller are `position: sticky`, not `relative` | A project that drops the stack into the flow itself under `breakpoint: none`, other than with `wrap:`, should set `.rheo-panel-header { position: relative }` there |
| The stack no longer smooth-scrolls the active row to its middle; it follows it to `focal:` and holds rows still as they fold | `scroll: "free"` to turn following off (0.2.1; it was `follow: false` in 0.2.0) |
| The panel is a closed box (a hairline on all four sides, the accent on one edge, rounded), not a frame open on one side. `--rheo-panel-border` and `--rheo-panel-bg` are replaced by `--rheo-panel-rule` and `--rheo-panel-surface`; `--rheo-panel-hat-width` and the hat's short rule are gone | A site that styled the open frame's left or bottom rules, or set those properties, should restyle the box |
| The current hat is filled with the accent, not outlined | A site that drew its own current outline can drop it |
| The scroller hides its scrollbar | A site that wanted the bar can set `scrollbar-width: auto` on `.rheo-stack-scroll` |
| `--rheo-contents-max-height` is gone | The stack's scroller is the height budget; tune it with `--rheo-stack-bottom` |

## Requirements

- A built package: `dist/` must exist before a project sees an edit.
- rheo 0.6.4 or later. The manifest sets `min_version = "0.6.4"`, so an
  older rheo fails the build rather than compiling without the morph support
  below. The box itself also renders under bare `typst compile --format html`.

The panel supports `rheo watch`'s morph protocol (`js_rehydrate = true`):
after a save the page is patched in place rather than reloaded, and the stack
wires itself again without doubling its listeners, keeping the page's scroll
position, the stack's scroll position and the reader's own fold choice. rheo
morphs a page only when every script on it declares the protocol, so a page
that also loads a package without it still reloads in full.

## Development

```sh
cd contents-panel/0.2.4
just build   # bundles src/ into dist/
just check   # builds the demo and asserts on its output
```
