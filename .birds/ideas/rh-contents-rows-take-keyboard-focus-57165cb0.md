---
id: rh-contents-rows-take-keyboard-focus-57165cb0
short-id: '57'
title: Contents rows take keyboard focus
created-at: 2026-12-11T09:35:20+01:00
priority: 3
labels:
- fix-contents-panel-row-focus
deps: []
closed: true
closed-at: 2026-12-14T15:38:56+01:00
---
## Problem

No row of a `@rheo/contents-panel` contents list can take keyboard focus. Tab skips every row link, so a keyboard reader cannot reach any entry in the list, and a sliver (a row collapsed by `stack(fit: true)`) can never show its title on focus, although the readme says it does ("shows its number and title on hover and keyboard focus").

The cause, MEASURED in headless Chromium 158 on the demo's `book-2.html` and `fit.html`: each row's `<a>` is `display: contents`, and Chromium does not focus a `display: contents` element. Calling `.focus()` on a visible row's `<a>` leaves `document.activeElement` unchanged. On the same page a plain `<a>` and the fold toggle `.rheo-contents-toggle` both take focus, and a fresh `<a style="display: contents"><span>y</span></a>` does not. So this is `display: contents` itself and not visibility, folding or slivering.

Fix it in the UNRELEASED version `packages/contents-panel/0.2.3/` of the rheo repo. Do not cut a new version and do not touch `0.2.2/` or older.

Touches: packages/contents-panel/0.2.3/src/contents.css, packages/contents-panel/0.2.3/demo/rheo/stack-test.js, packages/contents-panel/0.2.3/demo/rheo/check.sh, packages/contents-panel/0.2.3/readme.md

## Where things are

All paths are relative to the rheo repo root. Line numbers are as of filing and are only hints: find each site by its anchor. If an anchor is not found, widen the search to `packages/contents-panel/0.2.3`. If it is still not found, stop and report the miss. Do not recreate the text.

1. **The rule to change.** Anchor: `rg -n 'rheo-contents-link > a \{' packages/contents-panel/0.2.3/src/contents.css` gives one hit (line 1349). It reads:
   ```css
   .rheo-contents-link > a {
     display: contents;
     text-decoration: none;
     color: inherit;
   }
   ```
   The comment above it explains why: "`display: contents` lets its number and label spans be the row's grid cells."
2. **The grid it must keep working with.** Anchor: `rg -n 'A grid and not a flex row' packages/contents-panel/0.2.3/src/contents.css` gives one hit (line 1324). Below it, `.rheo-contents-link` is `display: grid; grid-template-columns: minmax(1.1em, auto) 1fr; align-items: baseline; gap: var(--rheo-contents-num-gap);`. A child row overrides the columns to `minmax(2.1em, auto) 1fr`: anchor `rg -n 'minmax\(2.1em, auto\) 1fr' packages/contents-panel/0.2.3/src/contents.css`, one hit. The two cells are `span.rheo-contents-num` and `span.rheo-contents-label`, inside the `<a>`.
3. **The stretched click target.** Just below the rule in item 1, `.rheo-contents-link > a::after` is `position: absolute; inset: 0` over the positioned row (`.rheo-contents-link` is `position: relative`). Anchor: `rg -n 'THE WHOLE ROW IS THE LINK' packages/contents-panel/0.2.3/src/contents.css`, one hit. Its comment starts "The `<a>` is `display: contents`, so only its text would take a click". That comment must be reworded once the `<a>` is a box.
4. **Sliver rules that depend on focus.** Anchor: `rg -n 'contents-sliver > .rheo-contents-link:focus-within' packages/contents-panel/0.2.3/src/contents.css` gives two hits (lines 1263 and 1268). They already show a sliver's label on `:focus-within`, and `contents.js` already listens for `focusin` and `focusout` on the scroller to draw that label as `.rheo-stack-tip`. Once the `<a>` can take focus, both paths work with NO change to `contents.js`. Also, `rg -n 'contents-sliver > .rheo-contents-link > a > \*' packages/contents-panel/0.2.3/src/contents.css` (one hit) hides the `<a>`'s children in a sliver. Leave that alone: an empty `<a>` that is a box still takes focus.
5. **The focus style to match.** Anchor: `rg -n 'rheo-contents-toggle:focus-visible' packages/contents-panel/0.2.3/src/contents.css`, one hit. The toggle shows focus by turning `color: var(--rheo-contents-accent)`, the same as its hover.
6. **The test harness.** `packages/contents-panel/0.2.3/demo/rheo/stack-test.js` runs inside headless Chromium. `check.sh` injects it and asserts on the JSON it writes into `<pre id="REPORT">`. Its `?test=fit` branch has a block headed by the comment anchor `rg -n 'A LABEL AT THE FOOT OVERFLOWS' packages/contents-panel/0.2.3/demo/rheo/stack-test.js` (one hit). That block hovers a sliver with a synthetic `pointerover` and records `fit.foot`. `check.sh` asserts on `fit.foot` in its block 18, inside the `if height == 250:` arm: anchor `rg -n 'no sliver to hover at the scroller' packages/contents-panel/0.2.3/demo/rheo/check.sh`, one hit.
7. **The readme.** Anchor: `rg -n 'title on hover and keyboard focus' packages/contents-panel/0.2.3/readme.md`, one hit (line 344). The "Changes in 0.2.3" table: anchor `rg -n '## Changes in 0.2.3' packages/contents-panel/0.2.3/readme.md`, one hit.

## Steps

1. Make the `<a>` a box that still lays its two spans out on the row's columns. Use CSS subgrid. Replace the rule in item 1 with:
   ```css
   .rheo-contents-link > a {
     display: grid;
     grid-column: 1 / -1;
     grid-template-columns: subgrid;
     align-items: baseline;
     text-decoration: none;
     color: inherit;
   }
   ```
   A subgrid takes its column sizes and its gap from `.rheo-contents-link`, so the number column stays one width across rows, and the child-row override in item 2 still applies. Rewrite the comment above the rule. It should say the `<a>` is a subgrid spanning the row, so it is a real box that takes keyboard focus (a `display: contents` element does not, in Chromium), and its number and label spans still sit on the row's columns.
2. Reword the comment in item 3 so it no longer claims the `<a>` is `display: contents`. The `::after` stays as it is: it still stretches over the whole positioned row, which matters because the toggle shares that row.
3. Add a visible focus state for a row, matching the toggle's. Directly after the `.rheo-contents-link:hover` rule (anchor `rg -n '^\.rheo-contents-link:hover \{' packages/contents-panel/0.2.3/src/contents.css`, one hit), add:
   ```css
   .rheo-contents-link:has(> a:focus-visible) {
     color: var(--rheo-contents-accent);
     outline: 1px solid var(--rheo-contents-accent);
     outline-offset: -1px;
   }
   ```
4. In `stack-test.js`'s `?test=fit` branch, at the end of the block found by the item 6 anchor, after the line that sets `fit.foot.hiddenAfterLeave`, record the focus path. Call `link.querySelector("a").focus({ preventScroll: true })` on the same `link`, `await sleep(200)`, and record into `fit.foot` these fields: `focusTaken` (`document.activeElement === link.querySelector("a")`), `focusTipShown` (the `.rheo-stack-tip` is not `hidden`), and `focusTipText` (its `textContent`). Then call `document.activeElement.blur()`, `await sleep(100)`, and record `focusTipHiddenAfterBlur` (the tip is `hidden` again).
5. In `check.sh`, inside the `if F is not None:` arm found by the item 6 anchor, add assertions with the existing `chk(...)` helper. `F["focusTaken"]` is true. `F["focusTipShown"]` is true and `F["focusTipText"] == F["label"]`. `F["focusTipHiddenAfterBlur"]` is true. Extend the comment block headed `# 18. FITTING A SHORT WINDOW` by one clause saying the same sliver takes keyboard focus and shows its label while focused.
6. In the readme, add one row to the "Changes in 0.2.3" table. Change column: "A contents row's link takes keyboard focus, so Tab reaches every row, and a sliver shows its title while focused". What-to-do column: "Nothing". Leave the line found by the item 7 anchor as it is: after this bird it is true.

## Do not

- Do not change `src/contents.js`. Its `focusin`/`focusout` handling already covers slivers.
- Do not change the Typst markup in `src/lib.typ`, and do not add `tabindex` anywhere: an `<a href>` that is a box is focusable on its own.
- Do not touch any other version directory, and do not bump a version number.
- Do not restyle hover, the fold toggle, or the sliver rules beyond what the steps say.

## Verify

Run in `packages/contents-panel/0.2.3`. The first line is needed because the devShell pins pnpm (see the rheo packages `CLAUDE.md`):

```sh
export npm_config_manage_package_manager_versions=false
just check
```

- It ends `demo/rheo OK` with no `FAIL:` line. That covers the new focus assertions in block 18, and the existing ones that would catch a broken layout: block 13 on `nested.html`, which asserts "title on the number column" geometry, and the `side.html` line with the same words.
- The `fit.html at 1440x250` line is printed with no FAIL beneath it.
- `rg -n 'display: contents' packages/contents-panel/0.2.3/src/contents.css` no longer finds a declaration on `.rheo-contents-link > a`.

If subgrid breaks the number-column alignment (block 13 or `side.html` fails on "title on the number column"), say so in your report. Do not fall back to dropping the grid.