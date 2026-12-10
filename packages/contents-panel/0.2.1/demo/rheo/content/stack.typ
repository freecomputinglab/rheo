// A STACK OF THREE PANELS around this page's own. `contents` draws this page's
// panel from its headings and hands it to `stack:`, which puts the `before`
// panels above it and the `after` panels below, in one placed box:
//
//   - "Earlier", a panel of ANOTHER page's sections supplied as entries, its
//     hat linking to that page;
//   - this page's own, which tracks the reader;
//   - "Later", `min-entries: 0` with no entries, so a hat and no rows.
//
// The markup inside the scroller must be FLAT — every hat and body a direct
// child of `.rheo-stack-scroll` — since that is what lets the stack pin
// the hats with `position: sticky`. `check.sh` asserts it.
#set document(title: "Stack demo")
#import "@rheo/contents-panel:0.2.1": contents, panel, stack

#let before = (
  panel(
    title: [Earlier],
    href: <stack-earlier>,
    entries: (
      (title: [Alpha elsewhere], target: <alpha>, depth: 1, number: "1"),
      (title: [Beta elsewhere], target: <stack-earlier>, depth: 1, number: "2"),
      (title: [A child], target: "entries-target.html", depth: 2, number: "2.1"),
    ),
  ),
)
#let after = (panel(title: [Later], min-entries: 0),)

#show: contents.with(
  stack: own => stack(..before, own, ..after),
)

= The page's own panel

Its rows track the reader, and its hat carries the page-progress track, which
neither of the other two panels does.

== Between two others

The panel above is another page's, and the one below has no rows at all.

= A second section

Filler, so the page's own panel has more than one row.
