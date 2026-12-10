// A BOOK OF THREE PAGES, `book-1` to `book-3`: each page's own panel is
// current and open, and the other pages' panels — built from supplied entries
// whose targets are labels on those pages' headings — are read above it or
// unread below it, folded to their hats. `fold: 2` closes every item from
// tree depth 2 down until the reader reaches it. `check.sh` asserts on
// `book-2.html`, statically and through `stack-test.js` in headless Chromium.
//
// The three pages are written to one pattern; edit them together.
#set document(title: "Book two")
#import "@rheo/contents-panel:0.2.0": contents, panel

// A short stack, so it overflows and has to scroll, pile and follow.
#context if target() == "html" { html.elem("style", "@media not all and (max-width: 64rem) { .rheo-stack-scroll { max-height: 16rem; } }") }

#show: contents.with(
  fold: 2,
  compress: 1,
  before: (
    panel(title: [Preface], state: "read", min-entries: 0),
    panel(
      title: [Book one],
      href: <b1-1>,
      state: "read",
      fold: 2,
      entries: (
        (title: [Sources], target: <b1-1>, depth: 1, number: "1"),
        (title: [Reading files], target: <b1-1-1>, depth: 2, number: "1.1"),
        (title: [Reading files, part 1], target: <b1-1-1-1>, depth: 3, number: "1.1.1"),
        (title: [Reading files, part 2], target: <b1-1-1-2>, depth: 3, number: "1.1.2"),
        (title: [Comments], target: <b1-1-2>, depth: 2, number: "1.2"),
        (title: [Comments, part 1], target: <b1-1-2-1>, depth: 3, number: "1.2.1"),
        (title: [Comments, part 2], target: <b1-1-2-2>, depth: 3, number: "1.2.2"),
        (title: [Encodings], target: <b1-1-3>, depth: 2, number: "1.3"),
        (title: [Parsing], target: <b1-2>, depth: 1, number: "2"),
        (title: [Tokens], target: <b1-2-1>, depth: 2, number: "2.1"),
        (title: [Tokens, part 1], target: <b1-2-1-1>, depth: 3, number: "2.1.1"),
        (title: [Tokens, part 2], target: <b1-2-1-2>, depth: 3, number: "2.1.2"),
        (title: [Trees], target: <b1-2-2>, depth: 2, number: "2.2"),
        (title: [Identity], target: <b1-3>, depth: 1, number: "3"),
        (title: [Names], target: <b1-3-1>, depth: 2, number: "3.1"),
        (title: [Names, part 1], target: <b1-3-1-1>, depth: 3, number: "3.1.1"),
        (title: [Names, part 2], target: <b1-3-1-2>, depth: 3, number: "3.1.2"),
        (title: [Paths], target: <b1-3-2>, depth: 2, number: "3.2"),
        (title: [Paths, part 1], target: <b1-3-2-1>, depth: 3, number: "3.2.1"),
        (title: [Paths, part 2], target: <b1-3-2-2>, depth: 3, number: "3.2.2"),
        (title: [Collisions], target: <b1-3-3>, depth: 2, number: "3.3"),
        (title: [Ordering], target: <b1-4>, depth: 1, number: "4"),
        (title: [Spines], target: <b1-4-1>, depth: 2, number: "4.1"),
        (title: [Spines, part 1], target: <b1-4-1-1>, depth: 3, number: "4.1.1"),
        (title: [Spines, part 2], target: <b1-4-1-2>, depth: 3, number: "4.1.2"),
        (title: [Twigs], target: <b1-4-2>, depth: 2, number: "4.2"),
        (title: [Bodies], target: <b1-5>, depth: 1, number: "5"),
        (title: [Blocks], target: <b1-5-1>, depth: 2, number: "5.1"),
        (title: [Blocks, part 1], target: <b1-5-1-1>, depth: 3, number: "5.1.1"),
        (title: [Blocks, part 2], target: <b1-5-1-2>, depth: 3, number: "5.1.2"),
        (title: [Inlines], target: <b1-5-2>, depth: 2, number: "5.2"),
        (title: [Inlines, part 1], target: <b1-5-2-1>, depth: 3, number: "5.2.1"),
        (title: [Inlines, part 2], target: <b1-5-2-2>, depth: 3, number: "5.2.2"),
      ),
    ),
  ),
  after: (
    panel(
      title: [Book three],
      href: <b3-1>,
      state: "unread",
      fold: 2,
      entries: (
        (title: [Packages], target: <b3-1>, depth: 1, number: "1"),
        (title: [Manifests], target: <b3-1-1>, depth: 2, number: "1.1"),
        (title: [Manifests, part 1], target: <b3-1-1-1>, depth: 3, number: "1.1.1"),
        (title: [Manifests, part 2], target: <b3-1-1-2>, depth: 3, number: "1.1.2"),
        (title: [Versions], target: <b3-1-2>, depth: 2, number: "1.2"),
        (title: [Versions, part 1], target: <b3-1-2-1>, depth: 3, number: "1.2.1"),
        (title: [Versions, part 2], target: <b3-1-2-2>, depth: 3, number: "1.2.2"),
        (title: [Caches], target: <b3-1-3>, depth: 2, number: "1.3"),
        (title: [Scripts], target: <b3-2>, depth: 1, number: "2"),
        (title: [Modules], target: <b3-2-1>, depth: 2, number: "2.1"),
        (title: [Modules, part 1], target: <b3-2-1-1>, depth: 3, number: "2.1.1"),
        (title: [Modules, part 2], target: <b3-2-1-2>, depth: 3, number: "2.1.2"),
        (title: [Loops], target: <b3-2-2>, depth: 2, number: "2.2"),
        (title: [Stacks], target: <b3-3>, depth: 1, number: "3"),
        (title: [Hats], target: <b3-3-1>, depth: 2, number: "3.1"),
        (title: [Hats, part 1], target: <b3-3-1-1>, depth: 3, number: "3.1.1"),
        (title: [Hats, part 2], target: <b3-3-1-2>, depth: 3, number: "3.1.2"),
        (title: [Strips], target: <b3-3-2>, depth: 2, number: "3.2"),
        (title: [Strips, part 1], target: <b3-3-2-1>, depth: 3, number: "3.2.1"),
        (title: [Strips, part 2], target: <b3-3-2-2>, depth: 3, number: "3.2.2"),
        (title: [Bodies], target: <b3-3-3>, depth: 2, number: "3.3"),
        (title: [Following], target: <b3-4>, depth: 1, number: "4"),
        (title: [Focal lines], target: <b3-4-1>, depth: 2, number: "4.1"),
        (title: [Focal lines, part 1], target: <b3-4-1-1>, depth: 3, number: "4.1.1"),
        (title: [Focal lines, part 2], target: <b3-4-1-2>, depth: 3, number: "4.1.2"),
        (title: [Pauses], target: <b3-4-2>, depth: 2, number: "4.2"),
        (title: [Endings], target: <b3-5>, depth: 1, number: "5"),
        (title: [Indexes], target: <b3-5-1>, depth: 2, number: "5.1"),
        (title: [Indexes, part 1], target: <b3-5-1-1>, depth: 3, number: "5.1.1"),
        (title: [Indexes, part 2], target: <b3-5-1-2>, depth: 3, number: "5.1.2"),
        (title: [Colophons], target: <b3-5-2>, depth: 2, number: "5.2"),
        (title: [Colophons, part 1], target: <b3-5-2-1>, depth: 3, number: "5.2.1"),
        (title: [Colophons, part 2], target: <b3-5-2-2>, depth: 3, number: "5.2.2"),
      ),
    ),
    panel(title: [Appendix], state: "unread", min-entries: 0),
  ),
)

The middle page, and the one `check.sh` drives through headless Chromium. Page one's panel is read and page three's unread, both folded. With `compress: 1`, the Preface and Appendix panels, two away from this one, are strips.

= Segments <b2-1>

#lorem(70)

#lorem(50)

== Cutting <b2-1-1>

#lorem(70)

#lorem(50)

=== Cutting, part 1 <b2-1-1-1>

#lorem(70)

#lorem(50)

=== Cutting, part 2 <b2-1-1-2>

#lorem(70)

#lorem(50)

== Joining <b2-1-2>

#lorem(70)

#lorem(50)

=== Joining, part 1 <b2-1-2-1>

#lorem(70)

#lorem(50)

=== Joining, part 2 <b2-1-2-2>

#lorem(70)

#lorem(50)

== Limits <b2-1-3>

#lorem(70)

#lorem(50)

= Rendering <b2-2>

#lorem(70)

#lorem(50)

== Targets <b2-2-1>

#lorem(70)

#lorem(50)

=== Targets, part 1 <b2-2-1-1>

#lorem(70)

#lorem(50)

=== Targets, part 2 <b2-2-1-2>

#lorem(70)

#lorem(50)

== Styles <b2-2-2>

#lorem(70)

#lorem(50)

= Diagnostics <b2-3>

#lorem(70)

#lorem(50)

== Spans <b2-3-1>

#lorem(70)

#lorem(50)

=== Spans, part 1 <b2-3-1-1>

#lorem(70)

#lorem(50)

=== Spans, part 2 <b2-3-1-2>

#lorem(70)

#lorem(50)

== Messages <b2-3-2>

#lorem(70)

#lorem(50)

=== Messages, part 1 <b2-3-2-1>

#lorem(70)

#lorem(50)

=== Messages, part 2 <b2-3-2-2>

#lorem(70)

#lorem(50)

== Hints <b2-3-3>

#lorem(70)

#lorem(50)

= Themes <b2-4>

#lorem(70)

#lorem(50)

== Palettes <b2-4-1>

#lorem(70)

#lorem(50)

=== Palettes, part 1 <b2-4-1-1>

#lorem(70)

#lorem(50)

=== Palettes, part 2 <b2-4-1-2>

#lorem(70)

#lorem(50)

== Faces <b2-4-2>

#lorem(70)

#lorem(50)

= Publishing <b2-5>

#lorem(70)

#lorem(50)

== Bundles <b2-5-1>

#lorem(70)

#lorem(50)

=== Bundles, part 1 <b2-5-1-1>

#lorem(70)

#lorem(50)

=== Bundles, part 2 <b2-5-1-2>

#lorem(70)

#lorem(50)

== Feeds <b2-5-2>

#lorem(70)

#lorem(50)

=== Feeds, part 1 <b2-5-2-1>

#lorem(70)

#lorem(50)

=== Feeds, part 2 <b2-5-2-2>

#lorem(70)

#lorem(50)
