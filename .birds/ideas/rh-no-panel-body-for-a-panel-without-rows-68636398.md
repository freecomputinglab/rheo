---
id: rh-no-panel-body-for-a-panel-without-rows-68636398
short-id: '68'
title: No panel body for a panel without rows
created-at: 2026-12-31T16:56:54+01:00
priority: 3
labels:
- fix-contents-panel-empty-body
deps: []
closed: true
closed-at: 2026-12-31T16:57:47+01:00
---
## Why

In a contents stack, a panel with no rows (made by `panel(..., min-entries: 0)` with no entries; a book chapter with no sections is the real-world case) still gets an empty `<div class="rheo-panel-body …">` under its hat. That empty body keeps its `0.35rem` padding and its side and bottom borders, so a thin blank sliver hangs under the hat, and the hat looks raised next to the folded hats around it. This showed up in the bower Dropshot book, where the intro chapter "Dropshot" has no sections.

`contents.css` already styles a hat with no body after it as a complete box with four rounded corners (`.rheo-panel-header:not(:has(+ .rheo-panel-body))`, anchor: `rg -n 'rheo-panel-header:not\(:has\(\+ .rheo-panel-body\)\)' packages/contents-panel/0.2.2/src`). So the intended markup is a hat with no body, and only the emitter is wrong.

**The rule:** when a panel or frame has no body content (`body == none`), the emitter writes its hat and no body element at all.

## Where the code is

All paths are relative to the rheo repository root. Work only in `packages/contents-panel/0.2.2/`.

1. `packages/contents-panel/0.2.2/src/panel.typ`, inside `_frame`. The `body:` closure that writes the body div. Anchor: `rg -n 'body: \(index, hat-id, place: \(:\)\) =>' packages/contents-panel/0.2.2/src` (one hit). It always ends in `html.elem("div", attrs: attrs + body-attrs, body)`, even when `body` is `none`.
2. `packages/contents-panel/0.2.2/src/lib.typ`, `panel`. It passes `if entries.len() > 0 { _rows(...) }` as the body, which is `none` for a panel with no entries (anchor: `rg -n 'toggle: entries.len\(\) > 0' packages/contents-panel/0.2.2/src`). No change is needed here.
3. `packages/contents-panel/0.2.2/src/lib.typ`, the stack's scroller loop, which calls `(p.body)(i, id, place: places.at(i))` for every panel (anchor: `rg -n '\(p.body\)\(i, id, place: places.at\(i\)\)' packages/contents-panel/0.2.2/src`). A body closure that returns `none` emits nothing there, which is what we want.
4. `packages/contents-panel/0.2.2/src/contents.js` pairs hats and bodies by `data-panel` and already tolerates a missing body (`const sections = (body && bodySections.get(body)) || [];`, anchor: `rg -n 'body && bodySections.get\(body\)' packages/contents-panel/0.2.2/src`). Check every other use of a panel's `body` in that file (`rg -n '\.body\b' packages/contents-panel/0.2.2/src/contents.js`). Any that would throw on `null` (for example `p.body.classList…`) must be guarded. Change nothing else in the JS.
5. `packages/contents-panel/0.2.2/demo/rheo/content/stack.typ` already has the case: the panel "Later" is `panel(title: [Later], min-entries: 0)`, "a hat and no rows".
6. `packages/contents-panel/0.2.2/demo/rheo/check.sh`, section `# 6h. THE STACK.` It currently asserts the old behaviour. Anchor: `rg -n '\("rheo-panel-body", "2"\)' packages/contents-panel/0.2.2/demo/rheo/check.sh` (one hit, in the `want = [...]` list). Nearby it also asserts `["div"] * 6` (six scroller children), and a loop `for i in range(0, len(kids) - 1, 2):` assumes strict hat/body pairs to check `aria-labelledby`.

## Steps

1. In `_frame`'s `body:` closure (site 1), return `none` before building any attributes when `body == none`. Otherwise keep the closure exactly as it is.
2. Guard any `null` dereference of a panel body in `contents.js` (site 4), if there is one. If there is none, leave the file untouched.
3. Update `check.sh` section 6h to the new correct behaviour. This changes the specification on purpose, which the file's header otherwise forbids, so add a one-line comment saying a panel with no rows has a hat and no body:
   - The scroller's children are five divs.
   - `want` ends `("rheo-panel-header", "2")` with no `("rheo-panel-body", "2")`.
   - The `aria-labelledby` loop pairs each body with the hat of the same `data-panel`, instead of stepping by two.
   - Add an assertion that panel 2's hat is not followed by any element with class `rheo-panel-body` and `data-panel="2"`.
4. Update the comment above the `# 6h` section that describes "Later" (a hat and no rows) if it says it has a body.
5. Add a short entry to the package's changelog if `packages/contents-panel/0.2.2/readme.md` keeps one. Don't bump the version in `typst.toml`; publishing is the maintainer's call.

## Non-goals

- Don't change CSS. The bodiless-hat rule already exists.
- Don't touch any other version directory (`0.2.0`, `0.2.1`).
- Don't change `panel`'s `min-entries` behaviour, or what a frame with real body content emits.
- Don't touch the bower or rookery repositories. Picking up the fix downstream is a human step (see below).

## VERIFY

1. From `packages/contents-panel/0.2.2/`: `just check` passes. This builds the bundle, compiles the demo and runs `check.sh`.
2. `rg -c 'data-panel="2"' packages/contents-panel/0.2.2/demo/rheo/build/html/stack.html` still finds the hat, and `rg -o 'rheo-panel-body[^>]*data-panel="2"' packages/contents-panel/0.2.2/demo/rheo/build/html/stack.html` prints nothing.

## Human follow-up (not part of VERIFY)

The bower Dropshot book compiles with the `rheo` on PATH, which bundles a published `@rheo/contents-panel`. The fix reaches that book only once the package is published and the rheo build is updated. Then the "Dropshot" hat in that book's contents panel should sit flush, with no empty box under it.

Touches: packages/contents-panel/0.2.2/src/panel.typ, packages/contents-panel/0.2.2/src/contents.js, packages/contents-panel/0.2.2/demo/rheo/check.sh, packages/contents-panel/0.2.2/readme.md