// A BOOK OF THREE PAGES, `book-1` to `book-3`: each page's own panel is
// current and open, and the other pages' panels — built from supplied entries
// whose targets are labels on those pages' headings — are read above it or
// unread below it, folded to their hats. `fold: 2` closes every item from
// tree depth 2 down until the reader reaches it. `check.sh` asserts on
// `book-2.html`, statically and through `stack-test.js` in headless Chromium.
//
// The three pages are written to one pattern; edit them together.
#set document(title: "Book one")
#import "@rheo/contents-panel:0.2.0": contents, panel

// A short stack, so it overflows and has to scroll, pile and follow.
#context if target() == "html" { html.elem("style", "@media not all and (max-width: 64rem) { .rheo-stack-scroll { max-height: 16rem; } }") }

#show: contents.with(
  fold: 2,
  before: (

  ),
  after: (
    panel(
      title: [Book two],
      href: <b2-1>,
      state: "unread",
      fold: 2,
      entries: (
        (title: [Segments], target: <b2-1>, depth: 1, number: "1"),
        (title: [Cutting], target: <b2-1-1>, depth: 2, number: "1.1"),
        (title: [Cutting, part 1], target: <b2-1-1-1>, depth: 3, number: "1.1.1"),
        (title: [Cutting, part 2], target: <b2-1-1-2>, depth: 3, number: "1.1.2"),
        (title: [Joining], target: <b2-1-2>, depth: 2, number: "1.2"),
        (title: [Joining, part 1], target: <b2-1-2-1>, depth: 3, number: "1.2.1"),
        (title: [Joining, part 2], target: <b2-1-2-2>, depth: 3, number: "1.2.2"),
        (title: [Limits], target: <b2-1-3>, depth: 2, number: "1.3"),
        (title: [Rendering], target: <b2-2>, depth: 1, number: "2"),
        (title: [Targets], target: <b2-2-1>, depth: 2, number: "2.1"),
        (title: [Targets, part 1], target: <b2-2-1-1>, depth: 3, number: "2.1.1"),
        (title: [Targets, part 2], target: <b2-2-1-2>, depth: 3, number: "2.1.2"),
        (title: [Styles], target: <b2-2-2>, depth: 2, number: "2.2"),
        (title: [Diagnostics], target: <b2-3>, depth: 1, number: "3"),
        (title: [Spans], target: <b2-3-1>, depth: 2, number: "3.1"),
        (title: [Spans, part 1], target: <b2-3-1-1>, depth: 3, number: "3.1.1"),
        (title: [Spans, part 2], target: <b2-3-1-2>, depth: 3, number: "3.1.2"),
        (title: [Messages], target: <b2-3-2>, depth: 2, number: "3.2"),
        (title: [Messages, part 1], target: <b2-3-2-1>, depth: 3, number: "3.2.1"),
        (title: [Messages, part 2], target: <b2-3-2-2>, depth: 3, number: "3.2.2"),
        (title: [Hints], target: <b2-3-3>, depth: 2, number: "3.3"),
        (title: [Themes], target: <b2-4>, depth: 1, number: "4"),
        (title: [Palettes], target: <b2-4-1>, depth: 2, number: "4.1"),
        (title: [Palettes, part 1], target: <b2-4-1-1>, depth: 3, number: "4.1.1"),
        (title: [Palettes, part 2], target: <b2-4-1-2>, depth: 3, number: "4.1.2"),
        (title: [Faces], target: <b2-4-2>, depth: 2, number: "4.2"),
        (title: [Publishing], target: <b2-5>, depth: 1, number: "5"),
        (title: [Bundles], target: <b2-5-1>, depth: 2, number: "5.1"),
        (title: [Bundles, part 1], target: <b2-5-1-1>, depth: 3, number: "5.1.1"),
        (title: [Bundles, part 2], target: <b2-5-1-2>, depth: 3, number: "5.1.2"),
        (title: [Feeds], target: <b2-5-2>, depth: 2, number: "5.2"),
        (title: [Feeds, part 1], target: <b2-5-2-1>, depth: 3, number: "5.2.1"),
        (title: [Feeds, part 2], target: <b2-5-2-2>, depth: 3, number: "5.2.2"),
      ),
    ),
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
  ),
)

The first page of a three-page book. Its own panel is current and open; the panels for pages two and three sit below it, unread and folded to their hats.

= Sources <b1-1>

#lorem(70)

#lorem(50)

== Reading files <b1-1-1>

#lorem(70)

#lorem(50)

=== Reading files, part 1 <b1-1-1-1>

#lorem(70)

#lorem(50)

=== Reading files, part 2 <b1-1-1-2>

#lorem(70)

#lorem(50)

== Comments <b1-1-2>

#lorem(70)

#lorem(50)

=== Comments, part 1 <b1-1-2-1>

#lorem(70)

#lorem(50)

=== Comments, part 2 <b1-1-2-2>

#lorem(70)

#lorem(50)

== Encodings <b1-1-3>

#lorem(70)

#lorem(50)

= Parsing <b1-2>

#lorem(70)

#lorem(50)

== Tokens <b1-2-1>

#lorem(70)

#lorem(50)

=== Tokens, part 1 <b1-2-1-1>

#lorem(70)

#lorem(50)

=== Tokens, part 2 <b1-2-1-2>

#lorem(70)

#lorem(50)

== Trees <b1-2-2>

#lorem(70)

#lorem(50)

= Identity <b1-3>

#lorem(70)

#lorem(50)

== Names <b1-3-1>

#lorem(70)

#lorem(50)

=== Names, part 1 <b1-3-1-1>

#lorem(70)

#lorem(50)

=== Names, part 2 <b1-3-1-2>

#lorem(70)

#lorem(50)

== Paths <b1-3-2>

#lorem(70)

#lorem(50)

=== Paths, part 1 <b1-3-2-1>

#lorem(70)

#lorem(50)

=== Paths, part 2 <b1-3-2-2>

#lorem(70)

#lorem(50)

== Collisions <b1-3-3>

#lorem(70)

#lorem(50)

= Ordering <b1-4>

#lorem(70)

#lorem(50)

== Spines <b1-4-1>

#lorem(70)

#lorem(50)

=== Spines, part 1 <b1-4-1-1>

#lorem(70)

#lorem(50)

=== Spines, part 2 <b1-4-1-2>

#lorem(70)

#lorem(50)

== Twigs <b1-4-2>

#lorem(70)

#lorem(50)

= Bodies <b1-5>

#lorem(70)

#lorem(50)

== Blocks <b1-5-1>

#lorem(70)

#lorem(50)

=== Blocks, part 1 <b1-5-1-1>

#lorem(70)

#lorem(50)

=== Blocks, part 2 <b1-5-1-2>

#lorem(70)

#lorem(50)

== Inlines <b1-5-2>

#lorem(70)

#lorem(50)

=== Inlines, part 1 <b1-5-2-1>

#lorem(70)

#lorem(50)

=== Inlines, part 2 <b1-5-2-2>

#lorem(70)

#lorem(50)
