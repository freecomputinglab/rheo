# Spike: the cold first check on waterline

**Verdict: the cold first check on waterline costs 46 to 48 s on this
machine, and almost all of it is Typst: rheo's own phases add up to under
0.25 s. About three quarters of the compile is Typst's five-pass
introspection loop, with passes 3 and 4 alone taking 70 to 78% of it. The
rest, about 12 s, is evaluation before the loop begins. `comemo` cannot be
kept across processes, so the wait itself can only be shortened by a
long-lived process, or by the project needing fewer passes. What rheo can do
cheaply is make the wait useful. The compiled label index is 0.4 MB and
takes under 6 ms to write and about 1 ms to read back, so the last check's
index can answer label features at `initialize`, against a syntax seed that
today finds only 170 of 3418 labels. Compiling the opened page on its own
first costs about 8 s, against 47 s for the whole bundle, and its own
diagnostics are exact whenever the page binds no ligament. Recommendation:
persist the label index (follow-up 1), and check the opened page first
(follow-up 2). Do not build a daemon yet.**

## What was measured

`crates/core/tests/check_latency.rs` is the ignored benchmark from
`check-latency.md`, extended in place. It is still inert without
`RHEO_CHECK_BENCH`. After the original runs it now times, in the same
process:

- `Build::prepare`, and the phase timings `Build::take_timing` accumulates.
  These are the same `phase=<name> ms=<n>` values that `RUST_LOG=rheo=debug`
  prints (the convention is the doc comment on `Build::timed` in
  `crates/core/src/build.rs`).
- an evicted check: `evict_compile_cache(0)` empties every `comemo` cache,
  then `Build::check` runs again. This is the cold first check without a new
  process, and it matched the real first check to within 1 to 5%. It is then
  run once more with `typst_timing` enabled, and the convergence iterations
  are read off it with `ConvergenceScanner`, the reader behind
  `rheo compile --iterations`.
- `LabelIndex::scanned` over every page, which is the syntax scan behind
  `EditorSession::seed_labels` in `crates/cli/src/lsp/proxy.rs`.
- the compiled `LabelIndex` written to a file, one tab-separated line per
  label (name, page, file, byte range), then read back into a name-keyed map.
- the opened page alone, cold. `comemo` is evicted, and then a new edit to
  the page goes to `Build::check_in` on the session from the earlier checks.
  That session still holds the last check's ligaments, so the check narrows
  to the one page and compiles it against an empty cache.

Run with `RHEO_CHECK_BENCH=<copy> RHEO_CHECK_PAGE=nest/blog/a-comparison-of-elm-and-react.typ
cargo test --release -p rheo-core --test check_latency -- --ignored
--nocapture`, against a scratch copy of `/home/lox/code/waterline/rookery`
with its build output excluded. The copy has 871 `.typ` files, 847 of them
pages, and 3418 compiled labels. Its `rheo.toml` (version `0.6.4`,
`[watch] narrow = true`) was used unchanged, and its `@rookery` packages
resolved from `/home/lox/code/_fcl/rookery`. Typst is 0.15.0 and `comemo`
is 0.5.1.

The machine is a different one from `check-latency.md`'s: an AMD Ryzen 5
7640U with 12 logical cores and 60 GB of RAM, shared with other cargo builds
during both runs. The load average was 3 to 9. That is why the first check
here is 46 to 48 s, against the 30 s `check-latency.md` measured on 32
cores. The project has also grown a little since then (3418 labels, against
3395).

| Measurement | Run 1 | Run 2 |
| --- | --- | --- |
| first check, cold | 46701 ms | 47979 ms |
| second check, nothing changed | 1060 ms | 1027 ms |
| third check, one page edited (`check`) | 12031 ms | 15333 ms |
| `check_in`, same edit, narrowed | 1981 ms | 3195 ms |
| evicted check | 46302 ms | 50369 ms |
| evicted check, instrumented | 49318 ms | 70625 ms |
| opened page alone, evicted, with ligaments | 7697 ms | 8338 ms |
| syntax scan of 847 pages | 64 ms, 170 labels | 73 ms, 170 labels |
| label file, 3418 labels, 427410 bytes: write / read | 3.8 ms / 1.1 ms | 5.8 ms / 1.3 ms |

Run 2's instrumented check ran while another build loaded the machine, so its
absolute figures are high. Its proportions agree with run 1's.

## 1. Where the time goes

rheo's own phases in the cold check:

| Phase | Run 1 | Run 2 |
| --- | --- | --- |
| `packages` | 152 ms | 146 ms |
| `fonts` | 49 ms | 49 ms |
| `spine-scan` | 9 ms | 10 ms |
| `mould` | 4 ms | 4 ms |
| `marrow` | 0 ms | 0 ms |

`Build::prepare` itself takes under 1 ms. `check_in`'s full path does not
time its compile under `typst-compile`: it calls `world.compile_bundle()`
directly rather than through `Build::timed`. The convergence scan is
therefore what breaks the compile down:

| Iteration | Run 1 | Run 2 |
| --- | --- | --- |
| iter (1) | 5.2 s | 5.4 s |
| iter (2) | 4.3 s | 5.9 s |
| iter (3) | 16.5 s | 27.3 s |
| iter (4) | 9.4 s | 17.4 s |
| iter (5) | 1.4 s | 1.0 s |
| sum | 36.8 s of 49.3 s | 57.0 s of 70.6 s |

This is the same shape `docs/spikes/rookery-compile-profile.md` found earlier on a
`rheo compile`. Iterations 3 and 4 dominate: 70% of the
loop in run 1 and 78% in run 2, against 76% then. Iteration 5 is only the
check that the result has stabilized. The project still needs every pass
Typst allows (`MAX_ITERS = 5`). The whole compile is about four times longer
than in that spike, because there is far more source (871 `.typ` files,
against 146 then) and half as many cores.

The 12.5 to 13.6 s left outside the loop is mostly evaluation. `compile_impl`
in `typst-0.15.0/src/lib.rs` evaluates the main module, which means every
page and the packages and templates they import, before the first
`iter (1)` scope opens. The only other cost on top of the compile is rheo's
work after it (`LabelIndex::from_bundle`, `Build::harvest`, building the
world), and the warm no-change check bounds that at 1.1 s. That puts Typst
evaluation at about 11 s, inferred from what is left over rather than timed
directly.

## 2. A persisted label index

**Cost.** Writing all 3418 labels in a plain line format takes 3.8 to 5.8
ms and makes a 427 KB file. Reading it back and keying it by name takes 1.1
to 1.3 ms. `LabelIndex` and its parts (`CompiledLabel`, `LabelSite`,
`Handle`, in `crates/core/src/labels.rs`) derive no `serde` traits today, but
every field is a string, a path or a byte range, so a derive or a
hand-written line format are both trivial. The cost is negligible next to
the 64 to 73 ms syntax scan that already runs at initialize.

**What it buys.** The seed at initialize finds 170 literal markup labels
plus one handle label per page (about 1,000 together, since `seed_labels`
passes each page's handle and the benchmark does not). The compiled index
has 3418. Everything a template or package mints, such as `idea:x`, is
missing from the seed until the first check lands 47 s later. A persisted
index would answer go-to-definition, hover and completion for all of them
immediately.

**Where it lives.** It should live under the project's resolved build dir,
`resolve_build_dir` in `crates/core/src/build.rs`, which defaults to
`<root>/build`, for example `build/.rheo-check/labels`. That is next to the
existing `.rheo-bundle.typ` debug artifact. It should not go in `rheo.toml`'s directory or in an XDG cache: the build
dir is per project, `rheo clean` already owns it, and deleting it is the
obvious reset. `Build::check` currently writes nothing (the test
`check must write nothing` near the end of `build.rs` asserts it), so the
file should be written by `ProjectChecker` in `crates/cli/src/lsp/diagnostics.rs`
after a check whose labels it accepts, not by `Build::check_in`.

**Invalidation.** The file needs a header and a stamp per file:

- a format version and the rheo version. A mismatch discards the file.
- a hash of `rheo.toml`, of the prelude and of the resolved package set
  (names and versions, from `PackageIndex`). A change to any of them can mint
  or remove labels on every page, so a mismatch discards the whole index.
- one content hash per page and per included file whose labels it holds.
  This covers files edited while the editor was closed, or by `jj` or a pull.
  For a page whose hash differs, its labels are dropped and replaced by that
  page's syntax scan, which is what the seed does today. A size and mtime
  stamp, as `Stamps` in `crates/core/src/check_session.rs` uses, is cheaper
  but would drop every label after a checkout that touches mtimes. A hash
  of 871 small files is a few milliseconds.

**Can stale sites mislead?** Only in narrow ways, if the rules above hold. A
dropped page falls back to the syntax seed, so byte ranges are only ever
served for files whose content matches the hash. What can still be wrong is
a label minted on page A by code in page B, when B was edited while the
editor was closed. A's entry still points at a site that is right as text
but stale as a fact, for example a renamed `idea:x` that B no longer mints.
That lasts until the first check lands, and completion or go-to-definition
offering a label that no longer exists is a mild failure. The persisted
index must not set `ProjectView`'s `indexed` flag, though. That flag lets the
missing-label filter in `diagnostics.rs` (`MissingLabel::is_false`) hide
tinymist's "label does not exist" errors, and a stale index would hide real
ones. `ProjectView::seed` already has those semantics: it fills labels
without marking the project indexed, so the persisted index can go through
the same door.

**Diagnostics too?** Persisting the last `DiagnosticReport` is equally cheap
in principle, but less useful and riskier. Publishing an error that was
fixed while the editor was closed is worse than publishing nothing for 47 s,
and the progress indicator already covers the wait. If it is done, publish
only diagnostics whose file hash still matches, and mark them stale, for
example by their `source`. It is optional, and is not among the follow-ups.

## 3. The opened page first

The bundle model does not make this impossible, because rheo already compiles
subsets of the bundle. `Build::check_round` (called from `check_narrowed`)
moulds only a subset of vertebrae with `mould_subset`
(`crates/core/src/reticulate/mould.rs`) (through
`Build::subset_inputs`), splices marrow in full, and feeds the rest of the
project's cross-page data in as `sys.inputs.rheo-ligaments`. What a cold
start lacks is not the mechanism but those ligaments. A page that *binds* a
ligament key (a listing, backlinks, anything that reads other pages) sees
nothing for it in a subset compile without them, and its diagnostics and
labels can be wrong.

Measured with the ligaments present: the opened page compiled alone against
an evicted cache takes 7.7 to 8.3 s, against 46 to 50 s for the whole
bundle. Most of that is shared evaluation (packages, templates, marrow) that
the full compile then reuses through `comemo`, so running the page first
adds less to the full check than its own 8 s.

Without ligaments there are two honest choices:

- Use the page's own harvest. A subset compile returns that page's `binds`
  (`VertebraLigaments::binds` in `build.rs`), so rheo knows after the fact
  whether the page read any other page. If its `binds` is empty, its
  diagnostics and labels are exactly what the full compile will report, and
  can be published at once. If not, they are held back, or published as
  provisional, until the full check lands.
- Persist the ligaments with the label index. The `binds` sets are plain
  strings and persist trivially, which tells rheo before compiling whether the
  opened page is ligament-free. The attached values cannot be persisted in
  general. They are opaque `typst::foundations::Value`s, and while `Value`
  implements `Serialize`, its `Deserialize` cannot rebuild `Content`, which
  comes back as a dictionary, or functions and other types, which are
  serialized through `repr()` (`typst-library-0.15.0/src/foundations/value.rs`).
  A page that binds a key whose value is content would compile against the
  wrong value. So persisted values are not worth the risk, but persisted
  `binds` sets are a cheap hint.

Pages are not narrowed by order anywhere today: `check_in` compiles in full
whenever the session has no baseline (`check_narrowed` declines with "no
previous check to narrow from"). A first check that runs the opened pages'
subset round, publishes the ligament-free ones, then runs the full compile
is a change in `Build::check_in` and `ProjectChecker::run`, not in Typst.

## 4. Cross-process Typst caching

Confirmed: `comemo` state cannot outlive the process. Every memoized function
gets a `static __CACHE: comemo::internal::Cache` (generated by
`comemo-macros-0.5.1/src/memoize.rs`). It is a `LazyLock<RwLock<CacheData>>`
holding a `CallTree` of live Rust outputs (`comemo-0.5.1/src/memoize.rs`):
`Content`, introspectors, layouted frames, all full of `Arc`s. None of it
implements `serde`, and the keys are SipHash-128 hashes that include
`TypeId`s (`hash_any` in `comemo-0.5.1/src/hash.rs`), which Rust does not
promise are stable across builds. Spans in those outputs hold `FileId`s,
which Typst interns per process. There is no hook to dump or load the cache,
and Typst 0.15.0 offers no incremental state of its own outside `comemo`.

So a warm cache across editor restarts means a process that outlives the
editor. A rough estimate of a daemon shared by `rheo lsp` and `rheo watch`:

- **What it saves.** The 47 s, but only on a restart while the daemon is
  still alive and the project has not changed much. The first start of the
  day still pays it in full. `rheo lsp` and `rheo watch` running together
  would share one cache instead of paying twice, in time and in memory.
- **What it costs.** A socket per project (under the build dir or
  `$XDG_RUNTIME_DIR`), a request protocol for `check_in` and for `watch`'s
  rebuilds, serialized `DiagnosticReport` and `LabelIndex` results (the
  latter needed for follow-up 1 anyway), spawning and finding the daemon,
  idle shutdown, refusing a daemon of another rheo version, and deciding who
  owns `comemo` eviction (`evict_compile_cache`, which `watch` calls between
  rebuilds and `check-latency.md` warns would cost the LSP its warm numbers).
  `Build` keeps narrowing state for `watch` that `check_in` deliberately does
  not share, so one `Build` serving both is a design question of its own.
  Several flights at least, touching `crates/cli` throughout, and a new
  failure mode (a stuck or stale daemon) to support.

That is not worth building before follow-ups 1 and 2, which take the
restart wait from silence to useful in a few days' work.

## 5. A cheaper cold compile

The phase breakdown leaves rheo little to cut:

- rheo's own phases are about 0.2 s of 47 s. Nothing to gain.
- The compile is a single `typst::compile` of the bundle, and its cost is
  iterations 3 and 4 (26 to 45 s) plus evaluation (about 11 s). Converging
  one pass sooner would save iteration 4, 9 to 17 s, or 20 to 25% of the
  check. Which construct forces the fifth pass is in rookery's content and
  templates, not in rheo, as `rookery-compile-profile.md` already concluded.
  `rheo compile --iterations` now reports the count in one line, so bisecting
  it is cheap, but it is waterline's work, not rheo's.
- `check` compiles HTML because it prefers the `html` plugin. It needs
  diagnostics and labels, not documents, but the bundle target has to
  realize every page for introspection to converge, so a cheaper target
  would not skip the expensive passes.
- Worker threads sat about 60% idle between iterations in the earlier
  profile. That scheduling lives in `typst` and `typst-realize` upstream.

The one rheo-side possibility is whether rheo's own injected context (marrow,
ligament plumbing, per-page `rheo-context`) adds a pass. That is not
established, and an A/B of `--iterations` on a small project with and
without ligament use would settle it. It is a question rather than a
recommended change.

## Options

(i) Nothing further. The progress indicator makes the 47 s visible. Label
features stay at the syntax seed's 1,000-odd labels until the check lands.
Acceptable for small projects, poor for waterline, where most labels are
minted.

(ii) Persist the label index (section 2). It costs milliseconds and a few
hundred kilobytes, and gives all 3418 labels at initialize, stale only in the
narrow cases above. It does not shorten the wait or give diagnostics.

(iii) Check the opened page first (section 3). Its diagnostics arrive in
about 8 s instead of 47 s when it binds no ligament. It costs a subset round
before the full compile on the first check, mostly reused by it.

(iv) A long-lived daemon (section 4). It is the only way to keep `comemo`
warm across restarts, and it helps only while it lives. Large and new
operational surface.

(v) Fewer convergence passes (section 5). Worth 20 to 25% of every cold
compile, `rheo compile` included, but the cause is in the project's own
Typst, so it belongs to waterline.

## Recommendation

Do (ii) and (iii), in that order. (ii) is small, independent and fixes the
most visible gap, label features on minted labels, at once. (iii) gives the
page being edited its diagnostics in a sixth of the time, and its ligament
check reuses the `binds` sets (ii) can also persist. Skip (iv) for now. Its
benefit is limited to restarts within a daemon's lifetime, and its cost is a
second architecture. Revisit it if `rheo lsp` and `rheo watch` running
together on large projects becomes the normal setup. Leave (v) to waterline,
with `--iterations` as the instrument.

## Follow-ups

**Persists the last check's label index for the next session.** After a
check whose labels `ProjectChecker` accepts, write the `LabelIndex` to
`<build dir>/.rheo-check/labels`. Include a header with a format version, the
rheo version, and hashes of `rheo.toml`, the prelude and the resolved package
set, plus one content hash per file holding labels. At `initialize`, load it
and feed it through `ProjectView::seed` (never setting `indexed`). Discard it
when the header mismatches, and replace any page whose hash moved with its
syntax scan. Needs `serde` derives, or a line format, on `LabelIndex`,
`CompiledLabel`, `LabelSite` and `Handle`.

**Checks the opened pages before the whole bundle on a cold start.** When
`Build::check_in` has no baseline, first run a subset round
(`check_round` / `subset_inputs`) over the open pages with empty ligaments.
Publish the diagnostics and labels of the pages whose harvested `binds` is
empty, then run the full compile as today. About 8 s against 47 s on
waterline. Optionally persist each page's `binds` set alongside the label
index, so the decision can be made before compiling.

**Times the full check's compile under `typst-compile`.** `check_in`'s full
path calls `world.compile_bundle()` outside `Build::timed`, so
`RUST_LOG=rheo=debug` shows no compile phase for a check, only the 0.2 s
around it. Wrapping it (and `check_round`'s compile) under
`phase::TYPST_COMPILE` makes the cold check's breakdown readable without the
benchmark. Small and independent.
