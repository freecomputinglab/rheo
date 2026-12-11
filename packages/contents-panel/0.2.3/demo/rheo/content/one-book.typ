// A WHOLE BOOK ON ONE PAGE: three chapters, each with its own panel, in a
// LIVE stack (`stack(live: true)`). The script decides which panel is
// current — the one whose chapter holds the reading position — so as the
// reader scrolls from chapter One into Two, Two's panel opens and One's folds
// and turns read. `check.sh` asserts on `one-book.html`, statically and
// through `stack-test.js` in headless Chromium.
#set document(title: "One book")
#import "@rheo/contents-panel:0.2.3": panel, stack

// A short stack, so it overflows and has to scroll, pile and follow.
#context if target() == "html" { html.elem("style", "@media not all and (max-width: 64rem) { .rheo-stack-scroll { max-height: 16rem; } }") }

#stack(
  panel(
    title: [One],
    href: <c1>,
    progress: true,
    fold: 2,
    entries: (
      (title: [One], target: <c1>, depth: 1, number: "1"),
      (title: [Origins], target: <c1-1>, depth: 2, number: "1.1"),
      (title: [Origins, part 1], target: <c1-1-1>, depth: 3, number: "1.1.1"),
      (title: [Origins, part 2], target: <c1-1-2>, depth: 3, number: "1.1.2"),
      (title: [Sources], target: <c1-2>, depth: 2, number: "1.2"),
      (title: [Sources, part 1], target: <c1-2-1>, depth: 3, number: "1.2.1"),
      (title: [Sources, part 2], target: <c1-2-2>, depth: 3, number: "1.2.2"),
      (title: [Readers], target: <c1-3>, depth: 2, number: "1.3"),
      (title: [Readers, part 1], target: <c1-3-1>, depth: 3, number: "1.3.1"),
      (title: [Readers, part 2], target: <c1-3-2>, depth: 3, number: "1.3.2"),
    ),
  ),
  panel(
    title: [Two],
    href: <c2>,
    fold: 2,
    entries: (
      (title: [Two], target: <c2>, depth: 1, number: "2"),
      (title: [Shapes], target: <c2-1>, depth: 2, number: "2.1"),
      (title: [Shapes, part 1], target: <c2-1-1>, depth: 3, number: "2.1.1"),
      (title: [Shapes, part 2], target: <c2-1-2>, depth: 3, number: "2.1.2"),
      (title: [Joints], target: <c2-2>, depth: 2, number: "2.2"),
      (title: [Joints, part 1], target: <c2-2-1>, depth: 3, number: "2.2.1"),
      (title: [Joints, part 2], target: <c2-2-2>, depth: 3, number: "2.2.2"),
      (title: [Seams], target: <c2-3>, depth: 2, number: "2.3"),
      (title: [Seams, part 1], target: <c2-3-1>, depth: 3, number: "2.3.1"),
      (title: [Seams, part 2], target: <c2-3-2>, depth: 3, number: "2.3.2"),
    ),
  ),
  panel(
    title: [Three],
    href: <c3>,
    fold: 2,
    entries: (
      (title: [Three], target: <c3>, depth: 1, number: "3"),
      (title: [Ends], target: <c3-1>, depth: 2, number: "3.1"),
      (title: [Ends, part 1], target: <c3-1-1>, depth: 3, number: "3.1.1"),
      (title: [Ends, part 2], target: <c3-1-2>, depth: 3, number: "3.1.2"),
      (title: [Tails], target: <c3-2>, depth: 2, number: "3.2"),
      (title: [Tails, part 1], target: <c3-2-1>, depth: 3, number: "3.2.1"),
      (title: [Tails, part 2], target: <c3-2-2>, depth: 3, number: "3.2.2"),
      (title: [Knots], target: <c3-3>, depth: 2, number: "3.3"),
      (title: [Knots, part 1], target: <c3-3-1>, depth: 3, number: "3.3.1"),
      (title: [Knots, part 2], target: <c3-3-2>, depth: 3, number: "3.3.2"),
    ),
  ),
  panel(title: [End], min-entries: 0),
  compress: 1,
  live: true,
)

Every chapter of this book is on this one page, and the stack beside it follows the reader from one chapter's panel to the next.

= One <c1>

#lorem(70)

#lorem(50)

== Origins <c1-1>

#lorem(70)

#lorem(50)

=== Origins, part 1 <c1-1-1>

#lorem(70)

#lorem(50)

=== Origins, part 2 <c1-1-2>

#lorem(70)

#lorem(50)

== Sources <c1-2>

#lorem(70)

#lorem(50)

=== Sources, part 1 <c1-2-1>

#lorem(70)

#lorem(50)

=== Sources, part 2 <c1-2-2>

#lorem(70)

#lorem(50)

== Readers <c1-3>

#lorem(70)

#lorem(50)

=== Readers, part 1 <c1-3-1>

#lorem(70)

#lorem(50)

=== Readers, part 2 <c1-3-2>

#lorem(70)

#lorem(50)

= Two <c2>

#lorem(70)

#lorem(50)

== Shapes <c2-1>

#lorem(70)

#lorem(50)

=== Shapes, part 1 <c2-1-1>

#lorem(70)

#lorem(50)

=== Shapes, part 2 <c2-1-2>

#lorem(70)

#lorem(50)

== Joints <c2-2>

#lorem(70)

#lorem(50)

=== Joints, part 1 <c2-2-1>

#lorem(70)

#lorem(50)

=== Joints, part 2 <c2-2-2>

#lorem(70)

#lorem(50)

== Seams <c2-3>

#lorem(70)

#lorem(50)

=== Seams, part 1 <c2-3-1>

#lorem(70)

#lorem(50)

=== Seams, part 2 <c2-3-2>

#lorem(70)

#lorem(50)

= Three <c3>

#lorem(70)

#lorem(50)

== Ends <c3-1>

#lorem(70)

#lorem(50)

=== Ends, part 1 <c3-1-1>

#lorem(70)

#lorem(50)

=== Ends, part 2 <c3-1-2>

#lorem(70)

#lorem(50)

== Tails <c3-2>

#lorem(70)

#lorem(50)

=== Tails, part 1 <c3-2-1>

#lorem(70)

#lorem(50)

=== Tails, part 2 <c3-2-2>

#lorem(70)

#lorem(50)

== Knots <c3-3>

#lorem(70)

#lorem(50)

=== Knots, part 1 <c3-3-1>

#lorem(70)

#lorem(50)

=== Knots, part 2 <c3-3-2>

#lorem(70)

#lorem(50)
