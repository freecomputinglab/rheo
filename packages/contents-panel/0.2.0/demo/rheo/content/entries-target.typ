// The page `entries.typ` links to by LABEL. Typst resolves `<alpha>` across
// pages, so the row on `entries.html` has to come out as
// `entries-target.html#<id>`.
#set document(title: "Entries target")

= Alpha <alpha>

The section another page's panel links to.

= Beta <stack-earlier>

A second heading, the target of the hat link on `stack.typ`.
