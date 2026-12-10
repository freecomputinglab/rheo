// `number-of:` — numbers the CALLER supplies. A function is called on each
// entry and its result fills the row's number column, whatever `numbered:`
// says; here `numbered: false` is passed too, to show the function wins. The
// rows must carry these strings, not the package's own `1`/`1.1` counting.
#set document(title: "Numbers demo")
#import "@rheo/contents-panel:0.2.0": contents

#show: contents.with(
  numbered: false,
  number-of: h => if h.depth == 1 { "7" } else { "7.1" },
)

= Seventh

Filler under a top-level heading.

== Seven point one

Filler under a second-level heading.
