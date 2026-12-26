---
id: rh-decide-whether-contents-panel-finishes-cdd6153a
short-id: cd
title: Decide whether contents-panel finishes stalled fold transitions
created-at: 2026-12-24T14:36:51+01:00
priority: 0
labels:
- fix-contents-panel-flaky-checks
- austringer
- human
- parked
deps: []
closed: false
---
# A fold transition that stalls keeps contents-panel's frame loop running

## Problem

In `packages/contents-panel/0.2.4/src/contents.js`, `tick` calls `fit()` only once nothing is animating (anchor `a.playState === "running" || a.pending`). A transition that stays `running` while its `currentTime` stops moving keeps the frame loop alive for good, so `fit()` never runs and the panel never settles. `endRefit` already finishes stalled refit transitions on a clock, but it covers only `.rheo-panel-strip` and `.rheo-contents-link`. Fold transitions (`.rheo-panel-body`, list heights) have no such backstop.

The CI flake was this mechanism under headless virtual time. A stub that froze each transition reproduced CI's numbers exactly. The test harness now finishes stalled transitions itself, so CI no longer depends on this. Whether a real browser can stall the same way (a throttled background tab, for instance) is not known.

## Decide

- **Leave it.** Only headless virtual time has been seen to stall, and the harness handles that.
- **Add the backstop.** Finish any fold transition still `running` one fold time after it began, as `endRefit` does. This changes `src/`, so it needs contents-panel 0.2.5.

## Then (if backstop)

Extend `endRefit`'s clock-based finish to fold transitions in `src/contents.js`, cut 0.2.5 with `just bump`, and run `just check` in the package.

## Decision (operator, 2026-12-26)

Leave it for now: only headless virtual time has been seen to stall, and the test harness handles that. Parked. Unpark if a real browser is seen with a panel that never settles after a fold.
