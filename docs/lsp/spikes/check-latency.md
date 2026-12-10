# Spike: `Build::check` latency on waterline

**Verdict: a warm `check` with nothing changed costs 0.7 s, and a warm `check`
after a one-page edit costs 2.6 s to 11 s depending on the page, against 30 to
35 s for the first. Typst's process-global `comemo` cache already does most of
the work between checks, so `rheo lsp` is not paying the 29 s per save that
the cold number suggests. What it does pay, for an ordinary leaf page, is
about 11 s per save, and the narrowed-rebuild path `rheo watch` already has
(`rebuild_observed`) is the way to cut that. Recommendation: (iii).**

## What was measured

`crates/core/tests/check_latency.rs` (an ignored test, inert unless
`RHEO_CHECK_BENCH` names a project) prepares an HTML `Build` the way
`RheoProject::open` does, then times three calls of `Build::check` in one
process:

- (a) first check, empty buffers
- (b) second check, empty buffers
- (c) third check, with one page's text plus an appended line in `Buffers`

Run in release (`cargo test --release -p rheo-core --test check_latency --
--ignored --nocapture`) against a scratch copy of `/home/lox/code/waterline/rookery`
(863 `.typ` files, build output excluded, `[watch] narrow = true`,
`rheo.toml` version `0.6.4` matching the CLI, so no edit was needed). The
machine has 32 logical cores and was shared with other builds during the
runs. The test registers a minimal stand-in plugin named `html` because
`rheo-html` depends on `rheo-core` and so cannot be a dev-dependency of it;
`check` only compiles the bundle and never calls the plugin's `compile`, so
the stand-in differs from the real plugin only in its asset defaults. All runs
returned the same 3395 labels.

| Run | Edited page | (a) first | (b) second, no change | (c) third, one page edited |
| --- | --- | --- | --- | --- |
| 1 | `index.typ` | 30136 ms | 695 ms | 2584 ms |
| 2 | `index.typ` | 30296 ms | 702 ms | 2594 ms |
| 3 | `index.typ` | 34958 ms | 711 ms | 2614 ms |
| 4 | `nest/blog/a-comparison-of-elm-and-react.typ` | 29511 ms | 691 ms | 10982 ms |

Runs 1 to 3 are the three required repetitions on the default page (the first
`.typ` under the content directory, outside any `_` or `.` directory); the
third had the machine more loaded in its first check, which is the only
difference. Run 4 sets `RHEO_CHECK_PAGE` to a typical blog post, once,
because the default page turned out to be unrepresentative (below).

## What `comemo` already buys

- (a) to (b), 30 s to 0.7 s. A new `RheoWorld` is built every call, but Typst
  memoizes on the content of its inputs, not the world's identity, so an
  identical bundle compile is nearly a cache hit end to end. The 0.7 s left is
  what `check` does outside the compile: scanning the spine, resolving
  packages, building the world, and indexing 3395 labels.
- (b) to (c), a one-page edit. The edited page and everything that
  introspects it recompile; the rest hits the cache. The cost depends on how
  far the edit reaches. Editing the site `index.typ` costs 2.6 s. Editing a
  blog post costs 11 s, because rookery's cross-page queries (listings,
  backlinks, the introspection convergence passes that `rookery-compile-profile.md`
  found to dominate a build) see the changed page and relayout. The appended
  line is plain text, so a real edit that changes a title, a label or a
  heading would not be cheaper.

For comparison, `rheo watch` on the same kind of project spends about 0.9 s on
a vertebra edit (`docs/spikes/watch-bench-baseline.md`, 858 pages, median 903
ms), because it recompiles only the changed vertebra and reuses the others
through ligaments.

Caveats on the numbers. The warm figures assume the process stays alive and
`comemo` is not evicted between checks; the only eviction is
`evict_compile_cache`, called outside `check`, so `rheo lsp` is safe today but
would lose the warm numbers if it ever began to evict on a timer. The first
check is also the first check after `rheo lsp` starts, so a fresh editor
session waits 30 s or more once, whatever is chosen below.

## Options

(i) Nothing further. Sufficient only if 11 s per save on an ordinary page is
acceptable. The keystroke-latency spike already treats the bundle child as
debounced to save, so the result is stale by that long but the editor is not
blocked. This is defensible for small projects and not for a site like
waterline.

(ii) One long-lived world or cache in `ProjectChecker`. The numbers argue
against it: a fresh world already costs only 0.7 s on top of a warm cache, so
a kept world could save at most that. It would save more only if it held
Typst state that `comemo` does not (for example an incremental
introspection state), and Typst offers no such hook here. Cost: moderate,
since `RheoWorld` and the prepared spine would have to be made
updatable in place, for a gain under a second.

(iii) Drive checks through `rebuild_observed`. This is where the 11 s goes:
`check` compiles the whole bundle on every save, while the narrowed path
compiles the changed vertebra and its ligament dependents and reuses the rest,
at about 0.9 s on a comparable project. Cost: the largest of the three, and
not mechanical. `rebuild_observed` is a `&self` method on a `Build` that writes
output to disk and keeps narrowing state (`narrowed_outputs`, `narrowed_pruned`,
the ligament cache, `has_built`) that `check` deliberately avoids, since `check`
writes nothing and reads buffers in place of files. A narrowed check needs three
things: a way to run `narrow_one_plugin`'s fixpoint with `Buffers` applied and
the output discarded, a way to turn its result into a `DiagnosticReport` and
a `LabelIndex` (labels for the unchanged vertebrae must come from the previous
check, not a bundle that was not recompiled), and a fall-back to the full
`check` when narrowing declines (`NarrowMode`, the dependent-fraction threshold)
or when `rheo.toml`, the prelude or a package changes. Expect a flight or two
in `build.rs` plus tests, and it overlaps whatever else touches `build.rs`.

(iv) Something else the numbers point to. The 0.7 s floor on a no-op check is
mostly spine scan, package resolution and label indexing; it is small enough to
leave alone. The 30 s first check is a separate problem (a persistent
cross-process cache), and is out of scope here.

## Recommendation

Do (iii). The only option that changes the order of magnitude is not
recompiling the bundle, and rheo already has that machinery for `watch`.
Skip (ii): its ceiling is the 0.7 s the cache already leaves. Keep (i) as
the fallback for any project where narrowing is off, which is what the
fall-back path in (iii) gives for free. A follow-on bird is filed for (iii).

## Result: the narrowed path (`Build::check_in`)

Option (iii) is built. `Build::check_in(&mut CheckSession, &Buffers)` recompiles
only the pages that changed since the session's last check plus their ligament
dependents, through the same fixpoint `rheo watch` runs (`Build::chase`, now
shared by `narrow_one_plugin`). It writes nothing and touches none of the
`Build`'s narrowing state: the ligament cache, the previous diagnostics and
labels, and the file stamps live in the `CheckSession` that `ProjectChecker`
owns, so `rheo watch` is unchanged. Diagnostics and labels of the pages that
did not recompile are the previous check's; the recompiled pages' replace
theirs. It compiles in full (as `check` does) on the first check, with
`[watch] narrow = false`, and when the change touches `rheo.toml`, the
prelude, marrow, a file that is not a page, or the set of pages.

Same machine, release build, the same scratch copy of waterline and the edited
page `nest/blog/a-comparison-of-elm-and-react.typ` as run 4 above (the machine
was less loaded, so the full figure is lower than run 4's 10982 ms):

| Check | Time |
| --- | --- |
| `check`, third (one page edited) | 6850 ms |
| `check_in`, first check of a session (full) | 722 ms (comemo already warm in-process) |
| `check_in`, same edit, narrowed (1 round, 1 page) | 1359 ms |

Both return the same 3395 labels. The 1.4 s is the floor of the 0.7 s spine
scan, package resolution and world build, plus the one page.
