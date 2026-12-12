---
id: rh-contents-panel-runtime-checks-are-flaky-2c87c1ab
short-id: 2c8
title: contents-panel runtime checks are flaky
created-at: 2026-12-12T11:09:32+01:00
priority: 3
labels:
- fix-contents-panel-flaky-checks
deps: []
closed: false
---
# contents-panel's runtime checks pass and fail on the same tree

Touches: packages/contents-panel/0.2.3/demo/rheo/stack-test.js, packages/contents-panel/0.2.3/demo/rheo/check.sh

## Problem

`packages-check` (Tangled, `.tangled/workflows/packages-check.yml`, step running contents-panel's `just check`) fails
intermittently in contents-panel's headless-Chromium checks, with no code change:

- 2026-12-12: passed on PR head fdcc71a3, then failed on main 182068ae (identical tree; rheo 0.6.4 and Typst 0.15.1
  pinned) in `fit.html at 1440x400`: "fit level 0, expected 2 or deeper", "scrollHeight 305 over the budget 220.1",
  "no row is a sliver", "the frame loop kept running at rest: 63 frames in 1s" (pipeline 3n4hnh6gfwq22).
- 2026-12-11: PR 8ce1a697 failed in `book-2.html`: "an open list is only 0px tall", "4 closed lists are not
  visibility: hidden"; the next run passed (pipeline 3n4fafmdcz722).

Read the logs with `tg pipeline logs <id> -R fcl.ohrg.org/rheo -w packages-check.yml | grep -E 'FAIL|FAILED'`.

A red check that is red by chance trains everyone to ignore it.

## What the harness does (verified 2026-12-12, version 0.2.3)

- `demo/rheo/check.sh` runs `chromium --headless=new … --virtual-time-budget=<N> --dump-dom` over copies of the
  demo pages with `stack-test.js` injected; results come back base64 in `<title>`. Anchors:
  `--virtual-time-budget=90000` (stack run), `--virtual-time-budget=30000` (live run), `--virtual-time-budget=3000`
  (`probe()`).
- `stack-test.js` shims `requestAnimationFrame` with a 16ms timer (its header comment explains why) and paces
  every step with fixed `await sleep(…)` calls (`rg -c 'sleep\(' demo/rheo/stack-test.js` → 15). The fit test reads
  `aside.dataset.fitLevel` after a fixed sleep (`fitLevel: aside.dataset.fitLevel`), and counts idle frames over
  `await sleep(1000);` just before `fit.idleFrames = frames - framesBefore;`.
- The assertions: `check.sh`, `chk(S["fitLevel"] is not None and S["fitLevel"] >= 2` and
  `chk(f["openMin"] > 5`.

Working theory, to confirm first: fixed sleeps assume the panel has settled (fonts, fit passes, transitions) within
a set amount of virtual time; on a loaded microvm, Chromium's virtual time and the page's real work drift apart, so
a measurement sometimes lands before the page settles. The failures above are all "not settled yet" shapes (level 0,
0px open list, loop still running).

## Steps

1. Reproduce: run contents-panel's check in a loop locally (`cd packages/contents-panel/0.2.3 && for i in $(seq 20);
   do just check >/tmp/cp-$i.log 2>&1 || echo "fail $i"; done`), under CPU load as well
   (`nix run nixpkgs#stress-ng -- --cpu 0 --timeout 600s &`). Record the failure rate and which assertions fail.
2. Replace the fixed sleeps that precede a measurement with a wait for the condition the measurement assumes:
   poll (bounded, e.g. 50 × 50ms) until the state is stable across two consecutive reads (fit level unchanged and
   `data-fit-level` present; no `.rheo-panel-body` mid-transition; open lists non-zero height), then measure. Keep
   the idle-frame count measured only after that settled point. Keep sleeps that are part of what is tested (e.g.
   "nothing happens for a second").
3. If a bounded wait times out, report the unsettled state in the failure message, so a real regression still
   fails clearly.
4. Re-run step 1's loop: 0 failures in 20, with and without load.
5. These are test-harness files inside an already-published version directory. Before editing, confirm the
   publish flow does not republish or alter a released version (read `.tangled/workflows/packages-publish.yml`
   and the packages Justfile). If demo files are inside the released tarball and that matters, stop and report
   rather than cutting a new package version.

## Non-goals

- No change to the package's runtime (`src/contents.js`, CSS), only the test harness.
- No retries of the whole check as the fix.
- Older version directories (0.1.x–0.2.2) are not tested by CI (it tests the newest only) and stay as they are.

## VERIFY

- Step 1's loop on the changed harness: 0 failures in 20 runs unloaded and 20 under load; paste the counts.
- `cd packages && just check-versions` passes.
- `bd status <this bird>` shows the flight banked.