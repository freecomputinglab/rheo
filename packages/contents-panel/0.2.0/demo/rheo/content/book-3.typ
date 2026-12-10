// A BOOK OF THREE PAGES, `book-1` to `book-3`: each page's own panel is
// current and open, and the other pages' panels — built from supplied entries
// whose targets are labels on those pages' headings — are read above it or
// unread below it, folded to their hats. `fold: 2` closes every item from
// tree depth 2 down until the reader reaches it. `check.sh` asserts on
// `book-2.html`, statically and through `stack-test.js` in headless Chromium.
//
// The three pages are written to one pattern; edit them together.
#set document(title: "Book three")
#import "@rheo/contents-panel:0.2.0": contents, panel

// A short stack, so it overflows and has to scroll, pile and follow.
#context if target() == "html" { html.elem("style", "@media not all and (max-width: 64rem) { .rheo-stack-scroll { max-height: 16rem; } }") }

#show: contents.with(
  fold: 2,
  before: (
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
    panel(
      title: [Book two],
      href: <b2-1>,
      state: "read",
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
  ),
  after: (

  ),
)

The last page. Pages one and two are read and folded above this page's own panel.

= Packages <b3-1>

#lorem(70)

#lorem(50)

== Manifests <b3-1-1>

#lorem(70)

#lorem(50)

=== Manifests, part 1 <b3-1-1-1>

#lorem(70)

#lorem(50)

=== Manifests, part 2 <b3-1-1-2>

#lorem(70)

#lorem(50)

== Versions <b3-1-2>

#lorem(70)

#lorem(50)

=== Versions, part 1 <b3-1-2-1>

#lorem(70)

#lorem(50)

=== Versions, part 2 <b3-1-2-2>

#lorem(70)

#lorem(50)

== Caches <b3-1-3>

#lorem(70)

#lorem(50)

= Scripts <b3-2>

#lorem(70)

#lorem(50)

== Modules <b3-2-1>

#lorem(70)

#lorem(50)

=== Modules, part 1 <b3-2-1-1>

#lorem(70)

#lorem(50)

=== Modules, part 2 <b3-2-1-2>

#lorem(70)

#lorem(50)

== Loops <b3-2-2>

#lorem(70)

#lorem(50)

= Stacks <b3-3>

#lorem(70)

#lorem(50)

== Hats <b3-3-1>

#lorem(70)

#lorem(50)

=== Hats, part 1 <b3-3-1-1>

#lorem(70)

#lorem(50)

=== Hats, part 2 <b3-3-1-2>

#lorem(70)

#lorem(50)

== Strips <b3-3-2>

#lorem(70)

#lorem(50)

=== Strips, part 1 <b3-3-2-1>

#lorem(70)

#lorem(50)

=== Strips, part 2 <b3-3-2-2>

#lorem(70)

#lorem(50)

== Bodies <b3-3-3>

#lorem(70)

#lorem(50)

= Following <b3-4>

#lorem(70)

#lorem(50)

== Focal lines <b3-4-1>

#lorem(70)

#lorem(50)

=== Focal lines, part 1 <b3-4-1-1>

#lorem(70)

#lorem(50)

=== Focal lines, part 2 <b3-4-1-2>

#lorem(70)

#lorem(50)

== Pauses <b3-4-2>

#lorem(70)

#lorem(50)

= Endings <b3-5>

#lorem(70)

#lorem(50)

== Indexes <b3-5-1>

#lorem(70)

#lorem(50)

=== Indexes, part 1 <b3-5-1-1>

#lorem(70)

#lorem(50)

=== Indexes, part 2 <b3-5-1-2>

#lorem(70)

#lorem(50)

== Colophons <b3-5-2>

#lorem(70)

#lorem(50)

=== Colophons, part 1 <b3-5-2-1>

#lorem(70)

#lorem(50)

=== Colophons, part 2 <b3-5-2-2>

#lorem(70)

#lorem(50)
