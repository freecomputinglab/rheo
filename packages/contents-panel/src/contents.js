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

  // ONE WIRING PER STACK, HOWEVER OFTEN `setup` RUNS. Under `rheo watch` a
  // rebuild morphs the page in place and then calls every hook on
  // `__rheoRehydrate`, which reruns `start`. The morph keeps the stack's
  // element where it can, so the listeners bound to it survive, and it reverts
  // every class and attribute this script wrote to the build output. So each
  // stack's listeners, observer and frame loop hang off one AbortController,
  // aborted before the stack is wired again; and what the reader chose, which
  // the morph cannot keep, is kept here. A stack the morph replaced outright is
  // released on the next `start`, so its window listeners die with it.
  //
  // `ready`: the stack has drawn a frame, so its transitions are on.
  // `user`: the reader's own fold choice, null until they make one.
  const wired = new Map();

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
    const prior = wired.get(aside);
    if (prior) prior.controller.abort();
    const controller = new AbortController();
    const { signal } = controller;
    const record = { controller, ready: prior ? prior.ready : false, user: prior ? prior.user : null };
    wired.set(aside, record);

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

    // WHERE A JUMP LEAVES A HEADING, as a viewport offset: a row's smooth
    // scroll puts it 20px under the header, and a plain fragment link puts it
    // at the root's `scroll-padding-top`. A page with a fixed bar of its own
    // sets that padding to clear the bar. MEASURED on bower's phone topbar:
    // the padding is 56px, and the reading line, 50px under a header offset of
    // zero, sat ABOVE a heading just jumped to, so the panel before it stayed
    // current. The lower of the two is where a jump lands; the reading line
    // sits 30px under it. Cached, and recomputed on resize, since a media
    // query can change the padding.
    let padPx = null;
    const scrollPad = () => {
      if (padPx !== null) return padPx;
      const v = parseFloat(getComputedStyle(document.documentElement).scrollPaddingTop);
      return (padPx = Number.isFinite(v) ? v : 0);
    };
    const landing = () => Math.max(offsetBottom() + 20, scrollPad());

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
    // Nothing here switches a stack that is not live.
    const live = aside.dataset.live === "true";
    const compress = aside.dataset.compress !== undefined ? parseInt(aside.dataset.compress, 10) : null;
    // Every panel, hat and body paired by index. A live stack switches them;
    // any stack opens a folded one on a tap below the breakpoint.
    const allPanels = [];
    {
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
        allPanels.push({
          hat,
          body,
          link,
          toggle: hat && hat.querySelector(":scope > .rheo-panel-toggle"),
          // Whether the build drew the hat as a strip, for a static stack to
          // fold it back to after the reader opens and closes it.
          strip: hat !== null && hat.classList.contains("rheo-panel-strip"),
          sections,
          startEl: target || (sections.length > 0 ? sections[0].el : null),
          forced: forced === "true" ? true : forced === "false" ? false : null,
          // The reader's fold, from the hat's arrow: true, false, or null
          // until they choose. It outranks `forced` and the current index, as
          // a row's `manual` does: an open until the page is left, a close
          // until the reader reaches another section (`releaseCloses`).
          manual: null,
          // Whether the build drew it open, for a static stack to go back to.
          builtOpen: (body || hat) !== null && !(body || hat).classList.contains("rheo-panel-folded"),
        });
      }
    }
    const stackPanels = live ? allPanels : [];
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
        const open = p.manual !== null ? p.manual : p.forced !== null ? p.forced : i === cur;
        for (const el of [p.hat, p.body]) {
          if (!el) continue;
          el.dataset.state = state;
          el.classList.toggle("rheo-panel-folded", !open);
        }
        if (p.toggle) p.toggle.setAttribute("aria-expanded", open ? "true" : "false");
        if (!p.hat) return;
        const x = places[i];
        // A panel the reader opened is never a strip: it has its rows to head.
        p.hat.classList.toggle("rheo-panel-strip", x.strip && p.manual !== true);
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
      toTop.addEventListener(
        "click",
        (e) => {
          e.preventDefault();
          window.scrollTo({ top: 0, behavior: "smooth" });
        },
        { signal },
      );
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
    // overrides both: an open until the page is left, a close only until the
    // active row changes, so a row folded out of the way stays folded while
    // the reader reads on, and opens again once they reach another section. Nothing is stored: a static site resets with
    // each page, which is the "until they leave" behaviour.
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

    // A FOLD LASTS UNTIL THE READER REACHES ANOTHER SECTION. A row or panel
    // the reader closed by its arrow goes back to what the reading position
    // asks for once the active row changes (or a live stack switches panels);
    // one they opened stays open. `update` calls this where it notices the
    // change, before it opens the new path.
    //
    // Not on any page scroll, which 0.2.2 first shipped: a row folded out of
    // the way came back on the next wheel tick, and a fold in the page's flow
    // undid itself, because the browser's scroll anchoring shifted `scrollY`
    // to absorb the fold and the loop read that as the reader scrolling. A
    // shift of a few pixels does not move the active row; reaching a section
    // does.
    function releaseCloses(now, switching) {
      for (const f of folds.values()) if (f.manual === false) f.manual = null;
      const closed = allPanels.filter((p) => p.manual === false);
      if (closed.length === 0) return;
      for (const p of closed) p.manual = null;
      // A switch about to happen redraws every panel itself.
      if (switching) return;
      if (live && currentPanel >= 0) return switchTo(currentPanel, now);
      for (const p of closed) {
        for (const el of [p.hat, p.body]) if (el) el.classList.toggle("rheo-panel-folded", !p.builtOpen);
        if (p.hat) p.hat.classList.toggle("rheo-panel-strip", !p.builtOpen && p.strip);
        if (p.toggle) p.toggle.setAttribute("aria-expanded", p.builtOpen ? "true" : "false");
      }
      changedAt = now;
    }

    // ---- Fitting a short window -------------------------------------------
    //
    // `stack(fit: true)` (`data-fit="true"`): when the window is too short
    // for the whole stack, its INACTIVE parts collapse to slivers, a level at
    // a time from the top down, and the pass stops at the first level that
    // fits. Fit level 1 is the panel hats, which `contents.css` turns to bar
    // strips off `data-fit-level`; level k+1 also slivers every inactive row
    // at `data-level="k"`. An inactive row is off the active path, not the
    // active row, and not in or under anything the reader unfolded by hand.
    // When even the deepest level does not fit, the stack scrolls within the
    // budget instead (`data-fit-scroll`), whatever `scroll:` said.
    //
    // Run when the frame loop settles and on resize, so it measures rows at
    // rest. Nothing in the topbar or while the stack is folded to its bar.
    const fitting = aside.dataset.fit === "true";
    if (fitting) {
      // A sliver shows its title on hover, from `data-label`.
      for (const link of scroller.querySelectorAll(".rheo-contents-link")) {
        const text = (sel) => {
          const el = link.querySelector(sel);
          return el ? el.textContent.trim() : "";
        };
        link.dataset.label = [text(".rheo-contents-num"), text(".rheo-contents-label")].filter((t) => t).join(" ");
      }
    }
    const fitRows = [...(fitting ? scroller.querySelectorAll(".rheo-contents-item") : [])].map((li) => ({
      li,
      level: parseInt(li.dataset.level, 10) || 1,
      link: li.querySelector(":scope > .rheo-contents-link"),
      body: li.closest(".rheo-panel-body"),
    }));
    const deepestLevel = fitRows.reduce((m, r) => Math.max(m, r.level), 0);
    const bodyPanel = new Map(allPanels.filter((p) => p.body).map((p) => [p.body, p]));
    // `--rheo-stack-bottom` in pixels, by a hidden probe as tall as it.
    function stackBottom() {
      const probe = document.createElement("div");
      probe.style.cssText = "position:absolute;visibility:hidden;height:var(--rheo-stack-bottom);";
      aside.appendChild(probe);
      const px = probe.offsetHeight;
      probe.remove();
      return px;
    }
    // Whether the reader's own unfold covers this row: a row opened by its
    // arrow, anything inside one, or anything in a chapter opened by its hat.
    function unfolded(r) {
      for (let li = r.li; li; li = li.parentElement.closest(".rheo-contents-item")) {
        const f = folds.get(li);
        if (f && f.manual === true) return true;
      }
      const p = r.body && bodyPanel.get(r.body);
      return p !== undefined && p.manual === true;
    }
    const inactive = (r) =>
      !path.has(r.li) && !(r.link && r.link.classList.contains("active")) && !unfolded(r);
    // Writes fit level `n`.
    function sliverAt(n) {
      for (const r of fitRows) r.li.classList.toggle("rheo-contents-sliver", n > 0 && r.level < n && inactive(r));
    }
    // Everything a pass writes, to tell whether it ended where it started:
    // each pass climbs from level 0, so the steps in between are no change.
    // The budget only counts under the fallback, and in whole pixels.
    const fitState = () =>
      [
        aside.dataset.fitLevel,
        aside.dataset.fitScroll,
        aside.dataset.fitScroll === "true" ? Math.round(parseFloat(aside.style.getPropertyValue("--rheo-fit-budget"))) : "",
        fitRows.map((r) => (r.li.classList.contains("rheo-contents-sliver") ? "1" : "0")).join(""),
      ].join("|");
    // What a pass reads and writes, as a value: the level, the scroll fallback
    // and its budget, and which rows are slivers.
    const readFit = () => ({
      level: aside.dataset.fitLevel,
      scroll: aside.dataset.fitScroll,
      budget: aside.style.getPropertyValue("--rheo-fit-budget"),
      slivers: fitRows.map((r) => r.li.classList.contains("rheo-contents-sliver")),
    });
    function writeFit(f) {
      if (f.level === undefined) delete aside.dataset.fitLevel;
      else aside.dataset.fitLevel = f.level;
      if (f.scroll === undefined) delete aside.dataset.fitScroll;
      else aside.dataset.fitScroll = f.scroll;
      if (f.budget) aside.style.setProperty("--rheo-fit-budget", f.budget);
      else aside.style.removeProperty("--rheo-fit-budget");
      fitRows.forEach((r, i) => r.li.classList.toggle("rheo-contents-sliver", f.slivers[i]));
    }
    // A REFIT ANIMATES. The pass measures with transitions off, so on its own
    // it would leave nothing to animate from. Where a stack already fitted
    // moves to another level, the pass puts the old one back and lays it out
    // while transitions are still off, then writes the new one with
    // `rheo-stack-refitting` on: the strips and rows ease from the heights
    // they had to the ones they take, for one fold time. Not the first fit,
    // nor one that clears the stack for the topbar or the fold to its bar,
    // which animates on its own.
    let refitTimer = 0;
    signal.addEventListener("abort", () => clearTimeout(refitTimer));
    // A refit is over after one fold time, by the clock rather than the
    // browser's animation timeline: any of its transitions still running then
    // (one whose timeline stalled, as under headless virtual time) is finished,
    // so the frame loop, which waits on running animations, can go idle.
    function endRefit() {
      for (const a of scroller.getAnimations({ subtree: true })) {
        const el = a.effect && a.effect.target;
        if (a.playState === "running" && el instanceof Element && el.matches(".rheo-panel-strip, .rheo-contents-link")) a.finish();
      }
      aside.classList.remove("rheo-stack-refitting");
    }
    // Returns whether the fit level, the scroll fallback or a sliver changed.
    function fit() {
      if (!fitting) return false;
      const before = fitState();
      const was = readFit();
      const clear =
        (narrow !== null && narrow.matches) || aside.classList.contains("rheo-stack-folded");
      aside.classList.add("rheo-stack-measuring");
      delete aside.dataset.fitScroll;
      aside.style.removeProperty("--rheo-fit-budget");
      if (clear) {
        delete aside.dataset.fitLevel;
        sliverAt(0);
      } else {
        const budget = window.innerHeight - scroller.getBoundingClientRect().top - stackBottom();
        let n = 0;
        for (;;) {
          aside.dataset.fitLevel = String(n);
          sliverAt(n);
          if (scroller.scrollHeight <= budget || n >= 1 + deepestLevel) break;
          n += 1;
        }
        if (scroller.scrollHeight > budget) {
          aside.dataset.fitScroll = "true";
          aside.style.setProperty("--rheo-fit-budget", `${budget}px`);
        }
      }
      const changed = fitState() !== before;
      const animate =
        changed &&
        !clear &&
        was.level !== undefined &&
        aside.classList.contains("rheo-stack-ready") &&
        !reduceMotion();
      if (animate) {
        const now = readFit();
        writeFit(was);
        void scroller.offsetHeight;
        aside.classList.add("rheo-stack-refitting");
        aside.classList.remove("rheo-stack-measuring");
        writeFit(now);
        clearTimeout(refitTimer);
        refitTimer = setTimeout(endRefit, foldTime() + 50);
        // The frame loop runs compensation through the transition.
        changedAt = performance.now();
      } else {
        // Laid out at the final state before transitions come back, so none
        // starts from a level that was only tried.
        void scroller.offsetHeight;
        aside.classList.remove("rheo-stack-measuring");
      }
      return changed;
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
      }, { passive: true, signal });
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
      // pushed the trigger line a header's height too far down the page. It
      // sits 30px under where a jump lands a heading (`landing`), so a
      // section just jumped to is the one being read.
      const atBottom = scrollY + window.innerHeight >= docHeight - 5;
      const pos = atBottom ? docHeight - 1 : scrollY + landing() + 30 - head;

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
        releaseCloses(now, switching);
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
      // A row that has just become active, or joined the path, is never left
      // a sliver until the next fit: it comes back at once.
      for (const r of fitRows) if (!inactive(r)) r.li.classList.remove("rheo-contents-sliver");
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
    // A stack wired again after a morph has already drawn, so it takes its
    // transitions back at once rather than waiting a frame.
    let ready = record.ready;
    if (ready) aside.classList.add("rheo-stack-ready");
    let lastY = null;
    let dirty = true;

    function tick() {
      if (signal.aborted) return;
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
        record.ready = true;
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
      } else if (fit()) {
        // One more frame, so compensation and following see the new layout.
        requestAnimationFrame(tick);
      } else {
        running = false;
      }
    }

    function kick() {
      if (running || signal.aborted) return;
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
    }, { signal });

    // ---- A tap on a folded hat, below the breakpoint ------------------------
    //
    // On a phone the stack is a short list of hats, and a tap on one that
    // jumped straight to its page left the reader no way to see what was in
    // it first. So below the breakpoint a tap on a FOLDED panel's hat opens
    // its rows in place, as the current panel's are, and a tap on an open hat
    // follows its link as before. Only for a panel with rows to show and not
    // forced shut by `open: false`. Under a live stack the next switch folds
    // it again with the rest.
    //
    // The click stops here: it went nowhere, so a page script listening on
    // the stack for a chosen link (to fold a dropdown away, say) must not
    // take it for one.
    const narrow =
      aside.dataset.breakpoint && typeof window.matchMedia === "function"
        ? window.matchMedia(`(max-width: ${aside.dataset.breakpoint})`)
        : null;
    for (const p of allPanels) {
      if (!p.link || !p.body || p.forced === false) continue;
      if (!p.body.querySelector(".rheo-contents-link")) continue;
      p.link.addEventListener("click", (e) => {
        if (!narrow || !narrow.matches || !p.body.classList.contains("rheo-panel-folded")) return;
        e.preventDefault();
        e.stopPropagation();
        for (const el of [p.hat, p.body]) el.classList.remove("rheo-panel-folded");
        // A strip has no room for the open hat's title row; an open panel is
        // never one.
        p.hat.classList.remove("rheo-panel-strip");
        // The reader opened it, so a live stack's next switch leaves it open
        // and the arrow agrees.
        p.manual = true;
        if (p.toggle) p.toggle.setAttribute("aria-expanded", "true");
        changedAt = performance.now();
        kick();
      }, { signal });
    }

    // ---- The hat's fold arrow ----------------------------------------------
    //
    // Every panel with rows has one, live stack or not, at any width. A click
    // flips the panel and records the reader's choice in `p.manual`, which
    // `switchTo` honours, so a chapter opened by hand stays open while the
    // reader scrolls through another. A chapter closed by hand stays closed
    // only until the reader reaches another section. Closing puts the hat back as a strip
    // only where the stack would draw one: where the current switch places it
    // on a live stack, where the build drew it on a static one.
    allPanels.forEach((p, i) => {
      if (!p.toggle) return;
      p.toggle.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        const open = p.hat.classList.contains("rheo-panel-folded");
        p.manual = open;
        for (const el of [p.hat, p.body]) if (el) el.classList.toggle("rheo-panel-folded", !open);
        const strip =
          live && currentPanel >= 0
            ? placesFor(stackPanels.map((q) => q.hat !== null), currentPanel, compress)[i].strip
            : p.strip;
        p.hat.classList.toggle("rheo-panel-strip", !open && strip);
        p.toggle.setAttribute("aria-expanded", open ? "true" : "false");
        changedAt = performance.now();
        kick();
      }, { signal });
    });

    function scrollTo(el) {
      window.scrollTo({
        top: el.getBoundingClientRect().top + window.scrollY - landing(),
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
      }, { signal });
    }

    // ---- Hover labels that overflow the stack ------------------------------
    //
    // A strip and a sliver show their title on hover and focus, which
    // `contents.css` draws as the element's `::after`. That overlay is inside
    // the scroller, so wherever the scroller clips (`overflow-y: auto`), a
    // label on a strip or sliver near its foot is cut off: on a short window,
    // where the stack has collapsed to strips and slivers, the ones at the
    // bottom showed no title at all. So the script carries the label instead,
    // as ONE element on the stack, outside the scroller: `position: fixed`,
    // placed over the hovered element in viewport coordinates, and hung UP
    // from the element's foot rather than down from its top when down would
    // leave the viewport.
    //
    // CSS STILL DECIDES WHICH ELEMENTS CARRY A LABEL. Which hats are strips,
    // whether a row strip shows a label at this fit level, which rows are
    // slivers: all of that stays in `contents.css`, which marks the `::after`
    // of each element with a label `--rheo-stack-tip: on`. The script reads
    // that, and draws for the element its pointer is over or focus is in.
    // With the script running (`rheo-stack-tips`) the `::after` is invisible.
    {
      const TIPPED = ".rheo-panel-strip, .rheo-contents-sliver > .rheo-contents-link";
      for (const old of aside.querySelectorAll(":scope > .rheo-stack-tip")) old.remove();
      const tip = document.createElement("div");
      tip.className = "rheo-stack-tip";
      tip.hidden = true;
      tip.setAttribute("aria-hidden", "true");
      aside.appendChild(tip);
      aside.classList.add("rheo-stack-tips");
      signal.addEventListener("abort", () => {
        tip.remove();
        aside.classList.remove("rheo-stack-tips");
      });

      let hovered = null;
      let focused = null;
      let queued = false;
      const shows = (el) =>
        el !== null &&
        el.isConnected &&
        el.matches(TIPPED) &&
        getComputedStyle(el, "::after").getPropertyValue("--rheo-stack-tip").trim() === "on";
      function place() {
        queued = false;
        const el = [hovered, focused].find(shows);
        if (!el) {
          tip.hidden = true;
          return;
        }
        // A sliver's label is its row, number and label cloned from the
        // hidden link; a strip's is its title. See `contents.css`, "THE
        // LABEL IS WHAT THE ELEMENT WOULD BE".
        const row = el.matches(".rheo-contents-link");
        const parts = row ? [...(el.querySelector(":scope > a")?.children ?? [])] : [];
        tip.dataset.kind = row ? "row" : "strip";
        tip.toggleAttribute("data-passed", row && el.classList.contains("passed"));
        if (parts.length > 0) tip.replaceChildren(...parts.map((p) => p.cloneNode(true)));
        else tip.textContent = el.dataset.label || "";
        // The tip hangs off the aside, not the row's `<li>`, so it takes the
        // row's number-column width explicitly.
        if (row) tip.style.setProperty("--rheo-contents-num-width", getComputedStyle(el).getPropertyValue("--rheo-contents-num-width"));
        else tip.style.removeProperty("--rheo-contents-num-width");
        tip.hidden = false;
        const r = el.getBoundingClientRect();
        const h = tip.offsetHeight;
        const top = r.top + h > window.innerHeight ? r.bottom - h : r.top;
        // A transformed ancestor would make `fixed` relative to it rather
        // than the viewport: place at its origin, measure, and correct.
        tip.style.left = "0px";
        tip.style.top = "0px";
        tip.style.width = `${r.width}px`;
        const origin = tip.getBoundingClientRect();
        tip.style.left = `${r.left - origin.left}px`;
        tip.style.top = `${top - origin.top}px`;
      }
      const update = () => {
        if (queued) return;
        queued = true;
        requestAnimationFrame(place);
      };
      const within = (e) => {
        const el = e.target instanceof Element ? e.target.closest(TIPPED) : null;
        return el !== null && scroller.contains(el) ? el : null;
      };
      scroller.addEventListener("pointerover", (e) => {
        hovered = within(e);
        update();
      }, { signal });
      scroller.addEventListener("pointerleave", () => {
        hovered = null;
        update();
      }, { signal });
      scroller.addEventListener("focusin", (e) => {
        focused = within(e);
        update();
      }, { signal });
      scroller.addEventListener("focusout", () => {
        focused = null;
        update();
      }, { signal });
      // The hovered element moves under a still pointer as either scrolls.
      scroller.addEventListener("scroll", update, { passive: true, signal });
      window.addEventListener("scroll", update, { passive: true, signal });
    }

    // ---- Folding the stack to its bar --------------------------------------
    //
    // The bar's fold button folds the whole stack down to the bar (the class
    // `rheo-stack-folded` on the aside) and back. Two things can ask for it:
    // the reader, by clicking the bar, and another script on the page, through
    // the attribute `data-autofold` on the aside. Set it to "true" to ask the
    // stack to fold (to make room below it, say) and to anything else, or
    // remove it, to take the request back. The reader's choice wins: a fold the
    // reader made is never undone by the attribute, and a stack the reader
    // opened during an automatic fold stays open until the request is
    // withdrawn, after which the stack follows the attribute again. The
    // attribute is read at setup and watched afterwards.
    const foldButton = aside.querySelector(".rheo-stack-bar-fold");
    if (foldButton) {
      // `user` is null until the reader chooses; true means folded by them.
      // Kept on the aside as `data-user-fold` and in `wired`, since a morph
      // reverts the attribute to the build output, which has none.
      const stored = aside.dataset.userFold;
      let user = stored === "true" ? true : stored === "false" ? false : record.user;
      const choose = (u) => {
        user = u;
        record.user = u;
        if (u === null) delete aside.dataset.userFold;
        else aside.dataset.userFold = String(u);
      };
      choose(user);
      let auto = aside.dataset.autofold === "true";
      const folded = () => (user !== null ? user : auto);
      // WHILE THE HEIGHT MOVES THE SCROLLER CLIPS. A `scroll: false` stack's
      // scroller is `overflow: visible`, so opening it would show every row at
      // once and only then grow the box around them. `rheo-stack-folding` clips
      // it for the length of the transition and no longer, so a strip's label
      // can still hang out of it at rest.
      let wasFolded = null;
      const settle = (e) => {
        if (e.target === scroller && e.propertyName === "height") aside.classList.remove("rheo-stack-folding");
      };
      scroller.addEventListener("transitionend", settle, { signal });
      scroller.addEventListener("transitioncancel", settle, { signal });
      function applyFolded() {
        const f = folded();
        if (wasFolded !== null && f !== wasFolded && aside.classList.contains("rheo-stack-ready") && !reduceMotion()) {
          aside.classList.add("rheo-stack-folding");
        }
        wasFolded = f;
        aside.classList.toggle("rheo-stack-folded", f);
        foldButton.setAttribute("aria-expanded", f ? "false" : "true");
        foldButton.setAttribute("aria-label", f ? "Unfold the contents" : "Fold the contents");
        // The frame loop runs compensation through the height transition.
        changedAt = performance.now();
        kick();
      }
      foldButton.addEventListener(
        "click",
        () => {
          choose(!folded());
          applyFolded();
        },
        { signal },
      );
      const watch = new MutationObserver(() => {
        auto = aside.dataset.autofold === "true";
        if (!auto && user === false) choose(null);
        applyFolded();
      });
      watch.observe(aside, { attributes: true, attributeFilter: ["data-autofold"] });
      signal.addEventListener("abort", () => watch.disconnect());
      applyFolded();
    }

    window.addEventListener("scroll", kick, { passive: true, signal });
    // `rheo-stack-refit` on the aside asks for a fit now rather than once the
    // page goes still: another script that changed what the stack fits into
    // (its `--rheo-stack-bottom`, say) sends it.
    aside.addEventListener(
      "rheo-stack-refit",
      () => {
        if (fit()) dirty = true;
        kick();
      },
      { signal },
    );
    window.addEventListener("resize", () => {
      updateVisibility();
      gapPx = null;
      padPx = null;
      settleFor = foldTime() + 50;
      seat();
      fit();
      dirty = true;
      kick();
    }, { signal });
    seat();
    // Web fonts change the reserved element's width as they load.
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => signal.aborted || seat());
    kick();
  }

  // Idempotent: any number of calls leaves one wiring per stack on the page.
  const start = () => {
    for (const [aside, { controller }] of wired) {
      if (aside.isConnected) continue;
      controller.abort();
      wired.delete(aside);
    }
    document.querySelectorAll(STACK).forEach(setup);
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start);
  } else {
    start();
  }

  // rheo's dev-server morph (`js_rehydrate` in `typst.toml`) reruns `start`
  // after patching the page. The raw global and `??=`, not an import: source
  // mode loads this file unbundled, and load order between rheo's live client
  // and this script is not something either end can assume.
  (globalThis.__rheoRehydrate ??= []).push(start);
})();
