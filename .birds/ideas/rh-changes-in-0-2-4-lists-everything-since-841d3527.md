---
id: rh-changes-in-0-2-4-lists-everything-since-841d3527
short-id: '84'
title: Changes in 0.2.4 lists everything since 0.2.3
created-at: 2026-12-14T15:49:46+01:00
priority: 4
labels:
- fix-contents-panel-release-notes
deps: []
closed: true
closed-at: 2026-12-14T15:53:18+01:00
---
## Goal

Complete the `## Changes in 0.2.4` table in `packages/contents-panel/0.2.4/readme.md` (rheo repo root-relative), so it lists everything 0.2.4 changes against the released 0.2.3 before 0.2.4 is published.

Touches: packages/contents-panel/0.2.4/readme.md

## Where

Anchor: `rg -n '^## Changes in 0.2.4' packages/contents-panel/0.2.4/readme.md` gives one hit (~line 1008). The section is an intro line ("Nothing in 0.2.3 markup, styling or call sites has to change.") and then a `| Change | What to do |` table. It has three rows today: easing between fit levels, `rheo-stack-refit`, and row keyboard focus. Match their voice: plain present tense, one sentence for the change, and "Nothing" or a concrete instruction for what to do.

## Rows to add (after the existing three, in this order)

1. **Clickable strips, row-shaped tips.** In a fitted stack (`fit: true`), a strip and a sliver are clickable as their link. The hover/focus label (`.rheo-stack-tip`) is now drawn as the open row or hat it stands for: a row tip carries `data-kind="row"` with the number and label in the row grid, and a strip tip carries `data-kind="strip"`. What to do: "Nothing; a project that restyled `.rheo-stack-tip` in 0.2.3 should check its rules against `[data-kind]`." Before writing, confirm the details by reading the `.rheo-stack-tip` rules (`rg -n 'rheo-stack-tip' packages/contents-panel/0.2.4/src/contents.css`) and the readme's existing description (`rg -n 'rheo-stack-tip' packages/contents-panel/0.2.4/readme.md`). Write what the code does.
2. **Row link is a grid.** A row's `<a>` is a subgrid of its `.rheo-contents-link` row instead of `display: contents`. That is what lets it take focus. What to do: "Nothing; project CSS aimed at `.rheo-contents-link > a` now styles a real box." You may fold this into the existing keyboard-focus row instead of a new row, if that reads better.
3. **Per-level number column.** Every row's number column is as wide as the widest number at its tree level across the whole stack, so `4.10` no longer pushes its label out of line with `4.9`. `stack` sets `--rheo-contents-num-width-<level>` on the `<aside>`, and each row takes its level's value as `--rheo-contents-num-width`. What to do: "Nothing; see *Colours* for overriding the width." (Link to the section that holds the custom-property table, using the readme's existing cross-reference style. Find that section's heading by `rg -n 'rheo-contents-num-fg' packages/contents-panel/0.2.4/readme.md`, then the nearest `##` above it.)
4. **Numbers start-aligned.** Numbers sit at the START of their column (left on an LTR page), not the end. What to do: "Nothing; a project that wants them at the end sets `.rheo-contents-num { text-align: end }`."

Keep the intro line. It is still true: no markup, styling or call site has to change.

## Non-goals

- No source changes. Readme only, and only this section.
- Do not touch the custom-property table. Another bird fixes its override wording.

## VERIFY

```bash
rg -n '^## Changes in 0.2.4' -A14 packages/contents-panel/0.2.4/readme.md   # shows the 3 old + new rows
rg -c 'num-width' packages/contents-panel/0.2.4/readme.md                   # >= 3
```
Prose review only; no build needed.