---
id: rh-readme-says-how-to-override-the-number-2dd3b656
short-id: 2d
title: Readme says how to override the number-column width
created-at: 2026-12-14T15:49:46+01:00
priority: 4
labels:
- fix-contents-panel-release-notes
deps: []
closed: true
closed-at: 2026-12-14T15:53:50+01:00
---
## Goal

The readme's custom-property table tells projects they "may override" `--rheo-contents-num-width-<level>` and `--rheo-contents-num-width`. As written that advice fails. `stack` writes `--rheo-contents-num-width-<level>` as an INLINE `style` on the `<aside class="rheo-stack">`, and `_rows` writes `--rheo-contents-num-width: var(--rheo-contents-num-width-<level>, 0px)` as an INLINE `style` on each `<li class="rheo-contents-item">`. A stylesheet rule on either element loses to the inline style unless it uses `!important`. Fix the wording so it says what actually works.

Touches: packages/contents-panel/0.2.4/readme.md

## Where

`rg -n 'rheo-contents-num-width' packages/contents-panel/0.2.4/readme.md` gives two table rows (~566–567):

```
| `--rheo-contents-num-width-<level>` | set by `stack` on the aside from the widest number at that tree level across all its panels, in `ch`; a project may override it | unset |
| `--rheo-contents-num-width` | set per row from its level's `--rheo-contents-num-width-<level>`; the number column's width; a project may override it | `0px` |
```

## What works (confirmed by reading the code; re-check before writing)

- `src/contents.css`: `.rheo-contents-link` (the row span INSIDE the `<li>`) has `grid-template-columns: minmax(max(1.1em, var(--rheo-contents-num-width, 0px)), auto) 1fr;`. A project rule that sets `--rheo-contents-num-width` on `.rheo-contents-link` applies directly to that element, so it wins over the value inherited from the `<li>`. That is the supported override, e.g. `.rheo-contents-link { --rheo-contents-num-width: 3ch; }`, or scoped with `[data-level="2"] > .rheo-contents-link`.
- The hover tip copies the row's computed `--rheo-contents-num-width` in `contents.js` (`rg -n 'setProperty\("--rheo-contents-num-width"' packages/contents-panel/0.2.4/src/contents.js`), so a row-level override reaches the tip too.

## Steps

1. Rewrite the two rows. The `-<level>` row says it is set inline by `stack` and is not meant to be overridden. The unsuffixed row says it is inherited by each row from its level, and that a project overrides it on `.rheo-contents-link`, with the example above.
2. Check the surrounding table's column layout and keep the same three columns.

## Non-goals

- No code changes; the inline styles stay.
- Do not touch the `## Changes in 0.2.4` section.

## VERIFY

```bash
rg -n 'rheo-contents-num-width' packages/contents-panel/0.2.4/readme.md    # the two rows; the unsuffixed one names .rheo-contents-link
rg -n 'may override it' packages/contents-panel/0.2.4/readme.md | rg num-width   # no hits
```