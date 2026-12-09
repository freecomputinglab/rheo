# Spike: keystroke latency under the two-child hybrid

**Verdict: NO, not per keystroke. On waterline's rookery the bundle child
takes a median of 9.1 s (worst 23.0 s) from `didChange` to its
`publishDiagnostics`, so a bundle recompile on every keystroke is not
affordable. The page child is: 80 ms median (116 ms worst) under tinymist,
plus 42 ms median to re-synthesize the page with `synthesize_for_lsp`. The
hybrid's per-keystroke cost is not "twice" anything. It is a page child about
two orders of magnitude cheaper than a bundle child. The page child can run
per keystroke. The bundle child has to be debounced to idle or save, and its
answer arrives seconds after the keystroke that caused it.**

That supports `docs/lsp/architecture.md`'s open question 4 ("debouncing plus
a cheaper per-file mode, not a different architecture"), with one
correction. The cheaper per-file mode already exists: it is the page child.
Debouncing is not optional polish. Without it, the bundle child's result is
nine seconds stale by the time it lands.

## The baseline

`docs/spikes/rookery-compile-profile.md` measured a cold rookery build at
"12s of `typst-compile` … Iterations 3 and 4 alone consume ~76% of the wall
time (9.03s of 11.9s)", for 807 HTML pages on a 12-core machine. Rookery has
grown since then. The flight's own `rheo compile --html` on a copy of it
today reports `2440 page(s), 50.2 MB in 29.1s … typst-compile 28.8s` on this
32-core machine. That is the cold number to set the bundle child's 37.2 s
warm-up beside, and the bird's own "warm edit about 10 s" is the number its
9.1 s keystroke matches.

## Conditions

- rheo: this flight's workspace, version 0.6.4, with the core LSP inline mode
  (`Build::synthesize_for_lsp`, see `docs/lsp/sys-inputs-free-injection.md`
  "As built") landed. Built `--release`.
- tinymist **0.15.12** (its Typst is the 0.15.1 fork), on `PATH`.
- Machine: `nproc` = 32. Times below are from this machine on one afternoon.
- Driver: `keystroke-latency/drive.py`, copied from
  `docs/lsp/spikes/dedicates/drive.py` and extended. Neither that file nor
  `docs/lsp/spikes/drive.py` was modified.
- Every tinymist compile ran with the HTML view: the page child with
  `exportTarget: "html"` and `--features html`; the bundle child with
  `exportTarget: "bundle"` and `--features bundle --features html` (see
  "tinymist findings" for why both).

### Projects

| project | how | vertebrae |
|---|---|---|
| small | `gen.py <dir> 10`: one directory of ten pages, each with three headings, a paragraph and a link to the next page's canonical label | 11 (ten pages plus an auto-index) |
| medium | `gen.py <dir> 200`: twenty directories of ten such pages | 220 |
| rookery | `/home/lox/code/waterline/rookery`, read-only. Every run used a `cp -r` copy (minus `build/`) in a scratch directory; nothing was written to waterline. | 826 in the bundle, 829 files synthesized |

The page edited on each project: `content/sec-00/page-001.typ` (small),
`content/sec-05/page-051.typ` (medium), `nest/blog/birdkeeping.typ`
(rookery, 13 kB, sixth in the bundle's include order).

### Re-synthesis: how it was timed

`keystroke-latency/bench/` is a throwaway binary outside the workspace, with
an empty `[workspace]` table of its own and no change to any `crates/`
`Cargo.toml`. It pulls `crates/cli/src/lsp/synth.rs` in verbatim through
`#[path]`, because `RheoProject` lives in the CLI's private `lsp` module, and
calls the public `rheo_core::Build::synthesize_for_lsp` directly.
`build.sh` pins it to the workspace's `Cargo.lock`. It times:

- `RheoProject::open`, three times;
- `RheoProject::synthesize` and `::synthesize_buffer` (the buffer grows one
  character per call), twenty times each;
- `Build::prepare`, three times;
- `Build::synthesize_for_lsp("html", <page>)` and
  `("html", "rheo_spine.typ")`, twenty times each. This is the third cost:
  every call re-runs package resolution and the spine scan.

### Round trip: how it was timed

One keystroke is one full-text `textDocument/didChange` inserting `x` after a
fixed anchor. The clock runs from sending it to the pinned main's next
terminal `tinymist/compileStatus` (`compileSuccess`/`compileError`, enabled
with `compileStatus: "enable"`). The driver also records the first
`publishDiagnostics` after the send. It lands at most 0.3 ms after the status
in every run, so the tables give the status time. Each keystroke is followed
by 0.3 s of idle time, so these are isolated keystrokes, not overlapped
typing. Twenty keystrokes per child per project.

- **Page child:** pinned main = the page's own path (a real file), with its
  `synthesize_for_lsp` text opened over it. rheo's `/typ/rheo.typ` and
  `/typ/metadata.typ`, which the page imports and which rheo normally serves
  from memory, are written to disk under the root as well.
- **Bundle child:** pinned main = `rheo_spine.typ`, `synthesize_for_lsp`'s
  bundle text, written to disk at the root. Every other file it reads is a
  real file too: the `/typ/` templates and the synthesized auto-index pages.

## Pinned mains were real files on disk, and so was everything else

`docs/lsp/spikes/tinymist-recompile-loop.md` established that the loop needs
a pinned main with no disk backing and a failing compile ("It can be
stopped … give the pinned main file a real (even empty) placeholder on
disk"). Every pinned main here is a real file. The driver refuses to start
otherwise. That turned out to be **necessary but not sufficient**.

A page child whose main is on disk, but whose imported `/typ/*.typ` exist
only as `didOpen` overlays, loops too, whenever its compile fails. The page
child's compile always fails, because a cross-page label does not exist in a
one-page compile. Measured on the small project's page child:

| `/typ/` templates | compiles while idle, ~5 s across 5 keystrokes |
|---|---|
| overlay only | 190 |
| real files on disk | 0 |

So an overlay-only **dependency** in a failing compile triggers the loop, not
only an overlay-only main. Every run below wrote every file tinymist reads to
disk, and each driver log records `idle compiles` between keystrokes. It is 0
in every run in this document. Without that, the numbers below would have
measured the loop, not the keystroke.

## Results

### Re-synthesis

| project | op | n | median ms | worst ms |
|---|---|---|---|---|
| small | `RheoProject::open` | 3 | 35.83 | 40.19 |
| small | `RheoProject::synthesize` | 20 | 0.14 | 0.27 |
| small | `RheoProject::synthesize_buffer` | 20 | 0.16 | 0.18 |
| small | `Build::synthesize_for_lsp` (page) | 20 | 0.28 | 36.81 |
| small | `Build::synthesize_for_lsp` (bundle) | 20 | 0.28 | 0.30 |
| medium | `RheoProject::open` | 3 | 39.71 | 43.20 |
| medium | `RheoProject::synthesize` | 20 | 0.62 | 0.75 |
| medium | `RheoProject::synthesize_buffer` | 20 | 0.64 | 0.72 |
| medium | `Build::synthesize_for_lsp` (page) | 20 | 2.99 | 41.86 |
| medium | `Build::synthesize_for_lsp` (bundle) | 20 | 3.03 | 3.07 |
| rookery | `RheoProject::open` | 3 | 53.15 | 89.57 |
| rookery | `RheoProject::synthesize` | 20 | 2.23 | 2.76 |
| rookery | `RheoProject::synthesize_buffer` | 20 | 1.75 | 2.03 |
| rookery | `Build::synthesize_for_lsp` (page) | 20 | 41.79 | 193.88 |
| rookery | `Build::synthesize_for_lsp` (bundle) | 20 | 42.01 | 57.38 |

`Build::prepare` itself is under 7 ms everywhere. Each project's worst
`synthesize_for_lsp` (page) is its first call, which also scans fonts.

**`RheoProject::open` cannot open rookery as it stands.** It hardcodes
`<root>/content` and reads no `rheo.toml`, so it applies neither
`[spine] exclude` nor the prelude. Rookery has no `content/` directory. The
rookery row was measured on a stand-in tree, built by `croot.py`: symlinks to
every `.typ` file the `exclude` globs and the prelude would leave. Even that
fails ("escape label `<nest:weeknotes.typ>` collides with another label"):
`nest/weeknotes.typ` sits beside a `nest/weeknotes/` directory, and the
auto-index `RheoProject` synthesizes for that directory claims the same
handle. The full build path handles this case. With `nest/weeknotes.typ`
dropped (799 files) it opens, and the row is that tree's.

**`synthesize_for_lsp` costs about 20 times `synthesize_buffer` on rookery
(42 ms against 1.8 ms)**, because it re-resolves packages and re-scans the
spine on every call (as "As built" says), and the gap grows with the
project. It also reads the page from disk: it has no buffer parameter, so
today it cannot synthesize the text an editor actually holds.

**Inline mode writes the whole spine into every page.** One rookery page's
synthesized text is 278 kB, almost all of it the `_rheo-spine` literal. The
829 synthesized files total 226 MB. Sending them as overlays took 2.3 s, and
the tinymist holding them sat at 3.2 GB RSS. The ordinary build stores the
spine once, on `sys.inputs`.

### tinymist round trip

| project | child | n | median ms | worst ms | best ms |
|---|---|---|---|---|---|
| small | page | 20 | 1.2 | 1.7 | 0.9 |
| small | bundle | 20 | 3.1 | 3.7 | 2.5 |
| medium | page | 20 | 2.2 | 2.8 | 1.5 |
| medium | bundle | 20 | 22.0 | 42.8 | 20.9 |
| rookery | page | 20 | 80.4 | 116.0 | 79.2 |
| rookery | bundle | 20 | 9112.0 | 22990.8 | 599.1 |

The rookery bundle child's 20 keystrokes, in order (ms): 10943, 599, 8673,
9159, 9003, 8875, 8919, 8864, 8987, 9993, 9359, 9131, 9081, 9075, 9507,
9094, 22991, 9360, 9371, 9496. Its warm-up, the first compile after pinning,
took 37.2 s. The second keystroke's 0.6 s is an outlier the log does not
explain; the rest sit between 8.7 and 10.9 s, apart from one 23 s spike.

Growth: from small to rookery, the page child goes from 1.2 ms to 80 ms. The
bundle child goes from 3 ms to 22 ms at 220 pages and to 9.1 s at 826. The
jump past medium is not from page count alone. Rookery's pages run real
templates and packages, and Typst's introspection loop dominates, as the
baseline profile found.

### What was compiled: success, failure, and the number that would have lied

tinymist reported `compileError` for every compile in this spike. For the
bundle target that status appears even when the only diagnostic is the
"bundle export is experimental" warning, as a one-line hand-written bundle
shows. So the status cannot tell success from failure here. The errors
tinymist did report show how far each compile got:

- **Page children** fail on a cross-page label (``label `<idea:…>` does not
  exist in the document``, and in the rookery page child also
  `<nest:dissertation>` from `template.typ`). That error is raised during
  introspection, after evaluation and layout of the page, so the page child
  numbers are whole compiles. A page compile never has the other pages'
  labels. This is the error `docs/lsp/diagnostics-source.md` expects the
  proxy to filter.
- **Bundle children** on small and medium report no errors. On rookery the
  bundle fails with ``label `<idea:gillian-rose-5v0>` occurs multiple
  times``, which is also an introspection error raised after the full layout.
  The flight's own `rheo compile` of the same tree raises no such error, so
  this one belongs to LSP mode (single pass, no ligaments, the template patch
  below), not to rookery. Either way, the 9.1 s is a whole compile.

**The number that would have lied: rookery's bundle child at 35 ms.**
Unpatched, rookery's `_lib/template.typ` reads the spine straight off
`sys.inputs.rheo-spine` (its `_spine-flat()`). Under tinymist that returns
`()`, and the empty list ends in `@rookery/bibtex`'s
``assertion failed: no `ReckoningEverythingBecomingEnvironmental2025` in the
bibliography`` at the 237th of 826 includes. That run gave a 35.3 ms median
(41.7 ms worst; `logs/rookery-unpatched.bundle.log`): an evaluation that
stops early, memoized up to the failing page. To get past it, the scratch
copy's `_spine-flat()` was rewritten to read inline mode's literal:

```typst
#import "/typ/rheo.typ": _rheo-spine as _lsp-spine
#let _spine-flat() = _lsp-spine("spine-flat")
```

This is exactly the gap "As built" names ("Authored marrow or package code
that reads `sys.inputs.rheo-context` directly is not rewritten"), and
rookery hits it. `@rookery/core` 0.1.1's `base.typ` reads
`sys.inputs.rheo-context` directly as well. It was left as it is: it raised
no error, but under the language server it takes its non-rheo path.

## tinymist findings that the proxy will have to handle

These came up only because the driver had to work around them. Each is a
fact about tinymist 0.15.12 that `rheo lsp` will run into too.

1. **The bundle child needs `exportTarget: "bundle"` and both features as
   separate flags.** With `exportTarget: "html"` the bundle fails at once
   ("setting the document format is only supported in the bundle target").
   With `--features bundle,html` passed as one `typstExtraArgs` value, html
   is not enabled. They must be `["--features", "bundle", "--features",
   "html"]`.
2. **tinymist drops overlays for files outside the last compile's
   dependencies.** Its log says `memory update: changed false` and no
   compile follows. Two effects showed up:
   - A keystroke on a medium page past roughly the 20th include
     (`sec-02/page-021` onwards) triggered **no recompile at all** in the
     bundle child, and the driver hung waiting for one. An edit inside the
     first two directories did trigger one. The driver's `--touch-main`
     works around it: after each edit it also changes the main (a trailing
     comment), which is always a dependency. Every bundle number above
     includes that second `didChange`.
   - On rookery, an overlay opened before the bundle child's first compile
     never reached it when that compile ran over raw files that fail early.
     `nest/admin.typ`'s overlay defines `todo` (from the prelude), but the
     bundle kept failing with `unknown variable: todo`, the error of the raw
     file on disk. Only a later `didChange` to admin itself took effect. The
     bundle child was therefore measured with every synthesized page written
     to disk in the scratch copy (`BUNDLE_ON_DISK=1` in `run.sh`), and only
     the edited page opened as an overlay. A real proxy cannot write
     synthesized text into the author's tree, so it needs another way to make
     tinymist accept these overlays.
3. **Opening files before pinning can swallow the pin's compile.** tinymist
   focuses and compiles a `didOpen`'d file. Pinning the same path afterwards
   compiles nothing and emits no status. The driver opens everything, pins,
   then changes the main once to force the first compile.

## Is the two-child design viable?

Yes, with the bundle child taken off the keystroke path:

- **Page child, per keystroke:** about 42 ms `synthesize_for_lsp` + 80 ms
  tinymist on rookery, which is affordable. With `synthesize_buffer`-class
  synthesis (1.8 ms) it would be about 80 ms. The re-synthesis half is the
  part rheo can shrink, by caching the prepared spine between calls and
  taking a buffer.
- **Bundle child, per keystroke:** 9.1 s median, 23 s worst on rookery. That
  is not affordable, and it cannot be hidden from someone typing at speed:
  keystrokes arrive faster than one compile finishes. It only works on a
  debounce (idle or save), as a background refresh of the cross-page answers
  (`<handle>` labels, `metadata-of`) that `docs/lsp/diagnostics-source.md`
  already routes to it. Those answers will lag the buffer by one compile.

The numbers support architecture.md's guess (debounce, plus a cheaper
per-file mode) and do not call for a different architecture. They also show
the bundle child's cost is Typst's own whole-project compile, about what
`rheo watch` pays for a warm edit (the bird's "about 10 s"). The proxy cannot
make that cheaper, only less frequent.

## Reproducing

Everything lives in `keystroke-latency/`. Scratch paths below are `$WORK`.

```bash
cd docs/lsp/spikes/keystroke-latency
bench/build.sh $WORK/target                 # throwaway binary, outside crates/
export WORK BENCH=$WORK/target/release/keystroke-bench
python3 gen.py $WORK/small 10 && ./run.sh small $WORK/small $WORK/small content/sec-00/page-001.typ 'Lorem ipsum'
python3 gen.py $WORK/medium 200 && ./run.sh medium $WORK/medium $WORK/medium content/sec-05/page-051.typ 'Lorem ipsum'

# rookery: a writable copy, a RheoProject stand-in tree, a package path
for e in /home/lox/code/waterline/rookery/*; do [ "${e##*/}" = build ] || cp -r "$e" $WORK/rk/; done
python3 croot.py /home/lox/code/waterline/rookery $WORK/rk-croot && rm $WORK/rk-croot/content/nest/weeknotes.typ
mkdir $WORK/pkgs   # rookery -> its [packages.rookery] checkout in ~/.cache/rheo/git, rheo -> ~/.local/share/typst/packages/rheo
INPUTS="cycle=26-27 theme=gruvbox-dark-soft" BUNDLE_ON_DISK=1 \
  ./run.sh rookery $WORK/rk $WORK/rk-croot nest/blog/birdkeeping.typ 'We need new ways' $WORK/pkgs $WORK/rk/fonts
# then apply the _spine-flat() patch above to $WORK/rk/_lib/template.typ and re-run
# drive.py for both children by hand (see logs/rookery.*.log headers for the arguments)
python3 summarize.py
```

`logs/` holds the raw output of the runs reported here: `*.analyzer.jsonl`
and `*.inline.jsonl` (one timing per line), and `*.page.log` /
`*.bundle.log` (one line per keystroke, the warm-up's errors, and a closing
JSON summary). `rookery-unpatched.*` are the runs before the template patch.
