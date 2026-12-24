#import "@rheo/feeds:0.1.3": feed, configure, feeds-modal, mail-icon, spine

// ONE configure(...) call, registering the one feed this demo ships.
#configure(feeds: (
  feed(
    path: "feed.xml",
    title: "Feeds Demo — Posts",
    base-url: "https://demo.example.org",
    author: "The Editors",
    // Restricted to the three dated posts under posts/, by the spine
    // entry's own handle — depth-independent: posts/deep/three.typ's handle
    // is "posts:deep:three", still caught by the same prefix check as
    // posts/one.typ's "posts:one".
    sources: (spine(filter: e => e.handle.starts-with("posts:")),),
  ),
))

= Feeds demo

// The subscribe modal, the one part of this package that emits page markup.
// Called HERE and nowhere else in this demo — `posts/one.typ` deliberately
// does not call it, so `check.sh` can assert that a page which merely
// imports the package carries no modal markup, no `@layer feeds-modal` and
// no script. That negative is the whole promise of the feature: opt-in by
// call.
#feeds-modal(
  feed-desc: [Pull each new post into an #html.elem("a", attrs: (
    href: "https://aboutfeeds.com",
    target: "_blank",
    rel: "noopener",
  ))[RSS/Atom reader].],
  options: (
    (
      icon: mail-icon(),
      label: "Newsletter",
      href: "mailto:demo@example.org?subject=subscribe",
      desc: [Email us to subscribe.],
    ),
  ),
)

One Atom feed comes out of this small site:

- `feed.xml` — the three dated posts under `posts/`, selected by filtering
  the spine on each vertebra's handle.

// The demo ships one feed. The worked example of a feed sourced through
// `ideas(tags:)` from `@rookery/core` is in this package's readme, under
// "Sourcing from another package".
