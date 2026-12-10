// A STACK FITTED TO A SHORT WINDOW: `still.typ`'s `scroll: "none"`,
// `compress: 0` book with `strips: "row"` and `fit: true`, and a longer
// chapter Two. On a window too short for the whole stack, the row strips go
// back to grey bars and then the inactive rows collapse to slivers, a level at
// a time, until it fits; on one shorter still, the stack scrolls. `check.sh`
// asserts on `fit.html` through `stack-test.js` (`?test=fit`) in headless
// Chromium.
#set document(title: "Fit")
#import "@rheo/contents-panel:0.2.1": panel, stack

#stack(
  panel(
    title: [One],
    href: <f1>,
    progress: true,
    fold: 2,
    entries: (
      (title: [One], target: <f1>, depth: 1, number: "1"),
      (title: [Origins], target: <f1-1>, depth: 2, number: "1.1"),
      (title: [Origins, part 1], target: <f1-1-1>, depth: 3, number: "1.1.1"),
      (title: [Origins, part 2], target: <f1-1-2>, depth: 3, number: "1.1.2"),
      (title: [Sources], target: <f1-2>, depth: 2, number: "1.2"),
      (title: [Sources, part 1], target: <f1-2-1>, depth: 3, number: "1.2.1"),
      (title: [Sources, part 2], target: <f1-2-2>, depth: 3, number: "1.2.2"),
      (title: [Readers], target: <f1-3>, depth: 2, number: "1.3"),
      (title: [Readers, part 1], target: <f1-3-1>, depth: 3, number: "1.3.1"),
      (title: [Readers, part 2], target: <f1-3-2>, depth: 3, number: "1.3.2"),
    ),
  ),
  panel(
    title: [Two],
    href: <f2>,
    fold: 2,
    entries: (
      (title: [Two], target: <f2>, depth: 1, number: "2"),
      (title: [Shapes], target: <f2-1>, depth: 2, number: "2.1"),
      (title: [Shapes, part 1], target: <f2-1-1>, depth: 3, number: "2.1.1"),
      (title: [Shapes, part 2], target: <f2-1-2>, depth: 3, number: "2.1.2"),
      (title: [Joints], target: <f2-2>, depth: 2, number: "2.2"),
      (title: [Joints, part 1], target: <f2-2-1>, depth: 3, number: "2.2.1"),
      (title: [Joints, part 2], target: <f2-2-2>, depth: 3, number: "2.2.2"),
      (title: [Seams], target: <f2-3>, depth: 2, number: "2.3"),
      (title: [Seams, part 1], target: <f2-3-1>, depth: 3, number: "2.3.1"),
      (title: [Seams, part 2], target: <f2-3-2>, depth: 3, number: "2.3.2"),
      (title: [Hinges], target: <f2-4>, depth: 2, number: "2.4"),
      (title: [Hinges, part 1], target: <f2-4-1>, depth: 3, number: "2.4.1"),
      (title: [Hinges, part 2], target: <f2-4-2>, depth: 3, number: "2.4.2"),
      (title: [Folds], target: <f2-5>, depth: 2, number: "2.5"),
      (title: [Folds, part 1], target: <f2-5-1>, depth: 3, number: "2.5.1"),
      (title: [Folds, part 2], target: <f2-5-2>, depth: 3, number: "2.5.2"),
      (title: [Edges], target: <f2-6>, depth: 2, number: "2.6"),
      (title: [Edges, part 1], target: <f2-6-1>, depth: 3, number: "2.6.1"),
      (title: [Edges, part 2], target: <f2-6-2>, depth: 3, number: "2.6.2"),
      (title: [Spines], target: <f2-7>, depth: 2, number: "2.7"),
      (title: [Spines, part 1], target: <f2-7-1>, depth: 3, number: "2.7.1"),
      (title: [Spines, part 2], target: <f2-7-2>, depth: 3, number: "2.7.2"),
      (title: [Margins], target: <f2-8>, depth: 2, number: "2.8"),
      (title: [Margins, part 1], target: <f2-8-1>, depth: 3, number: "2.8.1"),
      (title: [Margins, part 2], target: <f2-8-2>, depth: 3, number: "2.8.2"),
    ),
  ),
  panel(
    title: [Three],
    href: <f3>,
    fold: 2,
    entries: (
      (title: [Three], target: <f3>, depth: 1, number: "3"),
      (title: [Ends], target: <f3-1>, depth: 2, number: "3.1"),
      (title: [Ends, part 1], target: <f3-1-1>, depth: 3, number: "3.1.1"),
      (title: [Ends, part 2], target: <f3-1-2>, depth: 3, number: "3.1.2"),
      (title: [Tails], target: <f3-2>, depth: 2, number: "3.2"),
      (title: [Tails, part 1], target: <f3-2-1>, depth: 3, number: "3.2.1"),
      (title: [Tails, part 2], target: <f3-2-2>, depth: 3, number: "3.2.2"),
      (title: [Knots], target: <f3-3>, depth: 2, number: "3.3"),
      (title: [Knots, part 1], target: <f3-3-1>, depth: 3, number: "3.3.1"),
      (title: [Knots, part 2], target: <f3-3-2>, depth: 3, number: "3.3.2"),
    ),
  ),
  panel(title: [End], min-entries: 0),
  compress: 0,
  live: true,
  scroll: "none",
  bar: (label: [contents], icon: ">_"),
  joined: true,
  strips: "row",
  fit: true,
)

Every chapter of this book is on this one page, and the stack beside it follows the reader from one chapter's panel to the next.

= One <f1>

#lorem(70)

#lorem(50)

== Origins <f1-1>

#lorem(70)

#lorem(50)

=== Origins, part 1 <f1-1-1>

#lorem(70)

#lorem(50)

=== Origins, part 2 <f1-1-2>

#lorem(70)

#lorem(50)

== Sources <f1-2>

#lorem(70)

#lorem(50)

=== Sources, part 1 <f1-2-1>

#lorem(70)

#lorem(50)

=== Sources, part 2 <f1-2-2>

#lorem(70)

#lorem(50)

== Readers <f1-3>

#lorem(70)

#lorem(50)

=== Readers, part 1 <f1-3-1>

#lorem(70)

#lorem(50)

=== Readers, part 2 <f1-3-2>

#lorem(70)

#lorem(50)

= Two <f2>

#lorem(70)

#lorem(50)

== Shapes <f2-1>

#lorem(70)

#lorem(50)

=== Shapes, part 1 <f2-1-1>

#lorem(70)

#lorem(50)

=== Shapes, part 2 <f2-1-2>

#lorem(70)

#lorem(50)

== Joints <f2-2>

#lorem(70)

#lorem(50)

=== Joints, part 1 <f2-2-1>

#lorem(70)

#lorem(50)

=== Joints, part 2 <f2-2-2>

#lorem(70)

#lorem(50)

== Seams <f2-3>

#lorem(70)

#lorem(50)

=== Seams, part 1 <f2-3-1>

#lorem(70)

#lorem(50)

=== Seams, part 2 <f2-3-2>

#lorem(70)

#lorem(50)

== Hinges <f2-4>

#lorem(70)

#lorem(50)

=== Hinges, part 1 <f2-4-1>

#lorem(70)

#lorem(50)

=== Hinges, part 2 <f2-4-2>

#lorem(70)

#lorem(50)

== Folds <f2-5>

#lorem(70)

#lorem(50)

=== Folds, part 1 <f2-5-1>

#lorem(70)

#lorem(50)

=== Folds, part 2 <f2-5-2>

#lorem(70)

#lorem(50)

== Edges <f2-6>

#lorem(70)

#lorem(50)

=== Edges, part 1 <f2-6-1>

#lorem(70)

#lorem(50)

=== Edges, part 2 <f2-6-2>

#lorem(70)

#lorem(50)

== Spines <f2-7>

#lorem(70)

#lorem(50)

=== Spines, part 1 <f2-7-1>

#lorem(70)

#lorem(50)

=== Spines, part 2 <f2-7-2>

#lorem(70)

#lorem(50)

== Margins <f2-8>

#lorem(70)

#lorem(50)

=== Margins, part 1 <f2-8-1>

#lorem(70)

#lorem(50)

=== Margins, part 2 <f2-8-2>

#lorem(70)

#lorem(50)

= Three <f3>

#lorem(70)

#lorem(50)

== Ends <f3-1>

#lorem(70)

#lorem(50)

=== Ends, part 1 <f3-1-1>

#lorem(70)

#lorem(50)

=== Ends, part 2 <f3-1-2>

#lorem(70)

#lorem(50)

== Tails <f3-2>

#lorem(70)

#lorem(50)

=== Tails, part 1 <f3-2-1>

#lorem(70)

#lorem(50)

=== Tails, part 2 <f3-2-2>

#lorem(70)

#lorem(50)

== Knots <f3-3>

#lorem(70)

#lorem(50)

=== Knots, part 1 <f3-3-1>

#lorem(70)

#lorem(50)

=== Knots, part 2 <f3-3-2>

#lorem(70)

#lorem(50)
