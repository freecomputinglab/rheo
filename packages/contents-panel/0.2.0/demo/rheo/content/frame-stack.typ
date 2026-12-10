// A STACK OF FRAMES: two prose panels in one placed box, which is what a
// column of `frame(..)` panels beside an index page becomes. Placement is the
// stack's, so the frames carry none of it.
#set document(title: "Frame stack")
#import "@rheo/contents-panel:0.2.0": frame, stack

#stack(
  frame(cap-text: "first")[Some prose.],
  frame(cap-text: "second")[More prose.],
  offset-selector: none,
)

= Two frames, one stack

Neither frame tracks anything; the stack places both.
