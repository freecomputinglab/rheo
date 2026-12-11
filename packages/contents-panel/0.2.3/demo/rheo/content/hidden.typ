// A heading a consuming package hides with CSS still gets collected by
// `query(heading)` at compile time — the row is emitted the same as any
// other. What must not happen is the SCRIPT treating that row as though its
// target were on the page: `Concealed`, below, is wrapped in a `display: none`
// div, and the runtime pass in `contents.js` is what hides its row in turn.
#set document(title: "Hidden demo")
#import "@rheo/contents-panel:0.2.3": contents

#show: contents

= Visible One

Filler so the page scrolls far enough for the box to have work to do.

#html.elem("div", attrs: (style: "display: none"), heading[Concealed])
// Not titled `Hidden`: rheo gives each page an element whose id is the page's own
// name, `hidden`, and a heading slugged the same would resolve to that instead.

Filler after the hidden heading, so it still occupies a band of the
document even though nothing on the page shows it.

// `outlined: false` is the compile-time way out: the default separator skips
// it, so `Unlisted` is rendered but gets no row at all.
#heading(outlined: false)[Unlisted]

= Visible Two

More filler under the third heading.
