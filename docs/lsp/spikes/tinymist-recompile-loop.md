> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Spike: isolating tinymist's overlay-main recompile loop

**Verdict: the endless recompile loop needs BOTH conditions at once — a pinned
main file with no disk backing (an overlay-only `didOpen`), AND a compile
that keeps failing. Either one alone settles quickly; only the conjunction
loops forever. Root cause, read from `tinymist`'s own trace log: each failed
compile of the non-existent main path makes the filesystem watcher (`notify`
crate, inotify backend) emit an `OPEN` event on its watch, which the watcher
treats as an external change and reschedules another compile — a
self-triggering feedback loop with no external input. **It can be stopped**,
and the fix is cheap: give the pinned main file a real (even empty)
placeholder on disk. That alone drops the loop from continuous ~20 Hz to two
compiles and done, independent of whether the content still errors.**

## Setup

Follow-up to `docs/lsp/spikes/tinymist-overlay-main.md`, which first observed the
loop as an unplanned finding (196 `publishDiagnostics` in 10s). This spike
isolates which variable causes it. Own copy of the driver at
`docs/lsp/spikes/drive.py` (adapted from `spikes/overlay-main/drive.py`,
which was left untouched), extended with two independent flags:

- `--disk-main`: writes `main.typ` to disk (same content: `#include "a.typ"` /
  `#include "b.typ"`) before `didOpen`-ing it. Default: never written, exactly
  like the original spike.
- `--clean`: `a.typ`/`b.typ` contain no error. Default: each has one
  `#undefined_variable_in_*` reference, as in the original spike.

Every run pins the main file via `tinymist.pinMain`, then drains notifications
for a fixed 10-second window and counts `publishDiagnostics`. `tinymist`
0.15.8, invoked as `tinymist lsp` over stdio, matching the original spike.

## Comparisons

| # | Main | Includes | `publishDiagnostics` in 10s | Compiler log lines in window | Behavior |
|---|------|----------|------------------------------|-------------------------------|----------|
| 1 | overlay-only | erroring | **195** | ~195 `compilation failed`, spread across the full 10s | Loops continuously, never settles (log: `run1_overlay_error.log`) |
| 2 | disk-backed | erroring | 2 | 2 `compilation failed`, both within ~2ms of each other | Settles immediately (log: `run2_disk_error.log`) |
| 3 | overlay-only | clean (no error) | 0 | 23 `compilation succeeded`, all within ~2s of pinning | Brief burst, then settles — no diagnostics because a clean compile has nothing to publish (log: `run3_overlay_clean.log`) |
| 4 | disk-backed | clean (no error) | 0 | 2 `compilation succeeded` | Settles immediately (log: `run4_disk_clean.log`) |

Reading down the table: disk-backing alone (rows 2 vs 4) kills the loop
regardless of error state. Overlay-only-ness alone (rows 1 vs 3) does *not*
sustain the loop by itself — it only causes brief self-triggering churn that
settles once the compile stops needing another attempt. It's the combination
in row 1 — overlay-only AND persistently failing — that never settles;
counts there were reconfirmed at 136–195 across repeat runs (`run1`, `run6`,
`run7`), all within the same 10s window, none showing signs of tapering off.

## Answering the five questions

1. **Does it depend on the main being overlay-only?** Necessary but not
   sufficient. Row 3 (overlay-only + clean) settles after 23 compiles in ~2s
   — nothing like row 1's sustained 195-in-10s. Row 2 (disk-backed + erroring)
   settles in 2 compiles, so disk-backing suppresses the loop even with a
   real compile error present.
2. **Does it depend on the compile failing?** Also necessary but not
   sufficient, symmetrically: row 2 shows a failing compile alone doesn't
   sustain the loop once the main file exists on disk.
3. **Does it depend on anything the driver does?** No. `traffic_run*.log`
   (captured by instrumenting every outbound `_write()` call in the driver)
   shows the driver sends exactly `initialize`, `initialized`, `didOpen`,
   `pinMain`, then nothing until `shutdown`/`exit` after the 10s window —
   confirmed for runs 1–6. The driver is silent during the entire loop; there
   is no repeated request or notification from the client side to blame.
4. **Does tinymist's log say what triggers each recompile?** Yes, at
   `TINYMIST_LOG=trace`. Captured in `stderr_full.log` (from `run7_full_trace.log`,
   overlay-only + erroring): 136 `notify::inotify` trace lines, every one
   identical —
   ```
   [2026-09-23T13:47:01Z TRACE notify::inotify] inotify event: Event { wd: WatchDescriptor { id: 1, fd: (Weak) }, mask: EventMask(OPEN), cookie: 0, name: None }
   ```
   — interleaved 1:1 with `tinymist_project::compiler`'s `compilation failed`
   lines, each pair separated by roughly the same ~100–250µs the individual
   compile itself takes:
   ```
   [2026-09-23T13:47:01Z INFO  tinymist_project::compiler] …/main.typ: compilation failed with 1 warnings and errors in 95.49µs
   [2026-09-23T13:47:01Z TRACE notify::inotify] inotify event: Event { wd: WatchDescriptor { id: 1, fd: (Weak) }, mask: EventMask(OPEN), cookie: 0, name: None }
   [2026-09-23T13:47:01Z INFO  tinymist_project::compiler] …/main.typ: compilation failed with 1 warnings and errors in 150.893µs
   ```
   Every inotify event carries `mask: EventMask(OPEN)` — nothing else, no
   `CREATE`/`MODIFY`/`CLOSE_WRITE`. The only thing that opens repeatedly on a
   file that was never written is tinymist's own re-check of whether the
   pinned path exists yet: each failed-compile retry re-opens the (missing)
   path or its containing directory, which its own watcher is subscribed to,
   which re-fires `OPEN`, which schedules another retry. Trace logging under
   `--clean` (`run8_overlay_clean_trace.log`) shows the same `OPEN` events
   appearing during the brief overlay-only burst, then simply stopping once
   the compile starts succeeding — consistent with the loop being a
   self-feedback cycle that only *needs* to keep re-firing while the compiler
   keeps re-scheduling attempts against a path it can't resolve.
5. **Can it be stopped?** Yes: give the pinned main a real file on disk.
   Comparison row 2 shows this alone (independent of the compile error still
   being present) cuts the loop from continuous 195-in-10s down to 2 compiles
   and silence. No `pinMain`/`didOpen` setting was found or tried that
   suppresses it while keeping the main overlay-only — this spike did not
   attempt e.g. disabling the filesystem watcher outright, since writing a
   placeholder file is strictly simpler and was sufficient. For the proxy
   design in `docs/spike.md`: pinning a bundle-root main should write that
   main to a real (even empty/placeholder) path on disk before or instead of
   sending it purely as a `didOpen` overlay.

## Evidence retained

All raw logs live alongside the driver in `spikes/recompile-loop/`:
`run1_overlay_error.log` … `run8_overlay_clean_trace.log`,
`traffic_run{1,2,3,4,5,6}_*.log` (driver's own outbound traffic per run), and
`stderr_full.log` (full trace-level tinymist stderr for the `run7` capture,
the tail of which is quoted above).
