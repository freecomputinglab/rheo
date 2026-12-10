# Baseline: `just perf-watch` on the rookery (wl-7a9a81ce)

Recorded 2026-09-25. rheo `0.6.4` (`Cargo.toml`), `typst 0.15.0` /
`typst-bundle 0.15.0` (`Cargo.lock`). Machine: NixOS 26.11, Linux 6.18.53,
`nproc` = 12. Only the operator's two idle `rheo watch` processes
(`rookery --html --open`, `writing/blog --html --open`) were running
alongside this measurement — checked with `pgrep -af 'rheo|typst'` before
starting.

Measured against `/tmp/bench-rookery`, a copy of
`/home/lox/code/waterline/rookery` (858 pages, 145 `.typ` files), not the
live project — the operator's two watchers keep the real rookery busy, and
this harness must not compete with them or trigger their rebuilds.

## Output

```
watch-bench: project=/tmp/bench-rookery rheo=0.6.4 date=2026-09-25
watch-bench: vertebra=/tmp/bench-rookery/index.typ asset=/tmp/bench-rookery/static/kermodeStrangeNature2026.slides.pdf
cold: 23400ms —   23.398160361s  INFO 858 page(s), 29.7 MB in 23.4s (+2 asset(s)) — typst-compile 23.1s, packages 104ms, plugin-write 85ms
scenario=touch runs_ms=227,235,239 median_ms=235
scenario=vertebra-edit runs_ms=896,920,903 median_ms=903
scenario=asset-edit runs_ms=239,238,235 median_ms=238
```

A later run should be compared scenario-by-scenario against these medians,
not against the cold number — per-edit rebuild latency is what this effort
optimises, and a slower cold build is an acceptable trade for a faster
rebuild. Run-to-run noise on this machine is on the order of 10-15ms for the
cheap scenarios (`touch`, `asset-edit`) and a few tens of ms for
`vertebra-edit`; treat a change smaller than that as noise, and re-run before
crediting anything under about 5% to a code change.

## Second section: converging in 4 passes vs. 5

The rookery recently dropped from 5 introspection-convergence passes to 4 via
two call sites in `_lib/template.typ` (waterline, not this repository): a
lexical `handle:` binding on `#idea` that spares a pass reading
`state("rheo-handle")`, and folding `citations-as-ideas` down to `BIBTEX.all`
directly instead of wrapping it in a closure that recomputes `_claimed-keys`.
Reverting both on a second copy, `/tmp/bench-rookery-5pass`, and confirming
with `--iterations`:

```
5-pass copy:  5 convergence iteration(s) — iter(1) 2.8s, iter(2) 1.2s, iter(3) 21.8s, iter(4) 10.6s, iter(5) 364ms
4-pass copy:  4 convergence iteration(s) — iter(1) 3.0s, iter(2) 22.9s, iter(3) 10.8s, iter(4) 4.7s
```

`just perf-watch` on the 5-pass copy:

```
cold: 20400ms —   20.444855431s  INFO 858 page(s), 29.7 MB in 20.4s (+2 asset(s)) — typst-compile 20.1s, packages 106ms, plugin-write 77ms
scenario=touch runs_ms=251,235,233 median_ms=235
scenario=vertebra-edit runs_ms=981,965,971 median_ms=971
scenario=asset-edit runs_ms=243,246,243 median_ms=243
```

Side by side (medians, ms):

| scenario | 5-pass | 4-pass |
|---|---|---|
| touch | 235 | 235 |
| vertebra-edit | 971 | 903 |
| asset-edit | 243 | 238 |

The two cheap scenarios (`touch`, `asset-edit`) are unchanged either way,
because neither trips the `#idea`/citation code paths the two call sites
touch; `vertebra-edit`, which edits a page that does mint content through
those paths, drops by about 70ms (~7%) going from 5 passes to 4 — a real but
modest win on this project, well short of the ~430ms a full pass removed from
the middle of the loop would suggest, which says most of `vertebra-edit`'s
cost is elsewhere in the compile.

## Third section: a fourth scenario, `note-edit`

Recorded 2026-10-08. `vertebra-edit`'s `index.typ` mints no notes, so the
harness never measured the largest per-edit cost on this project: an edit to
a vertebra that mints one note per `==` section. Added `scenario=note-edit`,
editing `writing/weeknotes/26w37.typ` the same way `vertebra-edit` edits
`index.typ` — appending a numbered comment so each run's bytes are new. The
new line in the output below is `scenario=note-edit`.

```
watch-bench: project=/tmp/bench-rookery rheo=0.6.4 date=2026-10-08
watch-bench: vertebra=/tmp/bench-rookery/index.typ asset=/tmp/bench-rookery/static/kermodeStrangeNature2026.slides.pdf
cold: 37300ms —   37.347625841s  INFO 1768 page(s), 41.0 MB in 37.3s (+2 asset(s)) — typst-compile 36.3s, copy-globs 610ms, plugin-write 136ms
scenario=touch runs_ms=1800,2500,2400 median_ms=2400
scenario=vertebra-edit runs_ms=5700,3500,4500 median_ms=4500
scenario=asset-edit runs_ms=1600,1600,1400 median_ms=1600
scenario=note-edit runs_ms=15300,17000,14100 median_ms=15300
```

Page count (1768) and the other three scenarios' shape are up from the
2026-09-25 section because the rookery itself grew in the meantime; compare
`note-edit` against future runs, not against `vertebra-edit`'s absolute
numbers here. Machine load was elevated during this run (another process
compiling concurrently), so treat every figure in this run as an upper bound.

## Fourth section: byte-identical saves skip the rebuild

Recorded 2026-12-09. `rheo watch` now hashes the bytes of each path in a
change set and drops those equal to the last bytes it saw for that path, so a
`touch`, a `:w` on an unmodified buffer, or an editor rewriting identical
bytes fires no rebuild and no browser reload. The first save of a path after
start-up still rebuilds once, since there is nothing to compare against.
`scenario=touch` therefore changed from a latency to an assertion: one
priming touch (which rebuilds), then three touches that must fire nothing
within `WATCH_BENCH_TOUCH_QUIET` (5s) — it reports `skipped-rebuild=yes`.

Two harness fixes landed with it, both because the bench no longer matched
current rheo and the rookery:

- A narrowed rebuild (`[watch] narrow = true`, as the rookery sets) logs only
  `narrowed: N vertebra(e) ...` with no `in <dur>` summary line, so the old
  grep never saw it. Its time is now the log's uptime stamp on that line
  minus the stamp on the batch's `files changed` line.
- `asset-edit` picked an arbitrary PDF the rookery's `rheo.toml` does not
  copy, which the watcher ignores. It now prefers `nest/blog/static`, and
  `note-edit` looks in `nest/weeknotes` (the rookery moved it).

Run on a fresh copy of the rookery (2440 pages), release build from this
checkout. The old `touch` figure is the last recorded one (2026-10-08, 1768
pages, loaded machine), not a re-measure; the other scenarios' old figures
are likewise from that run and were taken against a different asset and a
smaller project, so only `touch` is a meaningful before/after.

```
cold: 28700ms
scenario=touch skipped-rebuild=yes
scenario=vertebra-edit runs_ms=282,283,292 median_ms=283
scenario=asset-edit runs_ms=487,471,460 median_ms=471
scenario=note-edit runs_ms=7000,1391,1272 median_ms=1391
```

`note-edit`'s first run (7s) pays the first-sighting rebuild of a note that
mints pages plus a cold narrowed cache; later runs are 1.3-1.4s.
