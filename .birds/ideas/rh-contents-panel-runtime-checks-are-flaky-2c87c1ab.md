---
id: rh-contents-panel-runtime-checks-are-flaky-2c87c1ab
short-id: 2c8
title: contents-panel runtime checks are flaky
created-at: 2026-12-12T11:09:32+01:00
priority: 3
labels:
- fix-contents-panel-flaky-checks
- human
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

## Findings so far (2026-12-12, first flight cast with no change)

- **Not a random flake on main.** The re-run of the main push (pipeline 3n4ho4xsm3222) failed with the same six
  `fit.html at 1440x400` lines and the SAME numbers as the first (scrollHeight 305, 63 frames in 1s). Only the
  pull_request run on the identical tree (3n4hmz7xswv22) passed. Pass/fail so far follows push-vs-PR (or the host the
  run lands on), not the code. Both failing runs printed a debug-shell ssh line for host `hel-1`.
- **Not reproducible locally**, with CI's exact toolchain (Typst 0.15.1 musl, rheo 0.6.4 patchelf'd, @rheo symlink):
  0/10 unloaded, 0/20 under `stress-ng --cpu 0 --cpu-load 100` (12 cores), 0/10 also pinned to one core. Local
  chromium 158; CI's is 149.0.7827.102 in both passing and failing runs. Scratch setup in /tmp/claude-1000/cp-flaky/.
- The failing shape (fit level 0, frame loop never idles) reads as `fit()` never having run before the idle window.

## Findings, second flight (2026-12-12, cast with no change)

Five more runs of packages-check on 182068ae (0.6.4 only, chromium 149.0.7827.102), all on host `hel-1`:

| run | event | result |
|---|---|---|
| 3n4hmz7xswv22 | pull_request (fdcc71a3, same tree) | PASS (host not logged: the debug-shell line prints only on failure) |
| 3n4hnh6gfwq22, 3n4ho4xsm3222 | push | FAIL: the six `fit.html at 1440x400` lines, identical numbers |
| 3n4hqrynyag22, 3n4hqs4dwgx22, 3n4hqsac6og22 | manual | FAIL: those six, plus `book-2.html` (open list 0px, closed lists not hidden) in all three, plus `fit.html at 1440x250` in two |

- **Only the first run ever passed, and it was the only one that built its NixOS config cold** ("building NixOS
  config from user config", 23 derivations). Every failing run printed "realizing cached NixOS config
  /nix/store/q7knrvv46w66a3h0gj3q56ks4z5afym5-…", the store path the passing run produced. Cause or coincidence is
  open: a cold run is slower to reach the checks, a cached one may start chromium on a busier VM.
- The manual runs fail MORE (book-2, 1440x250 too), so there is load or timing sensitivity on hel-1 on top of
  whatever makes fit@1440x400 fail every cached run.
- nproc/load are not in the logs; the debug shells (valid 5 min) expired before anyone connected.

**Update, same day:** run 3n4hsboylhu22 (manual, commit 376be574, the two-binary packages-check) PASSED every
contents-panel check under both 0.6.4 and 0.7.0, on the **cached** NixOS config. So "cold passes, cached fails" is
refuted; what is left is load or host timing, which favours the settle-wait once a failing VM has been looked at.

**Human step now:** an agent cannot settle this. Either (a) ssh into a failing run's debug shell (the log prints
`ssh -tt -J debug@spindle.tangled.network -p 2223 packages-check.yml-<id>@hel-1`, valid 5 minutes) and check `nproc`,
load and how chromium runs, or (b) open a PR on an unchanged tree and see whether a pull_request run passes again.
If either shows the VM is starved, the settle-wait below is the fix; if a pull_request run passes reliably, the
difference is the spindle's, not the harness's.

## Steps

1. Find what decides pass vs fail before changing code: trigger packages-check alone on 182068ae a few times
   (`tg pipeline trigger 182068aed7c5f8d510697e7672e6d0b097475551 -R fcl.ohrg.org/rheo -w packages-check.yml`) and
   note pass/fail with the host each run reports; if a failing run's debug shell is up, compare `nproc`, load and the
   chromium flags with a passing one. Only if timing turns out to be the cause, continue with step 2. If it is the
   host or event, report to the operator instead of changing the harness.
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