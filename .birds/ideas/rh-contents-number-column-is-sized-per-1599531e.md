---
id: rh-contents-number-column-is-sized-per-1599531e
short-id: '159'
title: Contents number column is sized per tree level, not stack-wide
created-at: 2026-12-14T15:42:38+01:00
priority: 3
labels:
- fix-contents-panel-row-num-width
deps: []
closed: true
closed-at: 2026-12-14T15:43:35+01:00
---
## Goal

The previous change gave every contents row in a stack ONE number-column width, the widest number at ANY depth. In bower's book that is `6.6.7.2.1.1`, so every row, top level included, reserves 11ch. That is far too wide. The column only has to fit the siblings it lines up with: `4.10` beside `4.9`. Make the width PER TREE LEVEL. Level-1 rows get the widest level-1 number across the whole stack, level-2 rows the widest level-2 number, and so on. In bower's book that gives level 1 → 4ch (`4.10`), level 2 → 6ch (`6.3.10`).

Touches: packages/contents-panel/0.2.4/src/lib.typ, packages/contents-panel/0.2.4/src/contents.css, packages/contents-panel/0.2.4/src/contents.js, packages/contents-panel/0.2.4/readme.md, packages/contents-panel/0.2.4/demo/rheo/check.sh

## Current state (all in packages/contents-panel/0.2.4, relative to the rheo repo root)

- `src/lib.typ`, in `#let panel(`: `let num-width = entries ... .fold(0, calc.max)` computes ONE int, returned as `) + (paged: none, num-width: num-width)`. `let levels = _levels(entries)` sits just above. `levels.at(i)` is entry i's tree level (1-based), the same value `_rows` writes as `"data-level"` on each `<li class="rheo-contents-item">`.
- `src/lib.typ`, in `#let stack(`: `let num-width = ps.map(p => p.at("num-width", default: 0)).fold(0, calc.max)` then `attrs.insert("style", "--rheo-contents-num-width: " + str(num-width) + "ch")` on the `<aside>`.
- `src/lib.typ`, `#let _rows(`: builds each `<li>` with `attrs` containing `class` and `"data-level": str(level)`.
- `src/contents.css`: two rules use `grid-template-columns: minmax(max(1.1em, var(--rheo-contents-num-width, 0px)), auto) 1fr;`: `.rheo-contents-link` (~1405) and `.rheo-stack-tip[data-kind="row"]` (~769). The comment above `.rheo-contents-link` (~1397) describes the stack-wide width.
- `src/contents.js`, in `place()` (~1185): the hover/focus tip is a `<div class="rheo-stack-tip">` appended directly to the `<aside>`, NOT inside the row's `<li>`. So it inherits only what the aside sets. For a row it clones the row's number and label spans (`const row = el.matches(".rheo-contents-link")`).
- `readme.md` ~566: table row for `--rheo-contents-num-width`.
- `demo/rheo/check.sh` ~318–326: asserts the aside carries `--rheo-contents-num-width: Nch` with N >= 4.

## Design (decided)

1. `panel` returns `num-widths`: an array where index `k` is the widest number (character count, `.clusters().len()`, `_plain` for content as now) among entries at tree level `k + 1`, or 0 where that level has no number. Use `levels` (zip with entries). Drop the old `num-width` key.
2. `stack` merges the arrays elementwise by max (the arrays can differ in length; a missing index is 0). On the `<aside>` it writes one custom property per level whose width is above 0: `--rheo-contents-num-width-1: 4ch; --rheo-contents-num-width-2: 6ch; ...`, joined with `; `. If no level is above 0, write no `style`.
3. In `_rows`, each `<li>` also gets `style: "--rheo-contents-num-width: var(--rheo-contents-num-width-" + str(level) + ", 0px)"`. A nested `<li>` sets its own, so each row's `.rheo-contents-link` inherits its own level's width. Keep the two `grid-template-columns` rules unchanged; they still read `--rheo-contents-num-width`.
4. In `contents.js` `place()`, when `row` is true, copy the hovered row's resolved width onto the tip: `tip.style.setProperty("--rheo-contents-num-width", getComputedStyle(el).getPropertyValue("--rheo-contents-num-width"))`. Otherwise `tip.style.removeProperty("--rheo-contents-num-width")`. Without this the tip takes no width, since the aside no longer sets the unsuffixed property.
5. Update the CSS comment above `.rheo-contents-link`, the readme row (document `--rheo-contents-num-width-<level>` set by `stack` on the aside, and `--rheo-contents-num-width` set per row from it; a project may override either), and the `lib.typ` comments to say "per tree level".

## Steps

1. Implement 1–5.
2. Update `demo/rheo/check.sh`'s assertion. On `index.html` the aside must carry `--rheo-contents-num-width-2: Nch` with N >= 4 (the demo's `4.10` is a level-2 row there; confirm the level by reading the built HTML and adjust the asserted level if needed). Also assert that the `<li>`s with `data-level="2"` carry `--rheo-contents-num-width: var(--rheo-contents-num-width-2`.

## Non-goals

- No change to other version dirs, to bower, to rheo Rust.
- No measuring of rendered text.

## VERIFY

```bash
cd packages && export npm_config_manage_package_manager_versions=false
direnv exec . bash -c 'cd contents-panel/0.2.4 && CI=true just check'   # ends "demo/rheo OK"
rg -n 'num-width-' contents-panel/0.2.4/src/lib.typ contents-panel/0.2.4/src/contents.js contents-panel/0.2.4/readme.md
```