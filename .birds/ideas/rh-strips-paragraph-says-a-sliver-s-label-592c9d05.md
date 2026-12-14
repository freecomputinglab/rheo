---
id: rh-strips-paragraph-says-a-sliver-s-label-592c9d05
short-id: '59'
title: Strips paragraph says a sliver's label is its row
created-at: 2026-12-14T15:53:18+01:00
priority: 3
labels:
- fix-contents-panel-release-notes
- austringer
deps: []
closed: true
closed-at: 2026-12-14T15:53:59+01:00
---
## Goal

The readme's **Strips.** paragraph explains the hover label (`.rheo-stack-tip`) as "the title from its `data-label`". Since 0.2.4 that holds only for a strip. A SLIVER's label (a row collapsed by `stack(fit: true)`) is drawn as the open row it stands for, its number and label on the row grid, with `data-kind="row"`. Add that to the paragraph.

Touches: packages/contents-panel/0.2.4/readme.md

## Where

`rg -n '^\*\*Strips\.\*\*' packages/contents-panel/0.2.4/readme.md` gives one hit (~line 470). The sentence to extend begins "The label, a sliver's too, is drawn by the script on the stack itself (`.rheo-stack-tip`)".

## Facts (confirm against src before writing)

- `src/contents.js`, in `place()`: `const row = el.matches(".rheo-contents-link")`. For a row it clones the `<a>`'s children (number and label spans) into the tip and sets `tip.dataset.kind = "row"`. For a strip it sets `data-kind="strip"` and `textContent = el.dataset.label`.
- `src/contents.css`: `rg -n 'rheo-stack-tip\[data-kind' packages/contents-panel/0.2.4/src/contents.css`. A row tip uses the row grid and the accent colour; a strip tip is styled as an open hat.

## Steps

1. Add one or two sentences to the paragraph: a strip's label is its title, styled as an open hat, and a sliver's label is its row, number and title, as it would be drawn open; each tip carries `data-kind` (`"strip"` / `"row"`) for styling. Keep the paragraph's voice.

## Non-goals

- Do not touch "Changes in 0.2.4" or the custom-property table, and make no source changes.

## VERIFY

```bash
rg -n 'data-kind' packages/contents-panel/0.2.4/readme.md   # a hit inside the Strips paragraph (~470-485) as well as in Changes in 0.2.4
```