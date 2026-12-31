#!/usr/bin/env bash
# Asserts on this demo's OUTPUT, not merely that the build succeeded.
#
# Every assertion below is asserted as CORRECT BEHAVIOUR, not as a description
# of whatever the current implementation happens to do — if one fails, the fix
# is in `src/`, not here. An assertion bent to match a bug would certify the
# bug, which is the one thing this file exists to avoid.
#
# What it is for: nothing this package emits is written by hand in the demo.
# The rows, their ids, their numbering and the anchors they point at are all
# derived at compile time, and every derivation here has already been wrong in
# a way that COMPILED CLEAN and shipped a broken box — a list of another page's
# sections, links to ids that existed nowhere, a flat page rendered as
# subsections of nothing. Those are the failures these assertions catch.
#
# Several pages, each carrying its own hazard (`stack.html` and
# `frame-stack.html`, the stacks, are asserted in 6h): `index.typ` uses the default
# `separator: heading` with duplicate headings, `sections.typ` overrides
# `separator:` with a figure kind whose entries are flat, `nested.typ` goes
# three heading levels deep, `plain.typ` passes `breakpoint: none` and must
# carry no width-keyed rule at all, `frame.typ` calls `frame` without
# `contents` and so must come out a frame with none of the list's classes on
# it, and `hidden.typ` hides one of its three headings with CSS — the static
# HTML still lists all three rows, and only the runtime script in a real
# browser hides the one whose target has no layout box, so that page is
# asserted separately, through headless Chromium, rather than by the static
# regex checks below. More than one page is itself load-bearing — a
# single-page demo could not catch the bug where `query()` returns the whole
# project's elements rather than the page's.
#
# Run through `just check`, which builds first.
set -euo pipefail
cd "$(dirname "$0")"
H=build/html
fail=0
note() { echo "FAIL: $*"; fail=1; }

for f in index.html sections.html entries.html entries-target.html nested.html plain.html side.html frame.html wrapped.html hidden.html numbers.html stack.html frame-stack.html book-1.html book-2.html book-3.html one-book.html still.html fit.html; do
  [ -f "$H/$f" ] || note "no page at $f"
done

python3 - "$H" <<'PY' || fail=1
import os, re, sys, zipfile

H = sys.argv[1]
bad = 0


def fail(m):
    global bad
    print(f"FAIL: {m}")
    bad = 1


def read(page):
    path = os.path.join(H, page)
    if not os.path.isfile(path):
        fail(f"{page} missing")
        return None
    return open(path).read()


# A row is `li.rheo-contents-item > span.rheo-contents-link > a`; `LINK` yields
# (the item's data-level, the fragment id) for same-page rows, `LEVEL` the
# data-level of every row.
LINK = r'<li class="rheo-contents-item[^"]*" data-level="([0-9]+)"[^>]*><span class="rheo-contents-link"><a href="#([^"]+)"'
LEVEL = r'<li class="rheo-contents-item[^"]*" data-level="([0-9]+)"[^>]*><span class="rheo-contents-link">'
LABEL = r'<span class="rheo-contents-label">([^<]*)</span>'
NUM = r'<span class="rheo-contents-num">([^<]*)</span>'
ANCHOR = r'<div class="rheo-contents-anchor"[^>]*id="([^"]+)"'

pages = {}
for name in ("index.html", "sections.html", "nested.html", "plain.html", "side.html", "numbers.html"):
    h = read(name)
    if h is None:
        continue
    pages[name] = dict(
        html=h,
        links=re.findall(LINK, h),
        levels=re.findall(LEVEL, h),
        labels=re.findall(LABEL, h),
        nums=re.findall(NUM, h),
        anchors=re.findall(ANCHOR, h),
        ids=set(re.findall(r'\bid="([^"]+)"', h)),
    )

for name, p in pages.items():
    h = p["html"]

    # 1. Exactly one stack, one scroller, and one panel body wearing BOTH
    #    prefixes. The frame's class (`rheo-panel-body`, from `src/panel.typ`)
    #    and the list's (`rheo-contents-box`) sit on the same element: the
    #    frame carries the shape, the list the rows. A body missing either
    #    half is styled by half the stylesheet. The page's own hat carries
    #    `rheo-contents-hat`, the page-progress track.
    for pat, what in (
        (r'<aside class="[^"]*\brheo-stack\b', "rheo-stack"),
        (r'<nav class="rheo-stack-scroll"', "rheo-stack-scroll"),
        (r'<div class="rheo-panel-body rheo-contents-box"', "rheo-panel-body.rheo-contents-box"),
        (r'<div class="rheo-panel-header rheo-contents-hat"', "rheo-contents-hat"),
    ):
        n = len(re.findall(pat, h))
        if n != 1:
            fail(f"{name}: expected exactly one {what}, found {n}")

    # 2. THE DOCUMENT IS NOT WRAPPED. `contents` must emit the box as a SIBLING
    #    of the page's content: any element around `doc` makes Typst reject a
    #    template's `set document(..)` with "document set rules are not allowed
    #    inside of containers", which is a compile failure for most real
    #    vertebrae. A wrapper reappearing here is that bug coming back.
    for gone in ("rheo-contents-layout", "rheo-contents-main"):
        if gone in h:
            fail(f"{name}: {gone} is back — the document must not be wrapped")

    # 3. THE SLUG-AGREEMENT INVARIANT, the most important assertion here. Every
    #    link must resolve to an anchor on the SAME page. The ids and the hrefs
    #    are derived on two different code paths (a show rule and the row
    #    builder) and a divergence ships dead links with no error anywhere.
    missing = [t for _, t in p["links"] if t not in p["ids"]]
    if missing:
        fail(f"{name}: contents links with no matching id on the page: {missing}")

    # 4. One link per anchor, neither more nor fewer.
    if len(p["links"]) != len(p["anchors"]):
        fail(
            f"{name}: {len(p['links'])} links but {len(p['anchors'])} anchors — "
            f"every entry should produce exactly one of each"
        )

    # 5. Ids are unique. Dedup exists precisely so two same-named entries do
    #    not collide, and a collision is invisible except as a link that
    #    scrolls to the wrong place.
    ids = [t for _, t in p["links"]]
    if len(ids) != len(set(ids)):
        fail(f"{name}: duplicate contents ids: {ids}")

    # 6. The responsive rules were hoisted into <head>. Both are emitted per
    #    page rather than shipped in contents.css because a custom property
    #    cannot be used in an @media query.
    #
    #    `plain.html` passes `breakpoint: none` and so must carry NEITHER —
    #    that mode exists precisely so a project can own every width-keyed
    #    rule itself, and a stray one from the package would silently fight
    #    the project's own.
    #
    #    `side.html` passes `side: left` and so must reserve the room on the
    #    LEFT. The side is asserted BOTH WAYS — `padding-left` present and
    #    `padding-right` absent — because the failure worth catching is not a
    #    missing rule but a panel moved with its reservation left behind on
    #    the old side, which compiles, renders, and puts the box on top of the
    #    prose.
    head = h[: h.find("</head>")]
    has_bp = bool(re.search(r"<style>[^<]*@media\s*\(max-width:", head))
    want_pad = "padding-left" if name == "side.html" else "padding-right"
    wrong_pad = "padding-right" if name == "side.html" else "padding-left"
    has_reserve = want_pad in head
    if name == "plain.html":
        if has_bp:
            fail("plain.html: breakpoint: none still emitted an @media rule")
        # Either side counts as a stray rule here; `breakpoint: none` emits no
        # `reserve` padding at all.
        if "padding-left" in head or "padding-right" in head:
            fail("plain.html: breakpoint: none still emitted a `reserve` rule")
        if "<style>" in head:
            fail("plain.html: an empty <style> was hoisted with nothing to put in it")
    else:
        if not has_bp:
            fail(f"{name}: no breakpoint @media rule hoisted into <head>")
        if not has_reserve:
            fail(f"{name}: no `reserve` padding rule hoisted into <head>")
        if wrong_pad in head:
            fail(f"{name}: `reserve` padded {wrong_pad}, the side the panel is not on")
    # The TAG, not the bare name: the demo's prose discusses the wrapper.
    if re.search(r"</?rheo-head[\s>]", h):
        fail(f"{name}: a literal <rheo-head> tag survives — the hoist did not run")

# 6d. `side: left` IS TWO EMISSIONS THAT MUST AGREE, and they are produced on
#     different code paths — the class on the aside comes from `panel.typ`,
#     the `reserve` padding side from `lib.typ`'s hoisted `<style>` (asserted
#     above). Either alone is a bug that compiles and renders: the class
#     without the padding puts the box over the prose, the padding without the
#     class clears a column the box is not in.
#
#     The negative half matters as much: `rheo-panel-side-left` on a page that
#     did not ask for it would mirror the frame of every default panel.
for name, p in pages.items():
    has_class = "rheo-panel-side-left" in p["html"]
    if name == "side.html" and not has_class:
        fail("side.html: side: left did not put rheo-panel-side-left on the stack")
    if name == "side.html" and not re.search(r'<aside class="rheo-stack rheo-panel-side-left"', p["html"]):
        fail("side.html: rheo-panel-side-left is not on the stack")
    if name != "side.html" and has_class:
        fail(f"{name}: rheo-panel-side-left on a panel that did not ask for it")

# 6e. THE LIST DOES NOT MIRROR WITH THE FRAME. `side:` is a side-of-the-page
#     switch, not a text direction, so the rows on `side.html` must come out
#     byte-identical in structure to a default page's: same subsection class,
#     same numbering, same order. A `direction: rtl` implementation — which is
#     what this package first reached for — passes every assertion above and
#     fails here, because it would have reversed the labels too.
if "side.html" in pages:
    p = pages["side.html"]
    if not any(int(c) > 1 for c, _ in p["links"]) or "rheo-contents-children" not in p["html"]:
        fail("side.html: no nested row — the list's own geometry was lost")
    if p["nums"] != ["1", "1.1", "1.2", "1.2.1", "1.3"]:
        fail(f"side.html: numbering differs from a default page's: {p['nums']}")

# 6c. THE FRAME WITHOUT THE LIST. `frame.typ` calls `frame` and never
#     `contents`, which is the mode the frame was pulled out of this package
#     for — the box's shape around prose a page hands it. Two ways for that to
#     regress, and both compile clean: the frame comes out carrying the list's
#     classes anyway (styled by rules meant for rows it has not got, and picked
#     up by a script with nothing to do to it), or `title` does not reach the
#     hat and the panel is a bordered block with no name on it.
fh = read("frame.html")
if fh is not None:
    for pat, what in (
        (r'<aside class="[^"]*\brheo-stack\b', "rheo-stack"),
        (r'<div class="rheo-panel-body"', "rheo-panel-body"),
        (r'<div class="rheo-panel-header"', "rheo-panel-header"),
    ):
        n = len(re.findall(pat, fh))
        if n != 1:
            fail(f"frame.html: expected exactly one {what}, found {n}")
    if not re.search(r'<span class="rheo-panel-title">about the author</span>', fh):
        fail("frame.html: `title` did not reach the hat's title")
    for gone in (
        "rheo-contents-hat",
        "rheo-contents-box",
        "rheo-contents-list",
        "rheo-contents-link",
        "rheo-contents-anchor",
        "data-offset-selector",
    ):
        if gone in fh:
            fail(f"frame.html: a bare frame must not carry {gone}")

# 6f. `wrap:` HANDS THE ASIDE TO ITS OWN CONTAINER. `wrapped.html` passes
#     `wrap:` to put the aside inside a `.demo-wrap` div rather than pinning
#     it. Two ways for that to regress and both compile clean: the aside
#     emitted OUTSIDE the wrapper (so the CSS attribute selector floats free
#     of anything that positions it), or the attribute missing (so a wrapped
#     panel still tries to pin itself fixed). The contents links are checked
#     too, because wrapping the panel must not touch what it lists.
wrh = read("wrapped.html")
if wrh is not None:
    if not re.search(
        r'<div class="demo-wrap">\s*<aside class="[^"]*\brheo-stack\b[^"]*"'
        r'[^>]*\bdata-rheo-panel-wrapped="wrapped"',
        wrh,
    ):
        fail("wrapped.html: the stack is not a direct, wrapped child of .demo-wrap")
    if not re.search(r'<span class="rheo-contents-link"><a', wrh):
        fail("wrapped.html: no contents links rendered")

# 6g. NO OTHER PAGE IS WRAPPED. `data-rheo-panel-wrapped` must appear only
#     where `wrap:` was actually passed — a page that leaked it would still
#     drop its own panel into the flow with nothing pinning it.
for _name, _h in [(n, p["html"]) for n, p in pages.items()] + (
    [("frame.html", fh)] if fh is not None else []
):
    if "data-rheo-panel-wrapped" in _h:
        fail(f"{_name}: carries data-rheo-panel-wrapped without wrap:")

# 6h. THE STACK. `stack.html` passes `stack:` with panels around its own, so its one stack
#     holds three panels: "Earlier" (another page's entries), the page's own,
#     and "Later" (a hat and no rows). `frame-stack.html` stacks two frames.
#
#     THE MARKUP MUST BE FLAT: every hat and every body a DIRECT child of the
#     scroller, sharing a `data-panel` index, with no element per panel. The
#     stack pins hats with `position: sticky`, which clamps a hat
#     inside its parent, so a wrapper per panel would float the hats
#     mid-stack. Parsed rather than matched, since flatness is about depth.
from html.parser import HTMLParser

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"}


class Scroll(HTMLParser):
    """The children of each `.rheo-stack-scroll`, as (tag, attrs) lists."""

    def __init__(self):
        super().__init__()
        self.depth = 0
        self.inside = None  # depth of the scroller we are in
        self.stacks = []

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if self.inside is not None and self.depth == self.inside:
            self.stacks[-1].append((tag, a))
        if tag in VOID:
            return
        self.depth += 1
        if tag == "nav" and "rheo-stack-scroll" in (a.get("class") or "").split():
            self.inside = self.depth
            self.stacks.append([])

    def handle_endtag(self, tag):
        if tag in VOID:
            return
        if self.inside is not None and self.depth == self.inside:
            self.inside = None
        self.depth -= 1


def scroll_children(h):
    p = Scroll()
    p.feed(h)
    return p.stacks


def classes(a):
    return (a.get("class") or "").split()


# Each tree level's number column is one width: `stack` sets
# `--rheo-contents-num-width-<level>` from the widest number at that level in
# any panel, and each `<li>` reads its own level's. index.html runs to `1.10`
# at level 2, so its stack must say at least 4ch there.
ix = read("index.html")
if ix is not None:
    m = re.search(r'<aside class="rheo-stack[^"]*"[^>]*\bstyle="[^"]*--rheo-contents-num-width-2:\s*(\d+)ch', ix)
    if not m:
        fail("index.html: the rheo-stack carries no --rheo-contents-num-width-2")
    elif int(m.group(1)) < 4:
        fail(f"index.html: --rheo-contents-num-width-2 is {m.group(1)}ch, expected at least 4ch for 1.10")
    if not re.search(r'<li[^>]*data-level="2"[^>]*style="--rheo-contents-num-width: var\(--rheo-contents-num-width-2', ix) and \
       not re.search(r'<li[^>]*style="--rheo-contents-num-width: var\(--rheo-contents-num-width-2[^>]*data-level="2"', ix):
        fail("index.html: no data-level=2 <li> carries --rheo-contents-num-width: var(--rheo-contents-num-width-2")


sh = read("stack.html")
if sh is not None:
    n = len(re.findall(r'<aside class="[^"]*\brheo-stack\b', sh))
    if n != 1:
        fail(f"stack.html: expected exactly one rheo-stack, found {n}")
    hats = re.findall(r'<div class="rheo-panel-header\b', sh)
    if len(hats) != 3:
        fail(f"stack.html: expected three rheo-panel-header, found {len(hats)}")
    stacks = scroll_children(sh)
    kids = stacks[0] if stacks else []
    if [t for t, _ in kids] != ["div"] * 5:
        fail(f"stack.html: the scroller's children should be five divs, got {[t for t, _ in kids]}")
    # A panel with no rows has a hat and no body.
    want = [("rheo-panel-header", "0"), ("rheo-panel-body", "0"), ("rheo-panel-header", "1"),
            ("rheo-panel-body", "1"), ("rheo-panel-header", "2")]
    got = [(next((c for c in classes(a) if c in ("rheo-panel-header", "rheo-panel-body")), None),
            a.get("data-panel")) for _, a in kids]
    if got != want:
        fail(f"stack.html: not a flat run of hat, body per panel (the last panel has no body): {got}")
    # Each body is labelled by its own hat.
    hat_of = {a.get("data-panel"): a for _, a in kids if "rheo-panel-header" in classes(a)}
    for _, body in kids:
        if "rheo-panel-body" not in classes(body):
            continue
        hat = hat_of.get(body.get("data-panel"))
        if hat is None or not hat.get("id") or body.get("aria-labelledby") != hat.get("id"):
            fail(f"stack.html: panel {body.get('data-panel')}'s body is not aria-labelledby its hat")
    # Panel order: Earlier, the page's own, Later.
    titles = re.findall(r'<span class="rheo-panel-title">(?:<a [^>]*>)?([^<]*)', sh)
    if titles != ["Earlier", "Stack demo", "Later"]:
        fail(f"stack.html: hats out of order: {titles}")
    # Only the page's own hat is the page-progress track.
    if len(re.findall(r'rheo-contents-hat', sh)) != 1:
        fail("stack.html: rheo-contents-hat should be on the page's own hat only")
    # The third panel: a hat and no rows.
    if re.search(r'rheo-panel-body[^>]*data-panel="2"', sh):
        fail("stack.html: the third panel, with no rows, has a body")
    # "Earlier"'s hat links to the page its rows come from.
    if not re.search(r'<span class="rheo-panel-title"><a href="entries-target\.html#', sh):
        fail("stack.html: the Earlier hat does not link to entries-target.html")

fsh = read("frame-stack.html")
if fsh is not None:
    n = len(re.findall(r'<aside class="[^"]*\brheo-stack\b', fsh))
    if n != 1:
        fail(f"frame-stack.html: expected exactly one rheo-stack, found {n}")
    hats = re.findall(r'<div class="rheo-panel-header\b', fsh)
    if len(hats) != 2:
        fail(f"frame-stack.html: expected two hats, found {len(hats)}")
    stacks = scroll_children(fsh)
    kids = stacks[0] if stacks else []
    if [a.get("data-panel") for _, a in kids] != ["0", "0", "1", "1"]:
        fail(f"frame-stack.html: not a flat run of two panels: {kids}")

# 6j. STATES AND FOLDING, on book-2.html: the middle page of a three-page
#     book, whose stack is Preface, book one, book two (its own), book three,
#     Appendix. The hats' states must run read, read, current, unread, unread
#     — book one's panel read, its own current, book three's unread — and
#     every panel but the page's own is folded to its hat. `fold: 2` must be
#     in the HTML ITSELF, before any script: every item at tree depth 2 or
#     deeper that has children is closed, and every one above it open. And
#     `compress: 1` makes the two panels two away from the current one strips,
#     each with the `data-label` its hover title reads.
b2 = read("book-2.html")
if b2 is not None:
    kids = (scroll_children(b2) or [[]])[0]
    hats = [a for _, a in kids if "rheo-panel-header" in classes(a)]
    bodies = [a for _, a in kids if "rheo-panel-body" in classes(a)]
    states = [a.get("data-state") for a in hats]
    if states != ["read", "read", "current", "unread", "unread"]:
        fail(f"book-2.html: hat states should be read, read, current, unread, unread — got {states}")
    # Preface and Appendix have no rows, so a hat and no body.
    if [a.get("data-state") for a in bodies] != states[1:4]:
        fail("book-2.html: a body's data-state differs from its hat's")
    labels = [a.get("data-label") for a in hats]
    if labels != ["Preface", "Book one", "Book two", "Book three", "Appendix"]:
        fail(f"book-2.html: hats out of order, or a data-label missing: {labels}")
    folded = [("rheo-panel-folded" in classes(a)) for a in bodies]
    if folded != [True, False, True]:
        fail(f"book-2.html: only the page's own body should be open, folded = {folded}")
    strips = [("rheo-panel-strip" in classes(a)) for a in hats]
    if strips != [True, False, False, False, True]:
        fail(f"book-2.html: with compress: 1 exactly the hats two away should be strips, got {strips}")
    # The sticky offsets, as counts: book one's hat has one strip above it, book
    # three's one strip below it.
    if "--rheo-panel-strips-before: 1" not in (hats[1].get("style") or ""):
        fail(f"book-2.html: book one's hat does not count the strip above it: {hats[1].get('style')}")
    if "--rheo-panel-strips-after: 1" not in (hats[3].get("style") or ""):
        fail(f"book-2.html: book three's hat does not count the strip below it: {hats[3].get('style')}")
    m = re.search(r'<div class="rheo-panel-body[^"]*" data-panel="2"(.*?)</div>\s*<div class="rheo-panel-header', b2, re.S)
    own = m.group(1) if m else ""
    items = re.findall(r'<li class="rheo-contents-item([^"]*)" data-level="([0-9]+)"', own)
    parents = [(c.strip(), int(l)) for c, l in items if c.strip()]
    if not any(l >= 2 for _, l in parents):
        fail("book-2.html: no item at depth 2 or deeper has children, so fold: 2 is untested")
    wrong = [(c, l) for c, l in parents if (c == "rheo-contents-open") != (l < 2)]
    if wrong:
        fail(f"book-2.html: fold: 2 not written into the HTML — items in the wrong state: {wrong}")
    if not re.search(r'<button class="rheo-contents-toggle" type="button" aria-expanded="false"', own):
        fail("book-2.html: a closed item has no toggle with aria-expanded=false")
    # The page's own rows target this page; the other books' rows another.
    if not re.search(r'href="book-1\.html#', b2) or not re.search(r'href="book-3\.html#', b2):
        fail("book-2.html: the other books' rows do not link to their pages")

# 6k. A LIVE STACK, on one-book.html: a whole book on one page, whose stack
#     is chapters One, Two, Three and a hat-only End. No panel is marked
#     current, so the build makes the first current — the page loads at its
#     top — and every other panel unread and folded, before any script runs.
ob = read("one-book.html")
if ob is not None:
    if not re.search(r'<aside class="rheo-stack[^"]*"[^>]*\bdata-live="true"', ob):
        fail("one-book.html: the stack carries no data-live=\"true\"")
    if not re.search(r'<aside class="rheo-stack[^"]*"[^>]*\bdata-compress="1"', ob):
        fail("one-book.html: the stack carries no data-compress=\"1\"")
    kids = (scroll_children(ob) or [[]])[0]
    hats = [a for _, a in kids if "rheo-panel-header" in classes(a)]
    bodies = [a for _, a in kids if "rheo-panel-body" in classes(a)]
    states = [a.get("data-state") for a in hats]
    if states != ["current", "unread", "unread", "unread"]:
        fail(f"one-book.html: hat states should be current, unread, unread, unread — got {states}")
    # End has no rows, so a hat and no body.
    if [a.get("data-state") for a in bodies] != states[:3]:
        fail("one-book.html: a body's data-state differs from its hat's")
    folded = [("rheo-panel-folded" in classes(a)) for a in bodies]
    if folded != [False, True, True]:
        fail(f"one-book.html: only the first body should be open, folded = {folded}")
    # No live markup on a stack that is not live.
    for page in ("book-2.html", "stack.html", "index.html"):
        h = read(page)
        if h is not None and ("data-live" in h or "data-open" in h):
            fail(f"{page}: a stack that is not live carries live markup")

# 6l. `scroll: "none"`, on still.html: the stack carries data-scroll="false" and
#     no other page does.
st = read("still.html")
if st is not None:
    if not re.search(r'<aside class="rheo-stack[^"]*"[^>]*\bdata-scroll="false"', st):
        fail("still.html: the stack carries no data-scroll=\"false\"")
    for page in ("one-book.html", "book-2.html", "stack.html", "index.html", "frame-stack.html"):
        h = read(page)
        if h is not None and "data-scroll" in h:
            fail(f"{page}: a stack that scrolls carries data-scroll")

# 6l3. `strips: "row"` on still.html: the stack carries data-strips="row" and no
#      other page does.
if st is not None:
    if not re.search(r'<aside class="rheo-stack[^"]*"[^>]*\bdata-strips="row"', st):
        fail("still.html: the stack carries no data-strips=\"row\"")
    for page in ("one-book.html", "book-2.html", "stack.html", "index.html", "frame-stack.html"):
        h = read(page)
        if h is not None and "data-strips" in h:
            fail(f"{page}: a bar-strip stack carries data-strips")

# 6l2. `joined: true` on still.html: the stack carries data-joined="true" and no
#      other page does.
if st is not None:
    if not re.search(r'<aside class="rheo-stack[^"]*"[^>]*\bdata-joined="true"', st):
        fail("still.html: the stack carries no data-joined=\"true\"")
    for page in ("one-book.html", "book-2.html", "stack.html", "index.html", "frame-stack.html"):
        h = read(page)
        if h is not None and "data-joined" in h:
            fail(f"{page}: an unjoined stack carries data-joined")

# 6m. `bar:` on still.html: exactly one bar, before the scroller, with its icon,
#     label and top link; no other page has one.
if st is not None:
    if st.count('class="rheo-stack-bar"') != 1:
        fail("still.html: expected exactly one rheo-stack-bar")
    bi = st.find('class="rheo-stack-bar"')
    si = st.find('class="rheo-stack-scroll"')
    if bi < 0 or si < 0 or bi > si:
        fail("still.html: the bar does not come before rheo-stack-scroll")
    m = re.search(r'<div class="rheo-stack-bar">(.*?)</div>', st, re.S)
    if not m or "contents" not in m.group(1) or not ("&gt;_" in m.group(1) or ">_" in m.group(1)) \
            or "rheo-stack-bar-top" not in m.group(1):
        fail("still.html: the bar lacks its label, icon or top link")
    fm = re.search(r'<button[^>]*class="rheo-stack-bar-fold"[^>]*>', m.group(1) if m else "")
    if not fm or 'aria-expanded="true"' not in fm.group(0):
        fail("still.html: the bar lacks its fold button with aria-expanded=\"true\"")
    else:
        cm = re.search(r'aria-controls="([^"]+)"', fm.group(0))
        if not cm or not re.search(r'<nav[^>]*\bid="' + re.escape(cm.group(1)) + r'"[^>]*class="rheo-stack-scroll"|<nav[^>]*class="rheo-stack-scroll"[^>]*\bid="' + re.escape(cm.group(1)) + '"', st):
            fail("still.html: the fold button's aria-controls matches no rheo-stack-scroll nav id")
    for page in ("one-book.html", "book-2.html", "stack.html", "index.html", "frame-stack.html"):
        h = read(page)
        if h is not None and "rheo-stack-bar" in h:
            fail(f"{page}: a stack with no `bar:` carries a bar")

# 6i. `--rheo-panel-top` BELONGS TO THE STACK. Two placed stacks on one page
#     would fight over a value written on `<body>`, so no page may carry it in
#     an inline style there. (The runtime half is in the geometry probe.)
for name in sorted(os.listdir(H)):
    if not name.endswith(".html"):
        continue
    h = open(os.path.join(H, name)).read()
    if re.search(r'<body[^>]*style="[^"]*--rheo-panel-top', h):
        fail(f"{name}: --rheo-panel-top is set inline on <body>")

# 6b. DEEP LEVELS ARE TREE LEVELS. `nested.html` uses three heading depths.
#     Dropping the third silently omitted every `===`, leaving those sections
#     unreachable from the box with no error anywhere. All eight entries must
#     be listed, each depth must be a real nested level, and `data-level` must
#     carry that depth, since the script's progress geometry needs to know a
#     `===` is inside its `==`.
if "nested.html" in pages:
    p = pages["nested.html"]
    if len(p["links"]) != 8:
        fail(f"nested.html: expected all 8 entries, got {len(p['links'])} — a level was dropped")
    if sorted(set(p["levels"])) != ["1", "2", "3"]:
        fail(f"nested.html: data-level should carry real depths 1/2/3, got {sorted(set(p['levels']))}")
    if p["levels"] != ["1", "2", "3", "3", "2", "1", "2", "3"]:
        fail(f"nested.html: unexpected data-level sequence {p['levels']}")
    # A depth-3 item sits in a children list inside a children list.
    if not re.search(
        r'<ol class="rheo-contents-children">(?:(?!</ol>).)*?<ol class="rheo-contents-children">'
        r'<li class="rheo-contents-item[^"]*" data-level="3"',
        p["html"],
    ):
        fail("nested.html: a depth-3 entry is not in a list nested two deep")
    if p["nums"] != ["1", "1.1", "1.1.1", "1.1.2", "1.2", "2", "2.1", "2.1.1"]:
        fail(f"nested.html: unexpected numbering {p['nums']}")

# 6c. THE ROOKERY THEME CLASS IS MODE-SPECIFIC. `.rheo-contents-rookery` maps
#     `--idea-*` onto this package's variables, and those only exist inside a
#     rookery's idea box. None of these demo pages is a rookery, so none may
#     carry the class — if one did, every mapped variable would fall through
#     to its fallback and the mapping would be silently untested.
for name, p in pages.items():
    if "rheo-contents-rookery" in p["html"]:
        fail(f"{name}: carries .rheo-contents-rookery outside rookery mode")

# 7. PAGE SCOPING. rheo compiles the whole project in ONE Typst pass, so an
#    unfiltered `query()` returns every page's elements. This is the assertion
#    that catches that: neither page may list any of the other's entries.
names = sorted(pages)
for i, na in enumerate(names):
    if not pages[na]["labels"]:
        fail(f"{na} listed nothing at all")
    for nb in names[i + 1 :]:
        leak = set(pages[na]["labels"]) & set(pages[nb]["labels"])
        if leak:
            fail(f"{na} and {nb} list each other's entries — query is not page-scoped: {sorted(leak)}")

# 8. The default `separator: heading` path, on index.html: nested numbering,
#    a subsection row, and dedup of the two identical "Notes" headings.
if "index.html" in pages:
    p = pages["index.html"]
    if "1.1" not in p["nums"]:
        fail(f"index.html: no nested numbering, so no subsection was drawn: {p['nums']}")
    if not re.search(r'<ol class="rheo-contents-children"><li class="rheo-contents-item[^"]*" data-level="2"', p["html"]):
        fail("index.html: no nested children list — the second level is not being nested")
    notes = [t for _, t in p["links"] if re.fullmatch(r"notes(-\d+)?", t)]
    if sorted(notes) != ["notes", "notes-2"]:
        fail(f"index.html: the two identical 'Notes' headings did not dedup to notes/notes-2: {notes}")

# 9. The `separator:` path, on sections.html. Its sections are figures, not
#    headings — the case waterline's weeknotes are an instance of, where a
#    template consumes the author's headings and re-emits the titles as raw
#    HTML that `query(heading)` cannot see.
if "sections.html" in pages:
    p = pages["sections.html"]
    if p["labels"] != ["Alpha", "Beta", "Alpha"]:
        fail(f"sections.html: expected the three figure captions as labels, got {p['labels']}")
    if [t for _, t in p["links"]] != ["alpha", "beta", "alpha-2"]:
        fail(f"sections.html: wrong ids on the separator path: {[t for _, t in p['links']]}")
    # `separator:` REPLACES the default; it does not add to it. The page's one
    # real heading must not appear.
    if any("not headings" in l for l in p["labels"]):
        fail("sections.html: a real heading was listed even though separator: was set")
    # Figures carry neither `depth` nor `level`, so the list is flat. A
    # subsection row here means entry-depth invented a hierarchy.
    if "rheo-contents-children" in p["html"]:
        fail("sections.html: flat entries were rendered as nested children")
    if p["nums"] != ["1", "2", "3"]:
        fail(f"sections.html: flat entries should number 1,2,3 — got {p['nums']}")

# 9b. `numbered:` AS A FUNCTION ON numbers.html. The caller's function
#     supplies each row's number; the package's own `1`/`1.1` must not appear.
if "numbers.html" in pages:
    p = pages["numbers.html"]
    if p["nums"] != ["7", "7.1"]:
        fail(f"numbers.html: rows should carry the caller's numbers 7, 7.1 — got {p['nums']}")

# 9c. ROWS AS DATA ON entries.html. The rows are supplied, not queried: "One a"
#     nests under "One", "Deep" said depth 4 and must sit exactly one level
#     below "Alpha elsewhere", that row's label target resolves across pages to
#     `entries-target.html#<id>`, and no anchor is emitted since the targets
#     already exist.
eh = read("entries.html")
if eh is not None:
    if not re.search(
        r'<li class="rheo-contents-item[^"]*" data-level="1"[^>]*><span class="rheo-contents-link"><a href="#one">'
        r'(?:(?!</li>).)*</a></span><button[^>]*></button><div class="rheo-contents-kids"><ol class="rheo-contents-children">'
        r'<li class="rheo-contents-item[^"]*" data-level="2"[^>]*>(?:(?!</li>).)*One a',
        eh,
    ):
        fail("entries.html: 'One a' is not in a rheo-contents-children list under 'One'")
    if not re.search(r'<li class="rheo-contents-item[^"]*" data-level="2"[^>]*><span class="rheo-contents-link"><a href="#deep">', eh):
        fail("entries.html: 'Deep' is not at data-level 2")
    if not re.search(
        r'<ol class="rheo-contents-children"><li class="rheo-contents-item[^"]*" data-level="2"[^>]*>'
        r'<span class="rheo-contents-link"><a href="#deep">',
        eh,
    ) or not re.search(r'Alpha elsewhere</span></a></span><button[^>]*></button><div class="rheo-contents-kids"><ol class="rheo-contents-children"><li[^>]*data-level="2"[^>]*><span class="rheo-contents-link"><a href="#deep"', eh):
        fail("entries.html: 'Deep' is not nested under 'Alpha elsewhere'")
    if not re.search(r'<a href="entries-target\.html#[^"]+"><span class="rheo-contents-num">2</span><span class="rheo-contents-label">Alpha elsewhere', eh):
        fail("entries.html: 'Alpha elsewhere' does not link to entries-target.html#<id>")
    if "rheo-contents-anchor" in eh:
        fail("entries.html: an anchor was emitted although the entries were supplied")
    th = read("entries-target.html")
    m = re.search(r'<a href="entries-target\.html#([^"]+)"', eh)
    if th is not None and m and f'id="{m.group(1)}"' not in th:
        fail(f"entries.html: the label target id {m.group(1)} does not exist on entries-target.html")

# 10. NON-HTML TARGETS GET THE DOCUMENT UNTOUCHED. `contents` returns `doc`
#     unwrapped when `target() != "html"`, so none of its markup may reach the
#     EPUB: a fixed progress rail is meaningless in a reflowable book, and EPUB
#     builds its own outline from the headings. Asserted because the show rule
#     is applied unconditionally by the vertebra, so a regression in the target
#     guard is invisible in the HTML the assertions above read.
epub = os.path.join(os.path.dirname(H), "epub", "rheo.epub")
if not os.path.isfile(epub):
    fail(f"no EPUB at {epub}")
else:
    with zipfile.ZipFile(epub) as z:
        leaked = sorted(
            n
            for n in z.namelist()
            if n.endswith((".xhtml", ".html"))
            and any(k in z.read(n) for k in (b"rheo-contents-panel", b"rheo-stack"))
        )
    if leaked:
        fail(f"contents-box markup leaked into the EPUB: {leaked}")

if not bad:
    total = sum(len(p["links"]) for p in pages.values())
    print(
        f"  contents: {len(pages)} pages, {total} rows, every id resolves, "
        f"pages scoped apart, both separator paths correct, EPUB clean"
    )
sys.exit(bad)
PY

# 11. RUNTIME VISIBILITY, on hidden.html. The static HTML above lists all
#     three rows — `query(heading)` sees the hidden one same as any other, and
#     the regex checks above cannot tell the two apart. What must not happen
#     is the SCRIPT treating a row as though its target were on the page:
#     `contents.js` hides a row whose target has no layout box
#     (`getClientRects()` is empty), which needs a real layout engine to
#     assert on, so this runs through headless Chromium rather than the regex
#     checks above.
if command -v chromium >/dev/null 2>&1; then
  hidden_copy="$H/_hidden_check.html"
  cp "$H/hidden.html" "$hidden_copy"
  python3 - "$hidden_copy" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
js = """<script>
// contents.js's own script tag carries `defer`, so it runs after parsing but
// before `load` — this listener has to wait for `load` too, or it reads the
// rows before that script has had a chance to hide any of them.
window.addEventListener('load', () => {
  const rows = [...document.querySelectorAll('.rheo-contents-item')];
  const hidden = rows.filter((r) => r.hidden);
  const out = {
    total: rows.length,
    hiddenCount: hidden.length,
    hiddenLabels: hidden.map((r) => r.querySelector('.rheo-contents-label').textContent),
  };
  document.title = btoa(JSON.stringify(out));
});
</script>"""
open(p, "w").write(s.replace("</body>", js + "</body>"))
PY
  # `--allow-file-access-from-files`: the package's script is a `type="module"`,
  # which Chromium refuses to load from `file://` as a cross-origin request —
  # without it no script runs and every runtime assertion reads an unscripted page.
  #
  # `file://` needs an ABSOLUTE path — a relative one is not an error, it
  # loads Chromium's own no-such-scheme page, whose title is the url itself,
  # so the base64 decode below fails on the literal string instead of a
  # helpful "no title" report.
  dom=$(timeout 60 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
    --window-size=1440,900 --virtual-time-budget=3000 \
    --dump-dom "file://$(realpath "$hidden_copy")" 2>/dev/null)
  rm -f "$hidden_copy"
  title=$(printf '%s' "$dom" | grep -o '<title>[^<]*</title>' | sed 's#</\?title>##g')
  if [ -z "$title" ]; then
    note "hidden.html: headless Chromium produced no title output"
  else
    python3 -c "
import base64, json, sys
data = json.loads(base64.b64decode(sys.argv[1]))
bad = False
if data['total'] != 3:
    print(f'FAIL: hidden.html: expected 3 rows in the DOM, got {data[\"total\"]}'); bad = True
if data['hiddenCount'] != 1:
    print(f'FAIL: hidden.html: expected exactly one hidden row, got {data[\"hiddenCount\"]}'); bad = True
if data['hiddenLabels'] != ['Concealed']:
    print(f'FAIL: hidden.html: wrong row hidden at runtime: {data[\"hiddenLabels\"]}'); bad = True
if not bad:
    print('  hidden.html: 3 rows, 1 hidden at runtime (Concealed), 2 visible')
sys.exit(1 if bad else 0)
" "$title" || fail=1
  fi
else
  note "hidden.html: chromium not on PATH — runtime visibility not checked"
fi

# 12. `outlined: false`, on hidden.html. The heading renders, and the default
#     separator gives it no row.
grep -q '>Unlisted</h2>' "$H/hidden.html" || note "hidden.html: the outlined: false heading did not render"
if grep -q 'rheo-contents-label">Unlisted<' "$H/hidden.html"; then
  note "hidden.html: the outlined: false heading got a row"
else
  echo "  hidden.html: outlined: false heading rendered, no row"
fi

# 13. GEOMETRY, on nested.html at 1440x900, and the title's alignment on
#     side.html. Placement is the one thing the static checks cannot see: it is
#     measured by the script from the live layout. The page's own script waits
#     for `load` (contents.js is `defer`, so it has run by then) and for the
#     fonts, and publishes the numbers in the title, as the check above does.
if command -v chromium >/dev/null 2>&1; then
  probe() { # page, script body that assigns `out`
    local copy="$H/_geometry_check.html"
    cp "$H/$1" "$copy"
    python3 - "$copy" "$2" <<'PY'
import sys
p, body = sys.argv[1], sys.argv[2]
s = open(p).read()
js = ("<script>window.addEventListener('load', () => document.fonts.ready.then(() => {"
      "const q = (s) => document.querySelector(s); let out = {};" + body +
      "document.title = btoa(JSON.stringify(out)); }));</script>")
open(p, "w").write(s.replace("</body>", js + "</body>"))
PY
    timeout 60 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
      --window-size=1440,900 --virtual-time-budget=3000 \
      --dump-dom "file://$(realpath "$copy")" 2>/dev/null \
      | grep -o '<title>[^<]*</title>' | sed 's#</\?title>##g'
    rm -f "$copy"
  }

  # The reserved element is `body` (the default `reserve:`); its content box is
  # the border box less border and padding on the side the panel is on.
  title=$(probe nested.html '
    const a = q(".rheo-stack").getBoundingClientRect();
    const b = q("body").getBoundingClientRect(), c = getComputedStyle(q("body"));
    const cl = b.left + parseFloat(c.borderLeftWidth) + parseFloat(c.paddingLeft);
    const cr = b.right - parseFloat(c.borderRightWidth) - parseFloat(c.paddingRight);
    out = {
      width: a.width,
      gap: a.left - cr,
      leftSpace: cl,
      rightSpace: innerWidth - a.right,
      maxHeight: parseFloat(getComputedStyle(q(".rheo-stack-scroll")).maxHeight) || 0,
      bodyTop: document.body.style.getPropertyValue("--rheo-panel-top"),
      stackTop: q(".rheo-stack").style.getPropertyValue("--rheo-panel-top"),
      titleLeft: q(".rheo-panel-title").getBoundingClientRect().left,
      numLeft: q(".rheo-contents-list > .rheo-contents-item > .rheo-contents-link .rheo-contents-num").getBoundingClientRect().left,
    };')
  if [ -z "$title" ]; then
    note "nested.html: headless Chromium produced no geometry"
  else
    python3 -c "
import base64, json, sys
d = json.loads(base64.b64decode(sys.argv[1]))
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print('FAIL: nested.html: ' + msg); bad = True
chk(abs(d['width'] - 288) <= 1, f'stack should be 288px wide, got {d[\"width\"]}')
chk(abs(d['gap'] - 40) <= 2, f'gap to the column should be 40px, got {d[\"gap\"]}')
chk(abs(d['leftSpace'] - d['rightSpace']) <= 4,
    f'column and box are not one centred group: {d[\"leftSpace\"]}px left, {d[\"rightSpace\"]}px right')
chk(0 < d['maxHeight'] < 900, f'the scroller should be capped below the 900px viewport, got {d[\"maxHeight\"]}')
chk(d['bodyTop'] == '', f'--rheo-panel-top was written on body: {d[\"bodyTop\"]}')
chk(abs(d['titleLeft'] - d['numLeft']) <= 2,
    f'title should start on the number column: title {d[\"titleLeft\"]}, number {d[\"numLeft\"]}')
if not bad:
    print('  nested.html: stack 288px wide, 40px from the column, centred with it, scroller capped, title on the number column')
sys.exit(1 if bad else 0)
" "$title" || fail=1
  fi

  # `side: left` mirrors the frame; the title must still start on the rows'
  # own left edge.
  title=$(probe side.html '
    out = {
      titleLeft: q(".rheo-panel-title").getBoundingClientRect().left,
      numLeft: q(".rheo-contents-list > .rheo-contents-item > .rheo-contents-link .rheo-contents-num").getBoundingClientRect().left,
    };')
  if [ -z "$title" ]; then
    note "side.html: headless Chromium produced no geometry"
  else
    python3 -c "
import base64, json, sys
d = json.loads(base64.b64decode(sys.argv[1]))
if abs(d['titleLeft'] - d['numLeft']) > 2:
    print(f'FAIL: side.html: title should start on the number column: title {d[\"titleLeft\"]}, number {d[\"numLeft\"]}')
    sys.exit(1)
print('  side.html: title on the number column')
" "$title" || fail=1
  fi
else
  note "nested.html: chromium not on PATH — geometry not checked"
fi

# 14. FOLD AND FOLLOW, on book-2.html, through `stack-test.js`: a copy of the
#     page with that script first in `<head>` scrolls the page in steps and
#     reports what the stack did in `<pre id="REPORT">`. Asserted:
#
#     - after scrolling onto a depth-3 heading, the open items at depth 2 and
#       deeper (`fold: 2`) are EXACTLY its ancestors at those depths: the
#       path opened, the previous path closed, its own children not opened;
#     - the active row has settled within 4px of the focal line;
#     - the earlier hat (book one) is stuck at its computed `top` and the
#       later one (book three) at its computed `bottom`, within 1px;
#     - each strip is no taller than `--rheo-panel-strip-height` plus 1px.
#
#     Headless Chromium runs one animation frame under virtual time, which
#     is why the script shims it; a run of about a dozen steps wants a budget
#     of at least 60s.
if command -v chromium >/dev/null 2>&1; then
  stack_copy="$H/_stack_check.html"
  python3 - "$H/book-2.html" "$stack_copy" "$(realpath stack-test.js)" <<'PY'
import sys
src, dst, js = sys.argv[1:]
s = open(src).read()
open(dst, "w").write(s.replace("<head>", f'<head><script src="file://{js}"></script>', 1))
PY
  report=$(timeout 120 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
    --window-size=1440,900 --virtual-time-budget=90000 \
    --dump-dom "file://$(realpath "$stack_copy")" 2>/dev/null \
    | python3 -c "
import html, re, sys
m = re.search(r'<pre id=\"REPORT\">(.*?)</pre>', sys.stdin.read(), re.S)
print(html.unescape(m.group(1)) if m else '')
")
  rm -f "$stack_copy"
  if [ -z "$report" ]; then
    note "book-2.html: stack-test.js wrote no report"
  else
    python3 - "$report" <<'PY' || fail=1
import json, sys
r = json.loads(sys.argv[1])
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print("FAIL: book-2.html: " + msg)
        bad = True
if "error" in r:
    chk(False, "stack-test.js threw: " + r["error"])
    sys.exit(1)
for u in r.get("unsettled", []):
    chk(False, f"the stack never came to rest after {u['at']}: {u}")
f, lv = r["final"], r["levels"]
chk(f["active"] == r["target"], f"the active row should be {r['target']}, got {f['active']}")
deep_open = sorted(i for i in f["open"] if lv[i] >= 2)
deep_path = sorted(i for i in r["ancestors"] if lv[i] >= 2)
chk(deep_path != [], "the target has no ancestor at depth 2, so the path is untested")
chk(deep_open == deep_path, f"open items at depth >= 2 should be exactly the target's ancestors {deep_path}, got {deep_open}")
chk(all(i in f["open"] for i in r["ancestors"]), f"an ancestor of the target is closed: open {f['open']}")
chk(f["closedMax"] < 0.5, f"a closed list still takes {f['closedMax']}px")
chk(f["openMin"] > 5, f"an open list is only {f['openMin']}px tall")
chk(f["closedVisible"] == 0, f"{f['closedVisible']} closed lists are not visibility: hidden, so their links stay in the tab order")
chk(abs(f["off"] - f["focal"]) <= 4, f"the active row is {f['off']}px down the stack, not within 4px of the focal line {f['focal']}")
# A hat's computed offset is the summed height of the hats before it (for
# `top`) or after it (for `bottom`), and a stuck hat sits exactly there.
hs = f["hats"]
names = [h["label"] for h in hs]
for name, edge in (("Book one", "top"), ("Book two", "top"), ("Book three", "bottom")):
    i = names.index(name)
    others = hs[:i] if edge == "top" else hs[i + 1:]
    want = sum(h["height"] for h in others)
    css = hs[i]["cssTop" if edge == "top" else "cssBottom"]
    chk(abs(css - want) <= 1, f"{name}'s hat has {edge} {css}px, but the hats {'before' if edge == 'top' else 'after'} it sum to {want}px")
    chk(abs(hs[i][edge] - css) <= 1, f"{name}'s hat is {hs[i][edge]}px from the {edge}, not stuck at its {css}px")
strips = [h for h in f["hats"] if h["strip"]]
chk(len(strips) == 2, f"expected two strips, got {len(strips)}")
for h in strips:
    chk(h["height"] <= r["stripHeight"] + 1, f"strip {h['label']} is {h['height']}px tall, over {r['stripHeight']}px")
# Every step on the way down kept the active row on the line, unless the
# stack had run out of room to scroll (the foot of the page).
room = r["scrollHeight"] - r["scrollerHeight"]
for s in r["steps"]:
    if s["active"] and s["scrollTop"] < room - 1:
        chk(abs(s["off"] - s["focal"]) <= 4, f"at y={s['y']} the active row sat {s['off']}px down, focal {s['focal']}")
if not bad:
    print(f"  book-2.html: {len(r['steps'])} scroll steps, path {deep_path} open alone, row {abs(f['off'] - f['focal']):.1f}px off the focal line, hats stuck at their offsets, strips {r['stripHeight']:g}px"
          + ("" if r["interpolateSize"] else " (grid fallback)")
          + (f", {r['stalled']} stalled transitions started by hand" if r.get("stalled") else "")
          + (f", {r['frozen']} frozen ones finished" if r.get("frozen") else ""))
sys.exit(1 if bad else 0)
PY
  fi
else
  note "book-2.html: chromium not on PATH — fold and follow not checked"
fi

# 15. LIVE PANELS, on one-book.html, through `stack-test.js` as in 14: the
#     whole book is on one page, and the script decides which panel is
#     current. Asserted: scrolled onto a subheading of chapter Two, the hats
#     read `read, current, unread` (End stays unread), only Two's body is
#     open, and every active row in the whole stack is in Two — exactly one
#     chain, the subheading and the chapter row enclosing it, which stays
#     active while its children pass as in any stack; scrolled back to the
#     top, One is current and open again, with no row of another panel
#     active (none of One's either: its heading is below the line). Strips
#     (`compress: 1`) and the page-progress hat follow the current panel.
if command -v chromium >/dev/null 2>&1; then
  live_copy="$H/_live_check.html"
  python3 - "$H/one-book.html" "$live_copy" "$(realpath stack-test.js)" <<'PY'
import sys
src, dst, js = sys.argv[1:]
s = open(src).read()
open(dst, "w").write(s.replace("<head>", f'<head><script src="file://{js}"></script>', 1))
PY
  report=$(timeout 120 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
    --window-size=1440,900 --virtual-time-budget=30000 \
    --dump-dom "file://$(realpath "$live_copy")" 2>/dev/null \
    | python3 -c "
import html, re, sys
m = re.search(r'<pre id=\"REPORT\">(.*?)</pre>', sys.stdin.read(), re.S)
print(html.unescape(m.group(1)) if m else '')
")
  rm -f "$live_copy"
  if [ -z "$report" ]; then
    note "one-book.html: stack-test.js wrote no report"
  else
    python3 - "$report" <<'PY' || fail=1
import json, sys
r = json.loads(sys.argv[1])
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print("FAIL: one-book.html: " + msg)
        bad = True
if "error" in r:
    chk(False, "stack-test.js threw: " + r["error"])
    sys.exit(1)
for u in r.get("unsettled", []):
    chk(False, f"the stack never came to rest after {u['at']}: {u}")
if "live" not in r:
    chk(False, "stack-test.js did not see a live stack")
    sys.exit(1)
L = r["live"]
chk(L["start"]["labels"] == ["One", "Two", "Three", "End"], f"hats out of order: {L['start']['labels']}")
for name, snap, states, open_, panel in (
    ("at the top", L["start"], ["current", "unread", "unread", "unread"], ["One"], "One"),
    ("in chapter Two", L["two"], ["read", "current", "unread", "unread"], ["Two"], "Two"),
    ("back at the top", L["top"], ["current", "unread", "unread", "unread"], ["One"], "One"),
):
    chk(snap["states"] == states, f"{name} the hats should read {states}, got {snap['states']}")
    chk(snap["open"] == open_, f"{name} only {open_} should be open, got {snap['open']}")
    rows = snap["activeRows"]
    chk(all(x["panel"] == panel for x in rows), f"{name} the active row should be in {panel}, got {rows}")
    chk(snap["pageHat"] == [panel], f"{name} the page-progress hat should be {panel}'s, got {snap['pageHat']}")
# The reading position is just past `c2-2`'s heading: that row is active,
# and so is the chapter row enclosing it, and nothing else in any panel.
chk([x["href"] for x in L["two"]["activeRows"]] == ["#c2", "#c2-2"],
    f"in chapter Two the active rows should be exactly #c2 and #c2-2, got {L['two']['activeRows']}")
# compress: 1 — a hat more than one panel from the current one is a strip.
chk(L["two"]["strips"] == [False, False, False, True], f"in chapter Two only End should be a strip, got {L['two']['strips']}")
chk(L["top"]["strips"] == [False, False, True, True], f"at the top Three and End should be strips, got {L['top']['strips']}")
if not bad:
    print("  one-book.html: live stack switched One -> Two -> One, active rows in the current panel only, strips and page hat followed"
          + (f", {r['stalled']} stalled transitions started by hand" if r.get("stalled") else "")
          + (f", {r['frozen']} frozen ones finished" if r.get("frozen") else ""))
sys.exit(1 if bad else 0)
PY
  fi
else
  note "one-book.html: chromium not on PATH — live panels not checked"
fi

# 16. A STACK THAT DOES NOT SCROLL, on still.html (`scroll: "none"`,
#     `compress: 0`), through `stack-test.js` as in 15. Scrolled into chapter
#     Two: Two is current and open, every other hat is a strip, read and unread
#     strips have the same computed background, and the scroller never
#     scrolled (`scrollTop` 0, computed `overflow-y` visible).
if command -v chromium >/dev/null 2>&1; then
  still_copy="$H/_still_check.html"
  python3 - "$H/still.html" "$still_copy" "$(realpath stack-test.js)" <<'PY'
import sys
src, dst, js = sys.argv[1:]
s = open(src).read()
open(dst, "w").write(s.replace("<head>", f'<head><script src="file://{js}"></script>', 1))
PY
  report=$(timeout 120 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
    --window-size=1440,900 --virtual-time-budget=30000 \
    --dump-dom "file://$(realpath "$still_copy")" 2>/dev/null \
    | python3 -c "
import html, re, sys
m = re.search(r'<pre id=\"REPORT\">(.*?)</pre>', sys.stdin.read(), re.S)
print(html.unescape(m.group(1)) if m else '')
")
  rm -f "$still_copy"
  if [ -z "$report" ]; then
    note "still.html: stack-test.js wrote no report"
  else
    python3 - "$report" <<'PY' || fail=1
import json, sys
r = json.loads(sys.argv[1])
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print("FAIL: still.html: " + msg)
        bad = True
if "error" in r:
    chk(False, "stack-test.js threw: " + r["error"])
    sys.exit(1)
for u in r.get("unsettled", []):
    chk(False, f"the stack never came to rest after {u['at']}: {u}")
if "live" not in r:
    chk(False, "stack-test.js did not see a live stack")
    sys.exit(1)
T = r["live"]["two"]
chk(T["labels"] == ["One", "Two", "Three", "End"], f"hats out of order: {T['labels']}")
chk(T["states"] == ["read", "current", "unread", "unread"], f"in chapter Two the hats should read read, current, unread, unread, got {T['states']}")
chk(T["open"] == ["Two"], f"only Two should be open, got {T['open']}")
chk(T["strips"] == [True, False, True, True], f"every hat but Two should be a strip, got {T['strips']}")
chk(T["bgs"][0] == T["bgs"][2] == T["bgs"][3], f"read and unread strips differ in background: {T['bgs']}")
chk(T["bgs"][0] != T["bgs"][1], f"the current hat is no different from a strip: {T['bgs']}")
for name in ("start", "two", "top"):
    S = r["live"][name]
    chk(S["scrollTop"] == 0, f"{name}: the scroller scrolled to {S['scrollTop']}")
    chk(S["overflowY"] == "visible", f"{name}: the scroller's overflow-y is {S['overflowY']}, not visible")
# Joined: the bar sits flush on the first strip, and every pair of visible
# scroller children touches.
S = r["live"]["two"]
chk(S["barBottom"] is not None and S["firstStripTop"] is not None, "joined: no bar or no strip to measure")
if S["barBottom"] is not None and S["firstStripTop"] is not None:
    chk(abs(S["barBottom"] - S["firstStripTop"]) <= 1, f"joined: bar bottom {S['barBottom']} vs first strip top {S['firstStripTop']}")
chk(len(S["gaps"]) >= 3 and all(abs(g) <= 1 for g in S["gaps"]), f"joined: gaps between panels {S['gaps']}")
# Row strips: the hat's grey, titled, linked, and exactly the variable's height.
# The open body is the page's white, so the active panel stands out from them.
chk(S["hatBg"] != S["pageBg"], f"the hat's grey {S['hatBg']} is the page's {S['pageBg']}")
chk(S["openBgs"] == [S["pageBg"]], f"open body should be the page background {S['pageBg']}, got {S['openBgs']}")
chk(len(S["stripRows"]) == 3, f"expected 3 strips, got {len(S['stripRows'])}")
for sr in S["stripRows"]:
    chk(sr["bg"] == S["hatBg"], f"row strip {sr['label']}: background {sr['bg']} is not the hat's grey {S['hatBg']}")
    chk(sr["titleHeight"] > 0, f"row strip {sr['label']}: title not visible")
    # `End` is a bare panel with no `href`, so it has a title and no link.
    if sr["label"] != "End":
        chk(sr["href"] is not None, f"row strip {sr['label']}: title holds no <a href>")
    chk(sr["cssHeight"] is not None and abs(sr["height"] - sr["cssHeight"]) <= 1, f"row strip {sr['label']}: height {sr['height']} vs variable {sr['cssHeight']}")
if not bad:
    print("  still.html: scroll: none stack, Two current and open, the rest titled row strips, scroller never scrolled")
sys.exit(1 if bad else 0)
PY
  fi
else
  note "still.html: chromium not on PATH — scroll: none not checked"
fi

# 17. CHAPTER FOLD ARROWS. Statically, on book-2.html: every hat whose body
#     has rows carries exactly one `rheo-panel-toggle` as its last child, a
#     hat with no rows (Preface, Appendix) carries none, and a folded hat's
#     arrow says `aria-expanded="false"`, an open one's "true". Then through
#     `stack-test.js` under `?test=fold`, as in 14-16, on three pages:
#
#     - book-2.html (static) and one-book.html (live): clicking the last
#       folded hat's arrow lays its body out; scrolling (onto chapter Two on
#       the live page, which makes Two current) leaves it open; clicking the
#       arrow again hides the body. The arrow's `aria-expanded` follows.
#       Then a row and the current panel, each folded by its arrow, stay
#       folded through a 3px nudge of the page, and the panel opens again once
#       the page is scrolled onto its next row: a reader's close lasts until
#       they reach another section, not until the page merely moves.
#     - still.html (`strips: "row"`): every row strip's arrow is shown, sits
#       inside the strip, right of its title, and the strip keeps its height.
python3 - "$H" <<'PY' || fail=1
import os, re, sys
H = sys.argv[1]
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print("FAIL: book-2.html: " + msg)
        bad = True
s = open(os.path.join(H, "book-2.html")).read()
parts = list(re.finditer(r'<div class="rheo-panel-(header|body)\b[^"]*"[^>]*>', s))
seen = 0
for k, m in enumerate(parts):
    if m.group(1) != "header":
        continue
    hat = s[m.start():s.index("</div>", m.end())]
    label = re.search(r'data-label="([^"]*)"', m.group(0))
    label = label.group(1) if label else "?"
    nxt = parts[k + 1] if k + 1 < len(parts) else None
    body_rows = False
    if nxt is not None and nxt.group(1) == "body":
        end = parts[k + 2].start() if k + 2 < len(parts) else len(s)
        body_rows = "rheo-contents-item" in s[nxt.start():end]
    toggles = re.findall(r'<button class="rheo-panel-toggle" type="button" aria-expanded="(true|false)"', hat)
    forced_shut = 'data-open="false"' in m.group(0)
    want = 1 if body_rows and not forced_shut else 0
    chk(len(toggles) == want, f"hat {label} carries {len(toggles)} fold arrows, expected {want}")
    if toggles:
        seen += 1
        chk(hat.rstrip().endswith("</button>"), f"hat {label}'s fold arrow is not its last child")
        folded = "rheo-panel-folded" in m.group(0)
        chk(toggles[0] == ("false" if folded else "true"), f"hat {label} is {'folded' if folded else 'open'} but its arrow says aria-expanded={toggles[0]}")
chk(seen == 3, f"expected arrows on the three books' hats, got {seen}")
if not bad:
    print(f"  book-2.html: {seen} fold arrows, one per hat with rows, aria-expanded matching the fold")
sys.exit(1 if bad else 0)
PY
if command -v chromium >/dev/null 2>&1; then
  for page in book-2.html one-book.html still.html; do
    fold_copy="$H/_fold_check.html"
    python3 - "$H/$page" "$fold_copy" "$(realpath stack-test.js)" <<'PY'
import sys
src, dst, js = sys.argv[1:]
s = open(src).read()
open(dst, "w").write(s.replace("<head>", f'<head><script src="file://{js}"></script>', 1))
PY
    report=$(timeout 120 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
      --window-size=1440,900 --virtual-time-budget=30000 \
      --dump-dom "file://$(realpath "$fold_copy")?test=fold" 2>/dev/null \
      | python3 -c "
import html, re, sys
m = re.search(r'<pre id=\"REPORT\">(.*?)</pre>', sys.stdin.read(), re.S)
print(html.unescape(m.group(1)) if m else '')
")
    rm -f "$fold_copy"
    if [ -z "$report" ]; then
      note "$page: stack-test.js wrote no fold report"
      continue
    fi
    python3 - "$page" "$report" <<'PY' || fail=1
import json, sys
page, raw = sys.argv[1], sys.argv[2]
r = json.loads(raw)
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print(f"FAIL: {page}: " + msg)
        bad = True
if "error" in r:
    chk(False, "stack-test.js threw: " + r["error"])
    sys.exit(1)
for u in r.get("unsettled", []):
    chk(False, f"the stack never came to rest after {u['at']}: {u}")
F = r["fold"]
if page == "still.html":
    rows = F["rowStrips"]
    chk(len(rows) > 0, "no row strips to measure")
    for x in rows:
        if not x["toggle"]:
            continue
        chk(x["shown"], f"row strip {x['label']}: its fold arrow is hidden")
        chk(x["inside"], f"row strip {x['label']}: its fold arrow overflows the strip")
        chk(x["rightOfTitle"], f"row strip {x['label']}: its fold arrow overlaps the title")
        chk(abs(x["height"] - F["stripHeight"]) <= 1, f"row strip {x['label']}: {x['height']}px tall, not {F['stripHeight']}px")
    chk(any(x["toggle"] for x in rows), "no row strip carries a fold arrow")
    if not bad:
        print(f"  still.html: {sum(x['toggle'] for x in rows)} row-strip fold arrows shown inside their strips, right of the title")
    sys.exit(1 if bad else 0)
chk("error" not in F, F.get("error", ""))
if bad:
    sys.exit(1)
L = F["label"]
chk(not F["before"]["visible"] and F["before"]["expanded"] == "false", f"{L} should start folded with aria-expanded=false: {F['before']}")
chk(F["opened"]["visible"] and not F["opened"]["folded"] and not F["opened"]["strip"], f"clicking {L}'s arrow should open it: {F['opened']}")
chk(F["opened"]["expanded"] == "true", f"{L}'s arrow should say aria-expanded=true once open: {F['opened']}")
chk(F["scrolled"]["visible"] and F["scrolled"]["expanded"] == "true", f"{L} should stay open after scrolling: {F['scrolled']}")
if page == "one-book.html":
    chk(F["before"]["current"] != F["scrolled"]["current"], f"the scroll should switch the current panel, stayed {F['scrolled']['current']}")
chk(not F["closed"]["visible"] and F["closed"]["folded"], f"clicking {L}'s arrow again should fold it: {F['closed']}")
chk(F["closed"]["expanded"] == "false", f"{L}'s arrow should say aria-expanded=false once folded: {F['closed']}")
chk("ownClosed" in F, "no open current panel with an arrow to fold")
if "ownClosed" in F:
    O = F["ownLabel"]
    chk(F["ownClosed"]["folded"] and not F["ownClosed"]["visible"], f"clicking current {O}'s arrow should fold it: {F['ownClosed']}")
    N = F["ownNudged"]
    chk(not N["sameRow"] or (N["folded"] and not N["visible"]), f"current {O}, folded by its arrow, should stay folded through a nudge of the page: {N}")
    chk("ownScrolled" in F, f"current {O} has no next row on this page to scroll onto")
    if "ownScrolled" in F:
        S = F["ownScrolled"]
        chk(S["moved"], f"scrolling onto current {O}'s next row should change the active row: {S}")
        chk(not S["folded"] and S["visible"] and S["expanded"] == "true", f"current {O}, folded by its arrow, should open again once the reader reaches another section: {S}")
if "rowNudged" in F:
    R = F["rowNudged"]
    chk(not R["sameRow"] or R["closed"], f"a row closed by its arrow should stay closed through a nudge of the page: {R}")
if not bad:
    print(f"  {page}: {L} unfolded by its arrow, stayed open"
          + (f" while {F['before']['current']} -> {F['scrolled']['current']}" if page == "one-book.html" else " through a scroll")
          + ", folded again; a row and the current panel folded by their arrows held through a nudge, and the panel opened again at the next section")
sys.exit(1 if bad else 0)
PY
  done
else
  note "chromium not on PATH — chapter fold arrows not checked"
fi

# 18. FITTING A SHORT WINDOW, on fit.html (`fit: true`, `strips: "row"`,
#     `scroll: "none"`), through `stack-test.js` under `?test=fit`, as in 14-17.
#     Statically: fit.html opts in with `data-fit="true"` and still.html, which
#     does not, carries no `data-fit` at all. At 1440x400, scrolled into chapter
#     Two: the fit level is 2 or deeper, the stack fits its budget, neither the
#     active row nor its path is a sliver while other rows are, a sliver is
#     exactly `--rheo-contents-sliver-height` tall and its hover title is its
#     `data-label`, and after the reader unfolds something by its arrow nothing
#     inside it is a sliver, and once fitted the frame loop goes idle (at
#     most 5 frames in a second at rest). At 1440x250 the stack cannot fit at any level, so
#     it scrolls: `data-fit-scroll="true"` and the scroller's `overflow-y` auto,
#     despite `scroll: "none"`; and a sliver hovered at the scroller's foot
#     shows its `data-label` in `.rheo-stack-tip`, whole in the viewport and
#     past the foot rather than clipped by it, gone again when the pointer
#     leaves; the same sliver takes keyboard focus and shows its label while
#     focused.
python3 - "$H" <<'PY' || fail=1
import os, sys
H = sys.argv[1]
bad = False
if 'data-fit="true"' not in open(os.path.join(H, "fit.html")).read():
    print('FAIL: fit.html: no data-fit="true" on the stack')
    bad = True
if "data-fit=" in open(os.path.join(H, "still.html")).read():
    print("FAIL: still.html: carries data-fit, but never asked for fit")
    bad = True
sys.exit(1 if bad else 0)
PY
if command -v chromium >/dev/null 2>&1; then
  fit_copy="$H/_fit_check.html"
  python3 - "$H/fit.html" "$fit_copy" "$(realpath stack-test.js)" <<'PY'
import sys
src, dst, js = sys.argv[1:]
s = open(src).read()
open(dst, "w").write(s.replace("<head>", f'<head><script src="file://{js}"></script>', 1))
PY
  for height in 400 250; do
    report=$(timeout 120 chromium --headless=new --disable-gpu --no-sandbox --allow-file-access-from-files \
      --window-size=1440,$height --virtual-time-budget=30000 \
      --dump-dom "file://$(realpath "$fit_copy")?test=fit" 2>/dev/null \
      | python3 -c "
import html, re, sys
m = re.search(r'<pre id=\"REPORT\">(.*?)</pre>', sys.stdin.read(), re.S)
print(html.unescape(m.group(1)) if m else '')
")
    if [ -z "$report" ]; then
      note "fit.html at 1440x$height: stack-test.js wrote no fit report"
      continue
    fi
    python3 - "$height" "$report" <<'PY' || fail=1
import json, sys
height, raw = int(sys.argv[1]), sys.argv[2]
r = json.loads(raw)
bad = False
def chk(ok, msg):
    global bad
    if not ok:
        print(f"FAIL: fit.html at 1440x{height}: " + msg)
        bad = True
if "error" in r:
    chk(False, "stack-test.js threw: " + r["error"])
    sys.exit(1)
for u in r.get("unsettled", []):
    chk(False, f"the stack never came to rest after {u['at']}: {u}")
S = r["fit"]["settled"]
if height == 250:
    chk(S["fitScroll"], f"a stack that cannot fit should fall back to scrolling: {S}")
    chk(S["overflowY"] == "auto", f"the fallback scroller's overflow-y is {S['overflowY']}, not auto")
    F = r["fit"].get("foot")
    chk(F is not None, "no sliver to hover at the scroller's foot")
    if F is not None:
        chk(F["shown"] and F["tipKind"] == "row" and F["tipRow"] == F["label"], f"the hovered sliver's label is not its row, number and label, as its data-label: {F}")
        chk(F["afterVisibility"] == "hidden", f"the clipped ::after label is still visible under the script: {F}")
        chk(F["pastFoot"] is not None and F["pastFoot"] > 0, f"the label does not overflow the scroller's foot: {F}")
        chk(F["inViewport"] and F["overSliver"], f"the label is not whole in the viewport over its sliver: {F}")
        chk(F["hiddenAfterLeave"] is True, f"the label stayed after the pointer left the stack: {F}")
        chk(F["focusTaken"] is True, f"the sliver's link did not take keyboard focus: {F}")
        chk(F["focusTipShown"] is True and F["focusTipText"] == F["label"], f"the focused sliver does not show its label: {F}")
        chk(F["focusTipHiddenAfterBlur"] is True, f"the label stayed after focus left the sliver: {F}")
    if not bad:
        print(f"  fit.html at 1440x250: no level fits ({S['scrollHeight']}px > {S['budget']}px), so the stack scrolls despite scroll: \"none\"; a sliver at its foot shows its label {F['pastFoot']}px past it")
    sys.exit(1 if bad else 0)
chk(S["fitLevel"] is not None and S["fitLevel"] >= 2, f"fit level {S['fitLevel']}, expected 2 or deeper")
chk(not S["fitScroll"], f"the stack should fit without scrolling: {S}")
chk(S["scrollHeight"] <= S["budget"], f"scrollHeight {S['scrollHeight']} over the budget {S['budget']}")
chk(S["active"] is not None and not S["activeSliver"], f"the active row {S['active']} is a sliver, or there is none")
chk(S["pathSlivers"] == [], f"rows on the active path are slivers: {S['pathSlivers']}")
chk(len(S["slivers"]) > 0, "no row is a sliver")
chk(S["sliverLabel"] and S["sliverAfter"] and S["sliverLabel"] in S["sliverAfter"], f"a sliver's hover title {S['sliverAfter']!r} is not its data-label {S['sliverLabel']!r}")
chk(S["sliverHeight"] is not None and abs(S["sliverHeight"] - 4) <= 0.5, f"a sliver is {S['sliverHeight']}px tall, not 4px")
chk(all(x["linked"] for x in S["strips"]), f"a click on a strip does not land on its title link: {[x for x in S['strips'] if not x['linked']]}")
chk(r["fit"]["idleFrames"] <= 5, f"the frame loop kept running at rest: {r['fit']['idleFrames']} frames in 1s")
U = r["fit"].get("unfolded")
chk(U is not None, "nothing left to unfold by its arrow")
if U is not None:
    chk(U["rows"] > 0, f"unfolded {U['kind']} {U['label']} holds no rows")
    chk(U["slivers"] == [], f"rows inside the unfolded {U['kind']} {U['label']} are slivers: {U['slivers']}")
if not bad:
    print(f"  fit.html at 1440x400: fit level {S['fitLevel']}, {S['scrollHeight']}px in {S['budget']}px, {len(S['slivers'])} slivers off the active path, {len(S['strips'])} strips linked, hover title shown, loop idle at rest ({r['fit']['idleFrames']} frames in 1s), {U['kind']} {U['label']} unfolded whole")
sys.exit(1 if bad else 0)
PY
  done
  rm -f "$fit_copy"
else
  note "chromium not on PATH — fit not checked"
fi

if [ "$fail" -eq 0 ]; then echo "demo/rheo OK"; else echo "demo/rheo FAILED"; exit 1; fi
