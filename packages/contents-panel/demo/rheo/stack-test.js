// A runtime self-test for the stack on `book-2.html` and, for a LIVE stack,
// `one-book.html` (and, under `?test=fold`, the chapter fold arrows; under
// `?test=fit`, `fit.html`'s short-window fit), injected by `check.sh` as the FIRST script in `<head>` of
// a copy of that page, so it runs before `contents.js`. It scrolls the page in
// steps and writes what the stack did into `<pre id="REPORT">` as JSON, which
// `check.sh` reads back through `chromium --dump-dom` and asserts on.
//
// The current panel is RE-QUERIED on every snapshot rather than found once:
// on a live stack it changes as the page scrolls.
//
// Two things about headless Chromium under `--virtual-time-budget` shape this
// (measured in `docs/spikes/contents-stack/`): it runs only one animation
// frame, so `requestAnimationFrame` is shimmed with a 16ms timer here, before
// the package's loop asks for one; and it fires no `scroll` event for a
// `scrollTo`, so each step dispatches one by hand to wake the loop, which
// then polls `scrollY` itself, as it does in a real browser.
(function () {
  const realFrame = window.requestAnimationFrame.bind(window);
  // Every frame the page asks for is counted, so `?test=fit` can tell a loop
  // that went idle from one that never stops.
  let frames = 0;
  window.requestAnimationFrame = (cb) => {
    frames += 1;
    realFrame(() => {});
    return setTimeout(() => cb(performance.now()), 16);
  };
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  async function run() {
    if (document.fonts && document.fonts.ready) await document.fonts.ready;
    await sleep(400);
    const scroller = document.querySelector(".rheo-stack .rheo-stack-scroll");
    const aside = scroller.closest(".rheo-stack");
    const currentBody = () => scroller.querySelector('.rheo-panel-body[data-state="current"]');
    const hats = [...scroller.querySelectorAll(":scope > .rheo-panel-header")];
    const focal = () => scroller.clientHeight * 0.33;
    const offOf = (el) => el.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
    const itemId = (li) => li.dataset.id;
    const activeRow = (current) => {
      const rows = current.querySelectorAll(".rheo-contents-link.active");
      return rows.length ? rows[rows.length - 1] : null;
    };
    const ancestors = (li) => {
      const out = [];
      for (let p = li.parentElement.closest(".rheo-contents-item"); p; p = p.parentElement.closest(".rheo-contents-item")) {
        out.push(p);
      }
      return out;
    };

    function snap(y) {
      const current = currentBody();
      const row = activeRow(current);
      const sr = scroller.getBoundingClientRect();
      const inner = sr.top + scroller.clientTop;
      const innerBottom = inner + scroller.clientHeight;
      return {
        y,
        active: row ? itemId(row.closest(".rheo-contents-item")) : null,
        open: [...current.querySelectorAll(".rheo-contents-item.rheo-contents-open")].map(itemId),
        off: row ? +offOf(row).toFixed(1) : null,
        focal: +focal().toFixed(1),
        scrollTop: +scroller.scrollTop.toFixed(1),
        // What the fold classes actually did to the layout: the tallest closed
        // child list, and the shortest open one, in the page's own panel.
        closedMax: Math.max(0, ...[...current.querySelectorAll(".rheo-contents-closed > .rheo-contents-kids")].map((k) => k.getBoundingClientRect().height)),
        openMin: Math.min(...[...current.querySelectorAll(".rheo-contents-open > .rheo-contents-kids")].map((k) => k.getBoundingClientRect().height)),
        closedVisible: [...current.querySelectorAll(".rheo-contents-closed > .rheo-contents-kids")].filter((k) => getComputedStyle(k).visibility !== "hidden").length,
        hats: hats.map((h) => {
          const r = h.getBoundingClientRect();
          const cs = getComputedStyle(h);
          return {
            label: h.dataset.label,
            state: h.dataset.state || null,
            strip: h.classList.contains("rheo-panel-strip"),
            top: +(r.top - inner).toFixed(1),
            bottom: +(innerBottom - r.bottom).toFixed(1),
            cssTop: parseFloat(cs.top),
            cssBottom: parseFloat(cs.bottom),
            height: +r.height.toFixed(1),
          };
        }),
      };
    }

    // Under virtual time a transition can STALL in two ways. One the browser
    // has not yet started stays pending until something makes Chromium
    // commit a frame, which nothing here reliably does: MEASURED, the last
    // open or close of a run sat at `startTime: null` for twenty seconds. One
    // that has started can stop advancing, `running` with a `currentTime`
    // that never moves; the package's loop waits on every running transition
    // before it fits, so one such transition keeps the loop spinning and the
    // stack unfitted, and an open list can be read at 0px mid-fold.
    //
    // So no measurement follows a fixed sleep alone. `settle` polls every
    // 50ms, starting by hand a transition still pending on two reads in a
    // row and finishing one whose `currentTime` did not move between them,
    // and waking the loop after either, as a real browser's frame would. The
    // stack is at rest once no transition is pending or running, the loop
    // asked for no frame, and what a measurement reads is the same on two
    // reads. A stack not at rest within 50 reads is reported as unsettled,
    // with its state, which `check.sh` fails on.
    let stalled = 0;
    let frozen = 0;
    const unsettled = [];
    const rest = () => JSON.stringify([
      aside.dataset.fitLevel ?? null,
      aside.dataset.fitScroll ?? null,
      Math.round(scrollY),
      Math.round(scroller.scrollTop),
      scroller.scrollHeight,
      [...scroller.querySelectorAll(":scope > .rheo-panel-body, .rheo-contents-kids")].map((k) => Math.round(k.getBoundingClientRect().height)),
    ]);
    async function settle(at) {
      let last = null;
      let seen = new Map();
      for (let i = 0; i < 50; i++) {
        const live = scroller.getAnimations({ subtree: true }).filter((a) => a.pending || a.playState === "running");
        const pending = live.filter((a) => a.startTime === null && seen.has(a));
        const stuck = live.filter((a) => a.startTime !== null && seen.has(a) && seen.get(a) === a.currentTime);
        if (pending.length || stuck.length) {
          stalled += pending.length;
          frozen += stuck.length;
          for (const a of pending) a.startTime = document.timeline.currentTime;
          for (const a of stuck) a.finish();
          window.dispatchEvent(new Event("scroll"));
        }
        seen = new Map(live.map((a) => [a, a.currentTime]));
        const now = live.length ? null : rest() + frames;
        if (now !== null && now === last) return;
        last = now;
        await sleep(50);
      }
      unsettled.push({
        at,
        state: rest(),
        animations: scroller.getAnimations({ subtree: true }).map((a) => ({
          target: a.effect && a.effect.target ? a.effect.target.className : null,
          property: a.transitionProperty || null,
          playState: a.playState,
          pending: a.pending,
          currentTime: a.currentTime,
        })),
      });
    }
    // A step: the page scrolled and told so, a settle time for the loop to
    // follow it, then a settle.
    async function go(y) {
      window.scrollTo(0, y);
      window.dispatchEvent(new Event("scroll"));
      await sleep(800);
      await settle(`a scroll to ${Math.round(y)}`);
    }
    // A click or a pointer event, given its own settle time first.
    async function after(what, ms = 400) {
      await sleep(ms);
      await settle(what);
    }
    await settle("load");

    // THE CHAPTER FOLD ARROWS, when the copy is opened with `?test=fold`:
    // the last folded hat with an arrow is unfolded by it, the page is
    // scrolled (onto chapter Two's `c2-2` where there is one, so a live stack
    // switches its current panel), and the arrow folds it again. Then the
    // current panel is folded by its arrow and the page scrolled a little,
    // which opens it again. Each step
    // records whether the body is laid out and what the arrow says. Every
    // row strip's arrow is measured too: shown, inside the strip, and right
    // of the title.
    if (new URLSearchParams(location.search).get("test") === "fold") {
      const toggled = hats.filter((h) => h.querySelector(":scope > .rheo-panel-toggle") && h.classList.contains("rheo-panel-folded"));
      const fold = { toggles: hats.filter((h) => h.querySelector(":scope > .rheo-panel-toggle")).length };
      const rowStrips = [...scroller.querySelectorAll(':scope > .rheo-panel-strip')]
        .filter((h) => h.closest('.rheo-stack[data-strips="row"]'))
        .map((h) => {
          const b = h.querySelector(":scope > .rheo-panel-toggle");
          const t = h.querySelector(":scope > .rheo-panel-title");
          if (!b) return { label: h.dataset.label, toggle: false };
          const hr = h.getBoundingClientRect();
          const br = b.getBoundingClientRect();
          return {
            label: h.dataset.label,
            toggle: true,
            shown: getComputedStyle(b).display !== "none" && br.width > 0,
            inside: br.top >= hr.top - 0.5 && br.bottom <= hr.bottom + 0.5 && br.right <= hr.right + 0.5,
            rightOfTitle: t ? t.getBoundingClientRect().right <= br.left + 0.5 : true,
            height: +hr.height.toFixed(1),
          };
        });
      fold.rowStrips = rowStrips;
      // The variable RESOLVED, through a probe: a row stack writes it as a calc.
      const probe = document.createElement("div");
      probe.style.cssText = "position:absolute;visibility:hidden;height:var(--rheo-panel-strip-height)";
      scroller.appendChild(probe);
      fold.stripHeight = probe.getBoundingClientRect().height;
      probe.remove();
      const hat = toggled[toggled.length - 1];
      if (!hat) {
        fold.error = "no folded hat with an arrow";
      } else {
        const button = hat.querySelector(":scope > .rheo-panel-toggle");
        const body = scroller.querySelector(`:scope > .rheo-panel-body[data-panel="${hat.dataset.panel}"]`);
        const current = () => {
          const h = scroller.querySelector(':scope > .rheo-panel-header[data-state="current"]');
          return h ? h.dataset.label : null;
        };
        const look = () => ({
          visible: getComputedStyle(body).display !== "none" && body.getBoundingClientRect().height > 0,
          folded: hat.classList.contains("rheo-panel-folded"),
          strip: hat.classList.contains("rheo-panel-strip"),
          expanded: button.getAttribute("aria-expanded"),
          current: current(),
        });
        fold.label = hat.dataset.label;
        fold.before = look();
        button.click();
        await after("the hat's arrow opened it");
        fold.opened = look();
        const two = document.getElementById("c2-2") || document.getElementById("s2-2");
        await go(two ? two.getBoundingClientRect().top + scrollY - 20 : scrollY + 700);
        fold.scrolled = look();
        button.click();
        await after("the hat's arrow folded it");
        fold.closed = look();
        // A close lasts until the reader reaches another section, not until
        // the page merely moves. A NUDGE of a few pixels, which leaves the
        // active row where it was, stands in for every page shift the reader
        // did not make (scroll anchoring absorbing a fold, an image loading
        // above): a row closed by its arrow and the current panel closed by
        // its arrow both stay closed through one. Then the page is scrolled
        // onto the current panel's NEXT row's heading, and the panel opens
        // again.
        const activeLabel = () => {
          const a = [...scroller.querySelectorAll(".rheo-contents-link.active")];
          return a.length ? a[a.length - 1].textContent.trim() : null;
        };
        const nudge = () => go(scrollY >= 3 ? scrollY - 3 : scrollY + 3);
        const cur = scroller.querySelector(':scope > .rheo-panel-header[data-state="current"]:not(.rheo-panel-folded)');
        const curButton = cur && cur.querySelector(":scope > .rheo-panel-toggle");
        if (curButton) {
          const curBody = scroller.querySelector(`:scope > .rheo-panel-body[data-panel="${cur.dataset.panel}"]`);
          const openRow = [...curBody.querySelectorAll(".rheo-contents-item.rheo-contents-open")]
            .find((li) => li.querySelector(":scope > .rheo-contents-toggle"));
          if (openRow) {
            openRow.querySelector(":scope > .rheo-contents-toggle").click();
            await after("a row's arrow closed it");
            const before = activeLabel();
            await nudge();
            fold.rowNudged = {
              closed: openRow.classList.contains("rheo-contents-closed"),
              sameRow: activeLabel() === before,
            };
            openRow.querySelector(":scope > .rheo-contents-toggle").click();
            await after("a row's arrow opened it");
          }
          const state = () => ({
            folded: cur.classList.contains("rheo-panel-folded"),
            visible: getComputedStyle(curBody).display !== "none" && curBody.getBoundingClientRect().height > 0,
            expanded: curButton.getAttribute("aria-expanded"),
          });
          fold.ownLabel = cur.dataset.label;
          curButton.click();
          await after("the current panel's arrow folded it");
          fold.ownClosed = state();
          const before = activeLabel();
          await nudge();
          fold.ownNudged = { ...state(), sameRow: activeLabel() === before };
          const links = [...curBody.querySelectorAll(".rheo-contents-link")];
          const at = links.findIndex((l) => l.classList.contains("active"));
          const next = links.slice(at + 1).map((l) => (l.querySelector("a") || l).getAttribute("href") || "")
            .filter((h) => h.startsWith("#")).map((h) => document.getElementById(decodeURIComponent(h.slice(1))))
            .find((el) => el);
          if (next) {
            await go(next.getBoundingClientRect().top + scrollY - 20);
            fold.ownScrolled = { ...state(), moved: activeLabel() !== before };
          }
        }
      }
      const pre = document.createElement("pre");
      pre.id = "REPORT";
      pre.textContent = JSON.stringify({ fold, stalled, frozen, unsettled });
      document.body.appendChild(pre);
      return;
    }

    // FITTING A SHORT WINDOW, when the copy is opened with `?test=fit` on
    // `fit.html` (`stack(fit: true)`): scrolled into chapter Two's `f2-5`,
    // what the fit pass did at rest — its level, the height against the
    // budget, which rows are slivers, and a sliver's hover title. Then the
    // reader unfolds something by its arrow (a closed row left whole, else a
    // folded chapter hat), and nothing inside it may be a sliver.
    if (new URLSearchParams(location.search).get("test") === "fit") {
      const budget = () => {
        const probe = document.createElement("div");
        probe.style.cssText = "position:absolute;visibility:hidden;height:var(--rheo-stack-bottom)";
        aside.appendChild(probe);
        const bottom = probe.offsetHeight;
        probe.remove();
        return innerHeight - scroller.getBoundingClientRect().top - bottom;
      };
      const slivered = (li) => li.classList.contains("rheo-contents-sliver");
      // A row by its link's target: these rows carry no `data-id`.
      const rowId = (li) => {
        const a = li.querySelector(":scope > .rheo-contents-link > a");
        return a ? a.getAttribute("href") : null;
      };
      const look = () => {
        const row = activeRow(currentBody());
        const li = row ? row.closest(".rheo-contents-item") : null;
        const slivers = [...scroller.querySelectorAll(".rheo-contents-item.rheo-contents-sliver")];
        // A sliver the reader can see, for its height and its hover title.
        const shown = slivers.find((x) => x.getClientRects().length > 0);
        const one = shown ? shown.querySelector(":scope > .rheo-contents-link") : null;
        return {
          fitLevel: aside.dataset.fitLevel !== undefined ? +aside.dataset.fitLevel : null,
          fitScroll: aside.dataset.fitScroll === "true",
          overflowY: getComputedStyle(scroller).overflowY,
          scrollHeight: scroller.scrollHeight,
          budget: +budget().toFixed(1),
          active: li ? rowId(li) : null,
          activeSliver: li ? slivered(li) : null,
          pathSlivers: li ? ancestors(li).filter(slivered).map(rowId) : [],
          slivers: slivers.map(rowId),
          sliverLabel: one ? one.dataset.label : null,
          sliverAfter: one ? getComputedStyle(one, "::after").content : null,
          sliverHeight: one ? +one.getBoundingClientRect().height.toFixed(1) : null,
          // A STRIP IS ITS PANEL'S LINK: the point at the middle of every
          // strip the reader can see, with a title link, lands on that link.
          strips: [...scroller.querySelectorAll(":scope > .rheo-panel-strip")]
            .filter((x) => x.getBoundingClientRect().height > 0 && x.querySelector(".rheo-panel-title a"))
            .map((x) => {
              const r = x.getBoundingClientRect();
              const hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
              return { label: x.dataset.label, linked: !!hit && hit.closest("a") === x.querySelector(".rheo-panel-title a") };
            }),
        };
      };
      const fit = {};
      const target = document.getElementById("f2-5");
      await go(target.getBoundingClientRect().top + scrollY - 20);
      fit.settled = look();
      // A LABEL AT THE FOOT OVERFLOWS. Under the scrolling fallback, the
      // scroller is brought to sit a sliver at its foot and the pointer over
      // it. Its label must be drawn whole, past the scroller's foot, not
      // clipped by it. (A synthetic `pointerover` cannot set `:hover`, which
      // is why the script reads `--rheo-stack-tip`, not the label's display.)
      if (fit.settled.fitScroll) {
        const box = () => scroller.getBoundingClientRect();
        const seen = (el) => {
          const r = el.getBoundingClientRect();
          return r.height > 0 && r.top >= box().top && r.bottom <= box().bottom;
        };
        const links = [...scroller.querySelectorAll(".rheo-contents-item.rheo-contents-sliver > .rheo-contents-link")];
        const link = links.reverse().find(seen) || links.find((l) => l.getClientRects().length > 0);
        if (link) {
          scroller.scrollTop += link.getBoundingClientRect().bottom - box().bottom;
          await after("the scroller brought a sliver to its foot", 100);
          const at = link.querySelector("a") || link;
          at.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }));
          await after("the pointer went over the sliver", 200);
          const tip = aside.querySelector(":scope > .rheo-stack-tip");
          const t = tip && !tip.hidden ? tip.getBoundingClientRect() : null;
          const l = link.getBoundingClientRect();
          fit.foot = {
            label: link.dataset.label,
            tipText: tip ? tip.textContent : null,
            tipKind: tip ? tip.dataset.kind ?? null : null,
            tipRow: tip
              ? [".rheo-contents-num", ".rheo-contents-label"]
                  .map((c) => tip.querySelector(c)?.textContent ?? "")
                  .join(" ")
                  .trim()
              : null,
            shown: t !== null,
            pastFoot: t ? +(t.bottom - box().bottom).toFixed(1) : null,
            inViewport: t ? t.top >= 0 && t.bottom <= innerHeight : null,
            overSliver: t ? t.top <= l.top + 0.5 && t.bottom >= l.bottom - 0.5 : null,
            afterVisibility: getComputedStyle(link, "::after").visibility,
          };
          scroller.dispatchEvent(new PointerEvent("pointerleave"));
          await after("the pointer left the stack", 100);
          fit.foot.hiddenAfterLeave = tip ? tip.hidden : null;
          // The same sliver takes keyboard focus and shows its label.
          const anchor = link.querySelector("a");
          anchor.focus({ preventScroll: true });
          await after("the sliver took focus", 200);
          fit.foot.focusTaken = document.activeElement === anchor;
          fit.foot.focusTipShown = tip ? !tip.hidden : null;
          fit.foot.focusTipText = tip
            ? [".rheo-contents-num", ".rheo-contents-label"]
                .map((c) => tip.querySelector(c)?.textContent ?? "")
                .join(" ")
                .trim()
            : null;
          document.activeElement.blur();
          await after("focus left the sliver", 100);
          fit.foot.focusTipHiddenAfterBlur = tip ? tip.hidden : null;
        }
      }
      // AT REST THE LOOP STOPS: nothing scrolls or resizes for a second, so
      // a fitted stack asks for no more than a few frames, not one per frame.
      // The second is a fixed sleep on purpose: it is what is measured.
      const framesBefore = frames;
      await sleep(1000);
      fit.idleFrames = frames - framesBefore;
      // A closed row left whole, other than the active one (whose children
      // are too deep to be slivers yet), else the last folded chapter hat.
      const activeLi = () => {
        const r = activeRow(currentBody());
        return r ? r.closest(".rheo-contents-item") : null;
      };
      const row = [...scroller.querySelectorAll(".rheo-contents-item.rheo-contents-closed")].find(
        (li) =>
          li !== activeLi() &&
          !slivered(li) &&
          li.querySelector(":scope > .rheo-contents-toggle") &&
          li.getClientRects().length > 0,
      );
      const hat = [...hats].reverse().find((h) => h.classList.contains("rheo-panel-folded") && h.querySelector(":scope > .rheo-panel-toggle"));
      let inside = [];
      if (row) {
        fit.unfolded = { kind: "row", label: rowId(row) };
        row.querySelector(":scope > .rheo-contents-toggle").click();
        inside = () => [...row.querySelectorAll(".rheo-contents-item")];
      } else if (hat) {
        fit.unfolded = { kind: "hat", label: hat.dataset.label };
        hat.querySelector(":scope > .rheo-panel-toggle").click();
        const body = scroller.querySelector(`:scope > .rheo-panel-body[data-panel="${hat.dataset.panel}"]`);
        inside = () => [...body.querySelectorAll(".rheo-contents-item")];
      }
      if (fit.unfolded) {
        await after(`the ${fit.unfolded.kind}'s arrow unfolded it`, 800);
        fit.unfolded.rows = inside().length;
        fit.unfolded.slivers = inside().filter(slivered).map(rowId);
        fit.after = look();
      }
      const pre = document.createElement("pre");
      pre.id = "REPORT";
      pre.textContent = JSON.stringify({ fit, stalled, frozen, unsettled });
      document.body.appendChild(pre);
      return;
    }

    const report = {
      interpolateSize: CSS.supports("interpolate-size", "allow-keywords"),
      stripHeight: parseFloat(getComputedStyle(scroller).getPropertyValue("--rheo-panel-strip-height")),
      scrollerHeight: scroller.clientHeight,
      scrollHeight: scroller.scrollHeight,
      steps: [],
    };

    // A LIVE stack: which panel is current, as the page scrolls into chapter
    // Two and back to the top.
    if (scroller.closest(".rheo-stack").dataset.live === "true") {
      const liveSnap = (y) => {
        // The variable and the page colour RESOLVED, by measuring a probe
        // laid out inside the stack.
        const pr = document.createElement("div");
        pr.style.cssText = "position:absolute;visibility:hidden;height:var(--rheo-panel-strip-height);background-color:var(--rheo-panel-page-bg)";
        scroller.appendChild(pr);
        const probe = { height: pr.getBoundingClientRect().height, bg: getComputedStyle(pr).backgroundColor };
        pr.remove();
        // The hat's grey, resolved the same way: what a row strip should be.
        // The grey is a 5% mix of currentColor, so the probe takes the
        // strips' own text colour, or it resolves against the wrong ink.
        const ph = document.createElement("div");
        ph.style.cssText = "position:absolute;visibility:hidden;color:var(--rheo-panel-title-fg);background-color:var(--rheo-panel-hat-surface)";
        scroller.appendChild(ph);
        const hatBg = getComputedStyle(ph).backgroundColor;
        ph.remove();
        const bodies = [...scroller.querySelectorAll(":scope > .rheo-panel-body")];
        const labelOf = (el) => {
          const h = scroller.querySelector(`:scope > .rheo-panel-header[data-panel="${el.dataset.panel}"]`);
          return h ? h.dataset.label : null;
        };
        const s = snap(y);
        return {
          y,
          states: hats.map((h) => h.dataset.state || null),
          labels: hats.map((h) => h.dataset.label),
          open: bodies.filter((b) => !b.classList.contains("rheo-panel-folded")).map(labelOf),
          activeRows: [...scroller.querySelectorAll(".rheo-contents-link.active")].map((r) => ({
            panel: labelOf(r.closest(".rheo-panel-body")),
            href: r.querySelector("a").getAttribute("href"),
          })),
          strips: hats.map((h) => h.classList.contains("rheo-panel-strip")),
          // Row strips: each strip's own height, title visibility and link.
          pageBg: probe.bg,
          hatBg,
          // The open bodies' own backgrounds: the active panel should be the page's.
          openBgs: bodies.filter((b) => !b.classList.contains("rheo-panel-folded")).map((b) => getComputedStyle(b).backgroundColor),
          stripRows: hats.filter((h) => h.classList.contains("rheo-panel-strip")).map((h) => {
            const t = h.querySelector(":scope > .rheo-panel-title");
            const a = t && t.querySelector("a[href]");
            return {
              label: h.dataset.label,
              bg: getComputedStyle(h).backgroundColor,
              height: h.getBoundingClientRect().height,
              cssHeight: probe.height,
              titleHeight: t ? t.offsetHeight : 0,
              href: a ? a.getAttribute("href") : null,
            };
          }),
          bgs: hats.map((h) => getComputedStyle(h).backgroundColor),
          scrollTop: scroller.scrollTop,
          overflowY: getComputedStyle(scroller).overflowY,
          // Joined stacks: the bar's bottom edge, the first strip's top edge,
          // and the gap between each pair of visible scroller children.
          barBottom: document.querySelector(".rheo-stack-bar") ? document.querySelector(".rheo-stack-bar").getBoundingClientRect().bottom : null,
          firstStripTop: scroller.querySelector(":scope > .rheo-panel-strip") ? scroller.querySelector(":scope > .rheo-panel-strip").getBoundingClientRect().top : null,
          gaps: (() => {
            const kids = [...scroller.children].filter((k) => getComputedStyle(k).display !== "none");
            return kids.slice(1).map((k, i) => +(k.getBoundingClientRect().top - kids[i].getBoundingClientRect().bottom).toFixed(2));
          })(),
          pageHat: hats.filter((h) => h.classList.contains("rheo-contents-hat")).map((h) => h.dataset.label),
          off: s.off,
          focal: s.focal,
        };
      };
      // `still.html` labels its sections `s2-2`, not `c2-2`: one Typst pass
      // shares labels across pages.
      const elTop = (id) => (document.getElementById(id) || document.getElementById(id.replace("c", "s"))).getBoundingClientRect().top + scrollY - 20;
      report.live = { start: liveSnap(0) };
      await go(elTop("c2-2"));
      report.live.two = liveSnap("c2-2");
      await go(0);
      report.live.top = liveSnap(0);
      Object.assign(report, { stalled, frozen, unsettled });
      const pre = document.createElement("pre");
      pre.id = "REPORT";
      pre.textContent = JSON.stringify(report);
      document.body.appendChild(pre);
      return;
    }

    // The page, top to bottom.
    const max = document.documentElement.scrollHeight - innerHeight;
    for (let y = 0; y <= max; y += 700) {
      await go(y);
      report.steps.push(snap(y));
    }

    // Then onto a depth-3 heading, arriving from a different section, so the
    // path that was open has to close.
    const current = currentBody();
    const deep = [...current.querySelectorAll('.rheo-contents-item[data-level="3"]')];
    const target = deep[Math.floor(deep.length / 2)];
    const elOf = (li) => document.getElementById(li.dataset.id);
    await go(elOf(deep[0]).getBoundingClientRect().top + scrollY - 20);
    await go(elOf(target).getBoundingClientRect().top + scrollY - 20);
    report.target = itemId(target);
    report.ancestors = ancestors(target).map(itemId);
    report.levels = Object.fromEntries(
      [...current.querySelectorAll(".rheo-contents-item")].map((li) => [itemId(li), +li.dataset.level]),
    );
    report.final = snap("target");
    Object.assign(report, { stalled, frozen, unsettled });

    const pre = document.createElement("pre");
    pre.id = "REPORT";
    pre.textContent = JSON.stringify(report);
    document.body.appendChild(pre);
  }

  window.addEventListener("load", () =>
    run().catch((e) => {
      const pre = document.createElement("pre");
      pre.id = "REPORT";
      pre.textContent = JSON.stringify({ error: String(e && e.stack) });
      document.body.appendChild(pre);
    }),
  );
})();
