---
id: rh-contents-rows-share-one-number-column-4eb2ea56
short-id: 4e
title: Contents rows share one number-column width across the stack
created-at: 2026-12-14T15:35:49+01:00
priority: 3
labels:
- fix-contents-panel-row-num-width
deps: []
closed: true
closed-at: 2026-12-14T15:37:17+01:00
---
## Goal

In a contents stack, every row's number column must be ONE width: the width of the widest number in any panel of that stack. Today each row sizes its own number column, so a panel whose numbers run to `3.10` draws rows `3.1`–`3.9` with their labels starting at one x and `3.10` with its label further right. The rows after the tenth read as if nested. (Seen in bower's book, the "Concepts" page.)

Touches: packages/contents-panel/0.2.4/src/lib.typ, packages/contents-panel/0.2.4/src/contents.css, packages/contents-panel/0.2.4/readme.md, packages/contents-panel/0.2.4/demo/rheo (content + check.sh)

## Why it happens

Each row is `<span class="rheo-contents-link">`, and that span is its OWN CSS grid:

```css
.rheo-contents-link {
  ...
  display: grid;
  grid-template-columns: minmax(1.1em, auto) 1fr;
```

Grid columns are per grid container, so the `auto` number column is as wide as that one row's number. Nothing ties rows together. The same template is repeated for the hover tip rows, `.rheo-stack-tip[data-kind="row"]`.

## Design (decided — do not reopen)

1. `panel(..)` returns a dictionary (`_frame(..) + (paged: none)`). Add a key `num-width` to it: the widest number among the panel's `entries`, as a count of characters (an `int`), or `0` when no entry has a number. Compute it from `_plain(number)` (the helper already in `lib.typ`) for content and from the string itself for a `str`; count with `.clusters().len()`. `frame(..)` panels have no key; treat a missing key as `0`.
2. `stack(..)` takes the max `num-width` over its non-`none` panels. When that max is above 0, it adds a `style` attribute to the `<aside class="rheo-stack">` it emits, setting `--rheo-contents-num-width: <N>ch` (e.g. `4ch` for `3.10`). If `aside`'s `attrs` already carries a `style`, append to it with `; ` rather than overwrite.
3. In `contents.css`, both grids use the variable:
   `grid-template-columns: minmax(max(1.1em, var(--rheo-contents-num-width, 0px)), auto) 1fr;`
   for `.rheo-contents-link` AND `.rheo-stack-tip[data-kind="row"]`. The tip is appended inside the `<aside>` by `contents.js` (`tip.className = "rheo-stack-tip"`), so it inherits the variable; no JS change.
   Keep the comment above `.rheo-contents-link` true: rewrite it to say rows are separate grids, so the column is set to the stack's widest number via `--rheo-contents-num-width`.
4. `ch` (width of `0`) is the width of a tabular digit; `.rheo-contents-num` already sets `font-variant-numeric: tabular-nums`. Dots are narrower than `ch`, so the column is slightly wider than needed. That is accepted: the numbers are `text-align: end`, so the slack sits before the number and labels still line up.
5. Document `--rheo-contents-num-width` in `readme.md`, in the custom-property table that already lists `--rheo-contents-num-fg` (anchor: `rg -n 'rheo-contents-num-fg' packages/contents-panel/0.2.4/readme.md`). Say it is set by `stack` from the widest number across all its panels, and that a project may override it.

## Where things are

All paths relative to the rheo repo root. Line numbers are hints; find each site by anchor. Work ONLY in `packages/contents-panel/0.2.4` (the version bower imports; older version dirs are frozen).

- `rg -n 'html.elem\("span", attrs: \(class: "rheo-contents-num"\)' packages/contents-panel/0.2.4/src/lib.typ` — inside `#let _rows(`, where a row's number is drawn (~line 393).
- `rg -n '^#let panel\(' packages/contents-panel/0.2.4/src/lib.typ` — `panel`; its return is `) + (paged: none)` at the end of the `_frame(` call (~line 488). Add `num-width` there.
- `rg -n '^#let stack\(' packages/contents-panel/0.2.4/src/lib.typ` — `stack`; the `<aside>` is built at `rg -n '"aside",' packages/contents-panel/0.2.4/src/lib.typ` (~line 887) from a dict `attrs`. Find where `attrs` is built and where `none` panels are filtered out.
- `rg -n 'grid-template-columns: minmax\(1.1em, auto\) 1fr' packages/contents-panel/0.2.4/src/contents.css` — two hits: `.rheo-contents-link` (~1405) and `.rheo-stack-tip[data-kind="row"]` (~770).

## Steps

1. Implement design points 1–3 in `lib.typ` and `contents.css`.
2. In the demo (`packages/contents-panel/0.2.4/demo/rheo/content`), make sure some page has at least ten numbered sections at one level (e.g. `1.1`..`1.10`), so a two-digit number exists. Add sections to an existing page if needed rather than a new page.
3. Extend `packages/contents-panel/0.2.4/demo/rheo/check.sh` with an assertion that the built HTML's `<aside class="rheo-stack"` carries `--rheo-contents-num-width:` with a value of at least `4ch` on the page with the ten sections. Follow the existing assertion style in that script.
4. Document per design point 5.

## Non-goals

- No change to `contents.js`.
- No change to other version directories, to bower, or to rheo's Rust code.
- No measuring of rendered text; the character count is the measure.
- Don't change number formatting or `numbered`.

## VERIFY

```bash
cd packages/contents-panel/0.2.4
just check                          # builds dist, compiles demo, runs check.sh — must pass
rg -n 'rheo-contents-num-width' src/contents.css src/lib.typ readme.md   # hits in all three
rg -c 'minmax\(1.1em, auto\) 1fr' src/contents.css                       # 0
```
Then, for a real book: `cd /home/lox/code/_fcl/bower && just build` (or the project's book build) and confirm the generated HTML's `<aside class="rheo-stack"` has a `--rheo-contents-num-width` style. `~/.cache/typst/packages/rheo/contents-panel/0.2.4` is already a symlink to this directory, but `dist/` must be rebuilt (`just build`) for the change to reach a compile.