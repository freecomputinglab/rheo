// Rows as data: `stack(panel(entries: ..))` with no `contents` at all. The
// rows are supplied instead of queried from the page, so no anchors are
// emitted: the targets already exist. The last
// entry says depth 4 straight after a depth-1 row and must land exactly one
// level deeper, under "Alpha elsewhere".
#set document(title: "Entries demo")
#import "@rheo/contents-panel:0.2.3": panel, stack

#stack(panel(
  title: [Entries demo],
  top: true,
  state: "current",
  progress: true,
  entries: (
    (title: [One], target: "#one", depth: 1, number: "1"),
    (title: [One a], target: "#one-a", depth: 2, number: "1.1"),
    (title: [Alpha elsewhere], target: <alpha>, depth: 1, number: "2"),
    (title: [Deep], target: "#deep", depth: 4),
  ),
))

#html.elem("h1", attrs: (id: "one"))[One]

Supplied entries, with their own targets.

#html.elem("h2", attrs: (id: "one-a"))[One a]

A child of the first row.

#html.elem("h2", attrs: (id: "deep"))[Deep]

A row that said depth four.
