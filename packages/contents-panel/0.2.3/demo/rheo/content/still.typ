// A STACK THAT DOES NOT SCROLL: the one-page book of `one-book.typ` with
// `scroll: "none"` and `compress: 0`, so every hat but the current one is a grey
// strip, and the stack is as tall as its content. Copy of that page otherwise.
// `check.sh` asserts on `still.html`, statically and through `stack-test.js` in
// headless Chromium.
#set document(title: "Still")
#import "@rheo/contents-panel:0.2.3": panel, stack

#stack(
  panel(
    title: [One],
    href: <s1>,
    progress: true,
    fold: 2,
    entries: (
      (title: [One], target: <s1>, depth: 1, number: "1"),
      (title: [Origins], target: <s1-1>, depth: 2, number: "1.1"),
      (title: [Origins, part 1], target: <s1-1-1>, depth: 3, number: "1.1.1"),
      (title: [Origins, part 2], target: <s1-1-2>, depth: 3, number: "1.1.2"),
      (title: [Sources], target: <s1-2>, depth: 2, number: "1.2"),
      (title: [Sources, part 1], target: <s1-2-1>, depth: 3, number: "1.2.1"),
      (title: [Sources, part 2], target: <s1-2-2>, depth: 3, number: "1.2.2"),
      (title: [Readers], target: <s1-3>, depth: 2, number: "1.3"),
      (title: [Readers, part 1], target: <s1-3-1>, depth: 3, number: "1.3.1"),
      (title: [Readers, part 2], target: <s1-3-2>, depth: 3, number: "1.3.2"),
    ),
  ),
  panel(
    title: [Two],
    href: <s2>,
    fold: 2,
    entries: (
      (title: [Two], target: <s2>, depth: 1, number: "2"),
      (title: [Shapes], target: <s2-1>, depth: 2, number: "2.1"),
      (title: [Shapes, part 1], target: <s2-1-1>, depth: 3, number: "2.1.1"),
      (title: [Shapes, part 2], target: <s2-1-2>, depth: 3, number: "2.1.2"),
      (title: [Joints], target: <s2-2>, depth: 2, number: "2.2"),
      (title: [Joints, part 1], target: <s2-2-1>, depth: 3, number: "2.2.1"),
      (title: [Joints, part 2], target: <s2-2-2>, depth: 3, number: "2.2.2"),
      (title: [Seams], target: <s2-3>, depth: 2, number: "2.3"),
      (title: [Seams, part 1], target: <s2-3-1>, depth: 3, number: "2.3.1"),
      (title: [Seams, part 2], target: <s2-3-2>, depth: 3, number: "2.3.2"),
    ),
  ),
  panel(
    title: [Three],
    href: <s3>,
    fold: 2,
    entries: (
      (title: [Three], target: <s3>, depth: 1, number: "3"),
      (title: [Ends], target: <s3-1>, depth: 2, number: "3.1"),
      (title: [Ends, part 1], target: <s3-1-1>, depth: 3, number: "3.1.1"),
      (title: [Ends, part 2], target: <s3-1-2>, depth: 3, number: "3.1.2"),
      (title: [Tails], target: <s3-2>, depth: 2, number: "3.2"),
      (title: [Tails, part 1], target: <s3-2-1>, depth: 3, number: "3.2.1"),
      (title: [Tails, part 2], target: <s3-2-2>, depth: 3, number: "3.2.2"),
      (title: [Knots], target: <s3-3>, depth: 2, number: "3.3"),
      (title: [Knots, part 1], target: <s3-3-1>, depth: 3, number: "3.3.1"),
      (title: [Knots, part 2], target: <s3-3-2>, depth: 3, number: "3.3.2"),
    ),
  ),
  panel(title: [End], min-entries: 0),
  compress: 0,
  live: true,
  scroll: "none",
  bar: (label: [contents], icon: ">_"),
  joined: true,
  strips: "row",
)

Every chapter of this book is on this one page, and the stack beside it follows the reader from one chapter's panel to the next.

= One <s1>

#lorem(70)

#lorem(50)

== Origins <s1-1>

#lorem(70)

#lorem(50)

=== Origins, part 1 <s1-1-1>

#lorem(70)

#lorem(50)

=== Origins, part 2 <s1-1-2>

#lorem(70)

#lorem(50)

== Sources <s1-2>

#lorem(70)

#lorem(50)

=== Sources, part 1 <s1-2-1>

#lorem(70)

#lorem(50)

=== Sources, part 2 <s1-2-2>

#lorem(70)

#lorem(50)

== Readers <s1-3>

#lorem(70)

#lorem(50)

=== Readers, part 1 <s1-3-1>

#lorem(70)

#lorem(50)

=== Readers, part 2 <s1-3-2>

#lorem(70)

#lorem(50)

= Two <s2>

#lorem(70)

#lorem(50)

== Shapes <s2-1>

#lorem(70)

#lorem(50)

=== Shapes, part 1 <s2-1-1>

#lorem(70)

#lorem(50)

=== Shapes, part 2 <s2-1-2>

#lorem(70)

#lorem(50)

== Joints <s2-2>

#lorem(70)

#lorem(50)

=== Joints, part 1 <s2-2-1>

#lorem(70)

#lorem(50)

=== Joints, part 2 <s2-2-2>

#lorem(70)

#lorem(50)

== Seams <s2-3>

#lorem(70)

#lorem(50)

=== Seams, part 1 <s2-3-1>

#lorem(70)

#lorem(50)

=== Seams, part 2 <s2-3-2>

#lorem(70)

#lorem(50)

= Three <s3>

#lorem(70)

#lorem(50)

== Ends <s3-1>

#lorem(70)

#lorem(50)

=== Ends, part 1 <s3-1-1>

#lorem(70)

#lorem(50)

=== Ends, part 2 <s3-1-2>

#lorem(70)

#lorem(50)

== Tails <s3-2>

#lorem(70)

#lorem(50)

=== Tails, part 1 <s3-2-1>

#lorem(70)

#lorem(50)

=== Tails, part 2 <s3-2-2>

#lorem(70)

#lorem(50)

== Knots <s3-3>

#lorem(70)

#lorem(50)

=== Knots, part 1 <s3-3-1>

#lorem(70)

#lorem(50)

=== Knots, part 2 <s3-3-2>

#lorem(70)

#lorem(50)
