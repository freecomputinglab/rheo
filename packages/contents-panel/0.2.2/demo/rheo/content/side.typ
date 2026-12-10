// `side: left` — the panel pinned to the other edge of the page. This page
// exists to hold down the two halves of that switch, which are emitted in
// different places and have gone wrong independently:
//
//   - the ASIDE carries `rheo-panel-side-left`, which is what `contents.css`
//     hangs the mirrored frame off. Without it the panel stays on the right
//     and nothing says so.
//   - the `reserve` rule pads `padding-left` and NOT `padding-right`. A panel
//     moved to the left with the room still reserved on the right is the
//     failure this catches: the box compiles, renders, and sits on top of the
//     prose.
//
// What must NOT change is the list: its rows read left-to-right here exactly
// as they do on every other page, because the side of the page is not a text
// direction. See `contents.css`'s `side: left` block.
#set document(title: "On the left")
#import "@rheo/contents-panel:0.2.2": contents, stack

#show: contents.with(stack: stack.with(side: left))

= A panel on the left

The box mirrors: its accent edge sits on the right, facing the prose, with
the hairline on the left and the content padded off both.

== What mirrors with it

The accent edge, the hairline opposite it, and the page-progress track's
inset. All three are side-axis: they describe the edge the box presents to
the page.

== What does not

The rows. Their numbers stay ranged against the label column, the subsection
thread stays on the start edge, and both progress fills still grow the way the
text runs. Those are text-axis, written as logical properties, and they follow
the script rather than the panel.

=== A subsection, to draw the thread

The thread hangs off the start edge of its group, which on this LTR page is
still the left — inside a panel whose own rule is now on the right.

== Reserving the room

The `reserve` padding is on the left here, because that is the side the box is
on. It is the one rule `side:` changes outside the stylesheet.
