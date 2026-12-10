// @rheo/contents-panel — scroll progress for the contents box.
//
// The MARKUP is not this script's to build. `src/lib.typ` emits the whole
// contents list at compile time, from `query(heading)`, with the hrefs and the
// matching anchor ids already in the page. So a reader with JS off still gets a
// working table of contents — every link is a real fragment link to a real
// anchor — and what this file adds on top is the part that cannot exist without
// a scroll position: which section is being read, and how far through it.
//
// Building the list here instead was the alternative and was not taken: it
// would have put the only copy of the contents behind JS, for a widget whose
// static half is useful on its own.

(function () {
  // The stack is a SIBLING of the article, not its wrapper — `lib.typ` cannot
  // put the document inside a container without breaking any template that
  // sets document metadata. So everything here is found from the stack, and
  // the section anchors are found by id from the document at large.
  //
  // ONE SETUP PER STACK, not per panel. A stack is the one placed box, and
  // everything about placement — the offset, the seat, the fade — is its;
  // each panel's rows are tracked inside its stack's setup.
  const STACK = ".rheo-stack";

  // TWO HALVES, AND EVERY STACK GETS THE FIRST. Where a stack sits — a pinned
  // box has to clear whatever covers the top of the viewport, and CSS cannot
  // measure that element — so `setTop` runs for any `.rheo-stack` carrying
  // the selectors to measure against, including a stack of bare frames with
  // no list in it. The rows, their fills and the page progress are the
  // lists', and only a panel of rows has those.
  //
  // `stack` stands where the 0.1.1 aside stood; the name `aside` is kept for
  // it below because it IS the `<aside>`.
  function setup(aside) {
    const scroller = aside.querySelector(".rheo-stack-scroll");
    if (!scroller) return;

    // ---- Adopting the rookery's theme -----------------------------------
    //
    // With `separator: idea`, `contents.css` maps `@rookery/core`'s `--idea-*`
    // palette onto this package's variables. Those properties are inline on
    // the `.idea-box` wrapping each idea, so where the stack is emitted INSIDE
    // one it simply inherits them and there is nothing to do.
    //
    // It is not always inside one. MEASURED: on a weeknote the aside's parent
    // is the week's own `.idea-box` and the mapping resolves to the rookery's
    // green, but on a rookery-MINTED page (`/ideas/<slug>`) the same aside is
    // a child of the page wrapper with no idea box above it, every `--idea-*`
    // lookup falls through to this package's default, and the panel came out
    // blue on a green site.
    //
    // CSS cannot inherit sideways, so the values are copied from an idea that
    // IS on the page — they are identical on all of them, being one theme —
    // onto the aside, where the existing CSS mapping picks them up. Copying
    // the variables rather than the resolved colours keeps the mapping in the
    // stylesheet, where it can be overridden.
    if (aside.classList.contains("rheo-panel-rookery")) {
      const donor = aside.closest("[data-rookery='box']") || document.querySelector("[data-rookery='box']");
      if (donor && donor !== aside) {
        const from = getComputedStyle(donor);
        for (const name of [
          "--idea-date-color",
          "--idea-border-color",
          "--idea-link-color",
          "--idea-fold-color",
          "--idea-label-font",
          "--idea-label-size",
          "--idea-rule-width",
          "--idea-pad",
        ]) {
          const v = from.getPropertyValue(name).trim();
          if (v) aside.style.setProperty(name, v);
        }

        // Two of the hat's metrics are copied RESOLVED rather than as tokens.
        // `--idea-pad` is `0.5em`, and an `em` resolves against the font size
        // of the element that USES it — the idea's box is set larger than this
        // panel, so passing the token through drew a hat 8.8px long against
        // the idea's 12.7px. Copying the computed pixels makes the two the
        // same length whatever either is set in.
        const donorPad = from.paddingLeft;
        if (donorPad && donorPad !== "0px") aside.style.setProperty("--rheo-panel-pad", donorPad);
        const tab = donor.querySelector("[data-rookery='tab']");
        if (tab) {
          const w = getComputedStyle(tab, "::before").width;
          if (w && w !== "auto") aside.style.setProperty("--rheo-panel-hat-width", w);
        }
      }
    }

    // How far down the viewport the header currently reaches. A project with
    // its own header passes its selector as `offset-selector:`; without one
    // nothing overlaps the top of the viewport and the offset is zero.
    //
    // THE HEADER'S BOTTOM EDGE, not its height, and it is recomputed every
    // frame. MEASURED on waterline's weeknotes: the header is `position:
    // sticky; top: 0` inside a `body` with 50px of padding, so at rest its
    // height is 57px but its bottom edge is at 107px — pinning the panel to
    // the height put it 38px INSIDE the header until the reader scrolled. The
    // bottom edge is the number that is correct at both ends: 107 at rest,
    // and 57 once the header has stuck, which is exactly the travel the panel
    // should follow.
    //
    // Clamped at zero so a header that is NOT sticky, and has scrolled away,
    // reads as covering nothing rather than as a negative offset.
    const offsetSelector = aside.dataset.offsetSelector || null;
    const offsetBottom = () => {
      const el = offsetSelector ? document.querySelector(offsetSelector) : null;
      return el ? Math.max(0, el.getBoundingClientRect().bottom) : 0;
    };

    // What the panel lines up with before the reader has scrolled — see
    // `align-selector:`. Its viewport position falls as the page scrolls, so
    // taking the LOWER of it and the header offset reproduces exactly what
    // `position: sticky` would do: level with that element at rest, then
    // pinned under the header once it has scrolled past.
    const alignSelector = aside.dataset.alignSelector || null;
    const alignTop = () => {
      const el = alignSelector ? document.querySelector(alignSelector) : null;
      if (!el) return null;
      // The target's MIDDLE, not its top. The panel's own hat is centred on
      // the box's top edge — which is what `top` positions — so aligning to
      // the target's top edge left the two hats out by half the target's
      // height. MEASURED against a weeknote: the idea's hat spans 131..150
      // and the panel's sat at 131, about 9px high. The middle is the line
      // the two hats read as sharing.
      const r = el.getBoundingClientRect();
      return r.top + r.height / 2;
    };

    // `--rheo-panel-top-gap` is a CSS length, and only CSS can resolve
    // `rem`/`em` reliably — so it is resolved by measuring a throwaway element
    // of that height, in the panel's own context, rather than by guessing at a
    // root font size. Cached, and recomputed on resize, since it cannot change
    // otherwise.
    let gapPx = null;
    const topGap = () => {
      if (gapPx !== null) return gapPx;
      const token = getComputedStyle(aside).getPropertyValue("--rheo-panel-top-gap").trim();
      if (!token) return (gapPx = 0);
      const probe = document.createElement("div");
      probe.style.cssText = `position:absolute;visibility:hidden;width:0;height:${token}`;
      aside.appendChild(probe);
      gapPx = probe.getBoundingClientRect().height || 0;
      probe.remove();
      return gapPx;
    };

    // THE PANEL, OR SOMETHING AROUND IT, IS WHAT IS PINNED. Usually the aside
    // itself is the `position: fixed` element and this walk stops at once. It
    // is not always: a project with TWO panels in one column cannot pin both —
    // there is one `--rheo-panel-top` for the page — so it pins the column and
    // stacks the panels inside it as ordinary blocks. MEASURED on waterline's
    // weeknotes index, which does exactly that: testing the aside's own
    // position read `static`, `setTop` returned, and the column fell back to
    // the stylesheet's pre-script guess for its offset.
    //
    // What the guard is really for is the NARROW layout, where the panel is in
    // the flow and `top` does nothing — and in that layout nothing above it is
    // fixed either, so asking about ancestors answers the same question
    // correctly in both cases.
    const pinned = () => {
      for (let el = aside; el && el !== document.body; el = el.parentElement) {
        if (getComputedStyle(el).position === "fixed") return true;
      }
      return false;
    };

    // Whether the box has PINNED — its top at the offset it holds for the rest
    // of the page, not still travelling up with it — which is when the stylesheet
    // fades the page out beneath it, as the reference does. Without a header or
    // a target to measure, the box is pinned from the first pixel of scroll.
    //
    // ONLY FOR AN ASIDE THAT IS ITSELF THE FIXED ELEMENT. A `wrap:`ped aside, or
    // one dropped into the flow, is somebody else's to place, and a fade drawn
    // below it would paint over whatever that container puts there. `pinned()`
    // above also answers yes for an aside inside a fixed ancestor, so the test
    // is the aside's own position. `rheo-panel-pinned` is what gives the
    // stylesheet a fade to draw at all; `rheo-panel-stuck` is what shows it.
    const isFixed = () =>
      !aside.hasAttribute("data-rheo-panel-wrapped") && getComputedStyle(aside).position === "fixed";
    let fades = false;
    const setStuck = (on) => {
      aside.classList.toggle("rheo-panel-stuck", on && fades);
    };

    // Publish it for the stylesheet, ON THE STACK — not on `body`, where two
    // placed stacks on one page would fight over the one value. An inline
    // style, so it beats any rule.
    function setTop() {
      fades = isFixed();
      aside.classList.toggle("rheo-panel-pinned", fades);
      if (!pinned()) return setStuck(false);
      if (!offsetSelector && !alignSelector) return setStuck(window.scrollY > 0);
      // Both offsets below are MEASURED from the live layout rather than
      // modelled, against the stack's FIRST hat, so they stay right whatever
      // the hat is sized or styled as.
      const asideTop = aside.getBoundingClientRect().top;
      // The first FULL hat: a strip has no title to line up.
      const header = scroller.querySelector(".rheo-panel-header:not(.rheo-panel-strip)");
      const title = header && header.querySelector(".rheo-panel-title");
      // How far the hat overhangs the top of the box.
      const overhang = header ? asideTop - header.getBoundingClientRect().top : 0;
      // Where the title's middle sits relative to that same edge.
      const titleRect = title ? title.getBoundingClientRect() : null;
      const titleMid = titleRect ? titleRect.top + titleRect.height / 2 - asideTop : 0;

      // Pinned: the HAT clears the header, not the box's edge, and clears it
      // by `--rheo-panel-top-gap` rather than sitting flush against it.
      const pinnedAt = offsetBottom() + overhang + topGap();
      let v = pinnedAt;
      const a = alignTop();
      // At rest: the title's middle sits on the target's middle.
      if (a !== null) v = Math.max(v, a - titleMid);
      aside.style.setProperty("--rheo-panel-top", v + "px");
      setStuck(v <= pinnedAt + 0.5);
    }

    // ---- Seating the box beside its column ------------------------------
    //
    // `reserve:` pads an element on the panel's side, and that padding is the
    // box's room. The box is `fixed`, so CSS alone can only anchor it to the
    // viewport's edge — a wide dead gutter away from a centred column. Here the
    // reserved element's CONTENT edge on the panel's side is measured and the
    // box is put one `--rheo-panel-gap` beyond it (mirrored for `side: left`),
    // so it ends flush with the element's outer edge and, where that element
    // centres itself, text and box read as one centred group.
    //
    // The result goes in `--rheo-panel-x`, which `.rheo-panel-seated` reads.
    // Before this runs, with no `reserve:`, and wherever the aside is not
    // `position: fixed` (a phone, a window, a `wrap:`), none of that is set and
    // the stylesheet's viewport-edge rule stands.
    const reserveSelector = aside.dataset.reserveSelector || null;
    const onLeft = aside.classList.contains("rheo-panel-side-left");

    // A CSS length as pixels, resolved in the panel's own context. Uncached:
    // it is read on resize only.
    const lengthPx = (token) => {
      const probe = document.createElement("div");
      probe.style.cssText = `position:absolute;visibility:hidden;height:0;width:${token}`;
      aside.appendChild(probe);
      const w = probe.getBoundingClientRect().width || 0;
      probe.remove();
      return w;
    };

    function seat() {
      aside.classList.remove("rheo-panel-seated");
      aside.style.removeProperty("--rheo-panel-x");
      const el = reserveSelector ? document.querySelector(reserveSelector) : null;
      const placed = getComputedStyle(aside);
      if (!el || !isFixed()) return;

      // A project that sets the edge offset itself keeps it: seating sets the
      // OTHER edge (`left` for a right-hand box), which would silently beat a
      // rule that sets only `right`. The stylesheet's own offset is what the
      // computed one equals when nothing overrides it.
      const edge = lengthPx(onLeft ? "var(--rheo-panel-left)" : "var(--rheo-panel-right)");
      if (Math.abs(parseFloat(onLeft ? placed.left : placed.right) - edge) > 0.5) return;

      const r = el.getBoundingClientRect();
      const c = getComputedStyle(el);
      const gap = lengthPx("var(--rheo-panel-gap)");
      const width = aside.getBoundingClientRect().width;
      const x = onLeft
        ? Math.max(r.left + parseFloat(c.borderLeftWidth) + parseFloat(c.paddingLeft) - gap - width, edge)
        : Math.min(
            r.right - parseFloat(c.borderRightWidth) - parseFloat(c.paddingRight) + gap,
            document.documentElement.clientWidth - edge - width,
          );
      aside.style.setProperty("--rheo-panel-x", x + "px");
      aside.classList.add("rheo-panel-seated");
    }

    // ---- The panels' rows ------------------------------------------------
    //
    // Each panel's rows are tracked on their own: which of ITS sections is
    // being read, and how far through it. A panel is its body's `data-panel`
    // index — the markup is flat, so there is no element per panel to search
    // inside, and the rows sit in the body. Only rows whose target is on THIS
    // page take part, so a panel of another page's sections, whose links all
    // lead elsewhere (`other.html#x`), has nothing to track and is left as
    // markup. That is what keeps a read or unread panel static: only the
    // current page's panel has targets here.
    //
    // A LIVE stack (`stack(live: true)`) is the exception: a whole book on one
    // page, so every panel's rows target this page, and only the CURRENT
    // panel's take part — see "Live panels" below.
    const panels = [];
    const bodySections = new Map();
    for (const body of aside.querySelectorAll(".rheo-panel-body")) {
      const sections = [];
      // The row is the `.rheo-contents-link` span around the `<a>`: state and
      // progress live on it, and the `.rheo-contents-item` holds the nesting.
      // A link whose anchor is missing is dropped rather than left to throw on
      // every frame.
      for (const anchor of body.querySelectorAll(".rheo-contents-link > a")) {
        const href = anchor.getAttribute("href") || "";
        const el = href.startsWith("#") ? document.getElementById(href.slice(1)) : null;
        if (el) {
          const item = anchor.closest(".rheo-contents-item");
          sections.push({
            anchor,
            link: anchor.parentElement,
            item,
            el,
            level: parseInt(item && item.dataset.level, 10) || 1,
          });
        }
      }
      bodySections.set(body, sections);
      if (sections.length > 0) panels.push(sections);
    }
    const tracked = panels.flat();

    // ---- Live panels -------------------------------------------------------
    //
    // Under `data-live="true"` the current panel is the script's to decide:
    // the one whose part of the page holds the reading position. A panel's
    // part starts at the element its hat's `href` points at when that is a
    // same-page `#id`, else at its first row's target, and runs to the next
    // panel's start. A panel with neither has no part and is never current.
    // Nothing here runs for a stack that is not live.
    const live = aside.dataset.live === "true";
    const compress = aside.dataset.compress !== undefined ? parseInt(aside.dataset.compress, 10) : null;
    const stackPanels = [];
    if (live) {
      const byIndex = new Map();
      for (const el of scroller.querySelectorAll(":scope > [data-panel]")) {
        const i = parseInt(el.dataset.panel, 10);
        if (!byIndex.has(i)) byIndex.set(i, { hat: null, body: null });
        const p = byIndex.get(i);
        if (el.classList.contains("rheo-panel-header")) p.hat = el;
        else if (el.classList.contains("rheo-panel-body")) p.body = el;
      }
      for (const i of [...byIndex.keys()].sort((a, b) => a - b)) {
        const { hat, body } = byIndex.get(i);
        const sections = (body && bodySections.get(body)) || [];
        const link = hat && hat.querySelector(".rheo-panel-title a[href]");
        const href = link ? link.getAttribute("href") : "";
        const target = href.length > 1 && href.startsWith("#") ? document.getElementById(href.slice(1)) : null;
        // `open: true` or `false` the caller forced, which a switch leaves be.
        const forced = (body || hat).dataset.open;
        stackPanels.push({
          hat,
          body,
          sections,
          startEl: target || (sections.length > 0 ? sections[0].el : null),
          forced: forced === "true" ? true : forced === "false" ? false : null,
        });
      }
    }
    // The page-progress track moves to the current hat only where the caller
    // asked for one (`panel(page: true)`); otherwise a live stack draws none.
    const pageHat = live && scroller.querySelector(".rheo-contents-hat") !== null;
    // `-1` until the first update, which writes the switch whatever the build
    // said, so the markup and the reading position agree from the first frame.
    let currentPanel = -1;

    // Where each hat sits relative to the current panel. MIRRORS `stack` IN
    // `lib.typ`, which writes the same thing at build time: a hat more than
    // `compress` panels from the current one is a strip, every other hat is
    // `before` or `after` it, and the four offsets count the full hats and
    // strips before and after each hat, excluding itself. Panels with no hat
    // take no part. Change one, change both.
    function placesFor(hasHat, current, compress) {
      const xs = hasHat.map((has, i) => ({
        has,
        strip: has && compress !== null && current !== null && Math.abs(i - current) > compress,
        side: current === null || i === current ? null : i < current ? "before" : "after",
      }));
      const count = (ys, strip) => ys.filter((y) => y.has && y.strip === strip).length;
      return xs.map((x, i) => ({
        ...x,
        offsets: {
          "hats-before": count(xs.slice(0, i), false),
          "strips-before": count(xs.slice(0, i), true),
          "hats-after": count(xs.slice(i + 1), false),
          "strips-after": count(xs.slice(i + 1), true),
        },
      }));
    }

    // Each live panel's start, by the same `top()` the rows use, or `null`.
    // PANELS ARE ASSUMED TO SIT ON THE PAGE IN STACK ORDER. A start below the
    // next panel's breaks that, and such a panel is given no part rather than
    // sorted into one: a reordered book is the caller's to fix.
    function starts(top) {
      const raw = stackPanels.map((p) => (p.startEl && rendered(p.startEl) ? top(p.startEl) : null));
      return raw.map((s, i) => {
        if (s === null) return null;
        const next = raw.slice(i + 1).find((t) => t !== null);
        return next !== undefined && s > next ? null : s;
      });
    }

    const reduceMotion = () =>
      typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    // Set by a switch under reduced motion: the next follow step lands at once.
    let snapFollow = false;

    // ONE PASS writes everything a switch changes: states, folding, strips,
    // sides, sticky offsets, and the page-progress hat.
    function switchTo(cur, now) {
      const places = placesFor(stackPanels.map((p) => p.hat !== null), cur, compress);
      stackPanels.forEach((p, i) => {
        const state = i < cur ? "read" : i === cur ? "current" : "unread";
        const open = p.forced !== null ? p.forced : i === cur;
        for (const el of [p.hat, p.body]) {
          if (!el) continue;
          el.dataset.state = state;
          el.classList.toggle("rheo-panel-folded", !open);
        }
        if (!p.hat) return;
        const x = places[i];
        p.hat.classList.toggle("rheo-panel-strip", x.strip);
        p.hat.classList.toggle("rheo-panel-before", x.side === "before");
        p.hat.classList.toggle("rheo-panel-after", x.side === "after");
        for (const [k, v] of Object.entries(x.offsets)) p.hat.style.setProperty("--rheo-panel-" + k, String(v));
        if (pageHat) p.hat.classList.toggle("rheo-contents-hat", i === cur);
      });
      currentPanel = cur;
      changedAt = now;
      if (reduceMotion()) snapFollow = true;
    }

    // The jump-to-top arrow works with no script; this only smooths it.
    for (const toTop of aside.querySelectorAll(".rheo-panel-top")) {
      toTop.addEventListener("click", (e) => {
        e.preventDefault();
        window.scrollTo({ top: 0, behavior: "smooth" });
      });
    }

    // A heading a consuming package hides with CSS (`display: none`) gets no
    // row: `getClientRects()` is empty for an element with no layout boxes,
    // which is true of a hidden ancestor too, so this needs no class list of
    // its own to check against. Re-run on resize, since a media query can
    // change what is rendered.
    const rendered = (el) => el !== null && el.getClientRects().length > 0;
    function updateVisibility() {
      for (const section of tracked) {
        section.item.hidden = !rendered(section.el);
      }
    }
    updateVisibility();

    // ---- Folding ----------------------------------------------------------
    //
    // Every item with children, in every panel. Its BASE state is whatever
    // `lib.typ` wrote into the HTML for `fold:`; on top of that an item is
    // open if it is on the ACTIVE PATH (a strict ancestor of the active row —
    // the active row's own children stay closed), and a reader's toggle
    // overrides both until the page is left. Nothing is stored: a static
    // site resets with each page, which is the "until they leave" behaviour.
    //
    // A newly active path opens in the same frame; the old one closes
    // `CLOSE_DELAY` later, re-checked when the timer fires, so a reader
    // sitting on a section boundary does not make rows flap.
    const CLOSE_DELAY = 200;
    const folds = new Map();
    for (const li of scroller.querySelectorAll(".rheo-contents-item")) {
      if (!li.querySelector(":scope > .rheo-contents-kids")) continue;
      folds.set(li, { base: li.classList.contains("rheo-contents-open"), manual: null, closeAt: 0 });
    }
    let path = new Set();
    // When the last open/close class change happened: rows are animating
    // until a transition's length after it, and compensation must run on
    // every one of those frames.
    let changedAt = -Infinity;
    const foldTime = () => {
      const t = getComputedStyle(scroller).getPropertyValue("--rheo-contents-fold-time").trim();
      const v = parseFloat(t);
      return Number.isFinite(v) ? (t.endsWith("ms") ? v : v * 1000) : 250;
    };
    let settleFor = foldTime() + 50;

    const want = (li, f) => (f.manual !== null ? f.manual : f.base || path.has(li));
    function setOpen(li, open, now) {
      li.classList.toggle("rheo-contents-open", open);
      li.classList.toggle("rheo-contents-closed", !open);
      const button = li.querySelector(":scope > .rheo-contents-toggle");
      if (button) button.setAttribute("aria-expanded", open ? "true" : "false");
      changedAt = now;
    }
    function applyFold(now) {
      for (const [li, f] of folds) {
        const isOpen = li.classList.contains("rheo-contents-open");
        if (want(li, f)) {
          f.closeAt = 0;
          if (!isOpen) setOpen(li, true, now);
        } else if (isOpen && !f.closeAt) {
          f.closeAt = now + CLOSE_DELAY;
        }
      }
    }
    // Returns whether a close is still pending, which keeps the loop alive.
    function expire(now) {
      let pending = false;
      for (const [li, f] of folds) {
        if (!f.closeAt) continue;
        if (now >= f.closeAt) {
          f.closeAt = 0;
          if (!want(li, f)) setOpen(li, false, now);
        } else {
          pending = true;
        }
      }
      return pending;
    }

    // ---- The row the stack holds still ------------------------------------
    //
    // `follow:` and `focal:` are the stack's (`lib.typ`); `follow: false`
    // turns following off and keeps compensation.
    // `data-scroll="false"` (`scroll: false`) has no scroller to follow in: it is `follow: false`, with
    // no pause listeners and no `scrollTop` writes either.
    const still = aside.dataset.scroll === "false";
    const follow = !still && aside.dataset.follow !== "false";
    const focal = aside.dataset.focal !== undefined ? parseFloat(aside.dataset.focal) : 0.33;
    const EASE = 0.14;

    let activeRow = null;
    // Scrolling the stack by hand pauses following; the next change in the
    // page's own scroll position resumes it. `pointerdown` also catches a drag
    // on the scrollbar, which fires no wheel.
    let paused = false;
    for (const type of still ? [] : ["wheel", "touchstart", "touchmove", "pointerdown"]) {
      scroller.addEventListener(type, () => {
        paused = true;
      }, { passive: true });
    }

    const offOf = (row) => row.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    // A row that is drawn: not in a folded panel and not in a closed list.
    const shown = (row) =>
      row.getClientRects().length > 0 && !row.closest(".rheo-contents-closed > .rheo-contents-kids");
    // While paused, the stack holds still on what the reader is LOOKING at,
    // which is the topmost row in view, not the active row they scrolled away
    // from.
    function topmostRow() {
      const top = scroller.getBoundingClientRect().top;
      for (const row of scroller.querySelectorAll(".rheo-contents-link")) {
        if (shown(row) && row.getBoundingClientRect().top >= top) return row;
      }
      return null;
    }
    const anchorRow = () => (paused ? topmostRow() : activeRow);
    // The anchor and where it was last frame, against the scroller's own
    // position then.
    let lastAnchor = null;
    let lastOff = 0;
    let lastSt = 0;
    function measure(row) {
      lastAnchor = row;
      if (row) {
        lastOff = offOf(row);
        lastSt = scroller.scrollTop;
      }
    }

    // ---- Rows and progress ------------------------------------------------

    function update(now) {
      // The header moves as the page scrolls until it sticks, so the stack's
      // offset is re-published here rather than only at load.
      setTop();
      // A live stack switches panels by their hats' targets even with no rows.
      if (tracked.length === 0 && !live) return;

      const scrollY = window.scrollY;
      const head = offsetBottom();
      const docHeight = document.documentElement.scrollHeight;
      const top = (el) => el.getBoundingClientRect().top + scrollY - head;

      // The reading position: the point a heading must pass to count as the
      // section being read. At the foot of the page nothing further can scroll,
      // so read the last section as still in progress rather than leaving it
      // stuck part-filled.
      // `top()` has already subtracted the header, so the reading position
      // must not subtract it again — adding it here once double-counted it and
      // pushed the trigger line a header's height too far down the page.
      const atBottom = scrollY + window.innerHeight >= docHeight - 5;
      const pos = atBottom ? docHeight - 1 : scrollY + 50;

      // The page's own progress: how far the reader is through the whole
      // document, which no single section's fill reports. Set on the stack and
      // inherited; only the page's own hat (`.rheo-contents-hat`) draws it.
      const scrollable = docHeight - window.innerHeight;
      const pageProgress = scrollable > 0 ? Math.min(Math.max(scrollY / scrollable, 0), 1) : 1;
      aside.style.setProperty("--rheo-contents-page-progress", pageProgress * 100 + "%");

      // Worked out first and written after, so the new active row can be
      // measured before anything about it changes.
      const marks = [];
      let deepest = null;
      // Live: only the current panel's rows, bounded at the next panel's
      // start; every other panel's rows are cleared to plain.
      let cur = -1;
      let regionEnd = docHeight;
      let scan = panels;
      if (live) {
        const s = starts(top);
        for (let i = 0; i < s.length; i++) if (s[i] !== null && s[i] <= pos) cur = i;
        if (cur < 0) cur = s.findIndex((x) => x !== null);
        if (cur >= 0) {
          const next = s.slice(cur + 1).find((x) => x !== null);
          if (next !== undefined) regionEnd = next;
        }
        scan = cur >= 0 ? [stackPanels[cur].sections] : [];
        for (const p of stackPanels) {
          if (p === stackPanels[cur]) continue;
          for (const section of p.sections) marks.push([section, false, false, 0]);
        }
      }
      for (const sections of scan) {
        // A hidden row is not a section: it takes no part in the active-row or
        // progress tracking below, so a heading a consuming package hid does
        // not pin the reading position or count as passed.
        const visible = sections.filter((section) => !section.item.hidden);

        visible.forEach((section, i) => {
          // A section runs until the next heading at the same depth or
          // shallower. That is what keeps a top-level heading active, and
          // still filling, while its own subsections scroll past.
          let end = regionEnd;
          for (let j = i + 1; j < visible.length; j++) {
            if (visible[j].level <= section.level) {
              end = top(visible[j].el);
              break;
            }
          }
          const start = top(section.el);
          const span = Math.max(end - start, 1);
          const progress = Math.min(Math.max((pos - start) / span, 0), 1);
          const active = pos >= start && pos < end;
          marks.push([section, pos >= end, active, progress]);
          // Rows are in document order, so the last active one is the
          // deepest: an enclosing row stays active while its children pass.
          if (active) deepest = section;
        });
      }

      const row = deepest ? deepest.link : null;
      const switching = live && cur >= 0 && cur !== currentPanel;
      if (row !== activeRow || switching) {
        // MEASURED BEFORE ITS CLASS IS ADDED and its path opens, so this
        // frame's compensation already covers the shift those cause. Without
        // it the first frame of every switch jumps.
        //
        // A live panel switch is the same, but its new row usually sits in a
        // body that is folded until the switch opens it, and has no position
        // to measure: that row is measured just after the switch is written
        // and before its own classes, so compensation still covers its path
        // opening and the loop eases it onto the focal line.
        activeRow = row;
        const early = !switching || (row !== null && row.getClientRects().length > 0);
        if (!paused && early) measure(row);
        if (switching) {
          switchTo(cur, now);
          if (!paused && !early) measure(row);
        }
        path = new Set();
        for (let li = deepest && deepest.item.parentElement.closest(".rheo-contents-item"); li; li = li.parentElement.closest(".rheo-contents-item")) {
          path.add(li);
        }
      }
      for (const [section, passed, active, progress] of marks) {
        section.link.classList.toggle("passed", passed);
        section.link.classList.toggle("active", active);
        section.link.style.setProperty("--rheo-contents-progress", progress * 100 + "%");
      }
      applyFold(now);
    }

    // ---- The frame loop ---------------------------------------------------
    //
    // ONE LOOP PER STACK, doing in order: the active row, expiring pending
    // closes, compensation, following. It polls `scrollY` rather than
    // trusting `scroll` events to say the page moved (headless Chromium under
    // virtual time fires none, and polling costs nothing while running), and
    // stops when nothing is moving; scroll, resize and a toggle restart it.
    let running = false;
    let ready = false;
    let lastY = null;
    let dirty = true;

    function tick() {
      const now = performance.now();
      const y = window.scrollY;
      const scrolled = y !== lastY;
      if (scrolled) {
        if (lastY !== null) paused = false;
        lastY = y;
      }
      if (scrolled || dirty) update(now);
      dirty = false;
      const pending = expire(now);

      // COMPENSATION, EVERY FRAME. When rows above the anchor open or close,
      // the anchor moves; putting back exactly that movement — the change in
      // its offset not explained by the scroller's own scrolling — holds it
      // still through the whole animation. Measured in the spike: a 143px
      // jump without this, 14px with it, and correcting only once the
      // animation ends leaves the row drifting the whole time.
      let moved = false;
      const anchor = anchorRow();
      if (anchor !== lastAnchor) {
        measure(anchor);
      } else if (anchor && !still) {
        const st = scroller.scrollTop;
        const shift = offOf(anchor) - lastOff + (st - lastSt);
        if (Math.abs(shift) > 0.01) {
          scroller.scrollTop = st + shift;
          moved = Math.abs(scroller.scrollTop - st) > 0.01;
        }
      }

      // FOLLOWING: ease toward putting the active row on the focal line.
      // Only where the scroller has a height budget to scroll within; in the
      // flow (a phone, `wrap:`) there is none.
      const canScroll =
        scroller.scrollHeight > scroller.clientHeight + 1 && getComputedStyle(scroller).overflowY !== "visible";
      if (follow && !paused && activeRow && canScroll) {
        const err = offOf(activeRow) - scroller.clientHeight * focal;
        const st = scroller.scrollTop;
        // Eased by a fraction of the distance, snapping under half a pixel.
        // A step under one pixel is taken as a whole one: a scroller that
        // rounds `scrollTop` to whole pixels would otherwise swallow the last
        // few steps and leave the row resting several pixels off its line.
        let step = err * EASE;
        if (Math.abs(err) <= 0.5 || snapFollow) step = err;
        else if (Math.abs(step) < 1) step = Math.sign(err) * Math.min(1, Math.abs(err));
        snapFollow = false;
        if (Math.abs(step) > 0.01) scroller.scrollTop = st + step;
        // A stack already at its end cannot scroll further, which is not
        // movement: near the end of a page the row rests below the line.
        if (Math.abs(scroller.scrollTop - st) > 0.01) moved = true;
      }
      if (anchor) measure(anchor);

      if (!ready) {
        // Transitions on only after the first frame, so the path opened on
        // load, and the base state, do not animate in.
        ready = true;
        aside.classList.add("rheo-stack-ready");
      }
      // Still animating: a transition can start a frame or more after the
      // class change that caused it, and its rows move until it ends, so ask
      // the browser rather than trusting the clock alone.
      const animating =
        now < changedAt + settleFor ||
        (typeof scroller.getAnimations === "function" &&
          scroller.getAnimations({ subtree: true }).some((a) => a.playState === "running" || a.pending));
      if (scrolled || pending || moved || animating) {
        requestAnimationFrame(tick);
      } else {
        running = false;
      }
    }

    function kick() {
      if (running) return;
      running = true;
      requestAnimationFrame(tick);
    }

    // ---- Manual disclosure -----------------------------------------------
    scroller.addEventListener("click", (e) => {
      const button = e.target.closest(".rheo-contents-toggle");
      if (!button || !scroller.contains(button)) return;
      e.preventDefault();
      const li = button.closest(".rheo-contents-item");
      const f = folds.get(li);
      if (!f) return;
      // Hold what is in view right now, before the class changes.
      measure(anchorRow());
      const open = !li.classList.contains("rheo-contents-open");
      f.manual = open;
      f.closeAt = 0;
      setOpen(li, open, performance.now());
      kick();
    });

    function scrollTo(el) {
      window.scrollTo({
        top: el.getBoundingClientRect().top + window.scrollY - offsetBottom() - 20,
        behavior: "smooth",
      });
    }

    for (const { anchor: link, el } of tracked) {
      link.addEventListener("click", (e) => {
        e.preventDefault();
        scrollTo(el);
        // The fragment still belongs in the url — the smooth scroll is a
        // presentation detail and should not cost the reader a shareable link
        // to the section they are on.
        history.replaceState(null, "", link.getAttribute("href"));
      });
    }

    window.addEventListener("scroll", kick, { passive: true });
    window.addEventListener("resize", () => {
      updateVisibility();
      gapPx = null;
      settleFor = foldTime() + 50;
      seat();
      dirty = true;
      kick();
    });
    seat();
    // Web fonts change the reserved element's width as they load.
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(seat);
    kick();
  }

  const start = () => document.querySelectorAll(STACK).forEach(setup);

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start);
  } else {
    start();
  }
})();
