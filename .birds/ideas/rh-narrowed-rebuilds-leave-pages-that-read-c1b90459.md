---
id: rh-narrowed-rebuilds-leave-pages-that-read-c1b90459
short-id: c1b
title: Narrowed rebuilds leave pages that read an edited page stale
created-at: 2026-12-26T16:22:48+01:00
priority: 2
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T16:31:50+01:00
---
## Problem

The rookery soak scenario fails: in 12 of 25 steps (seed 1), the HTML from `rheo watch`'s narrowed rebuild differs from a full compile of the same tree. Seen 2026-12-26, after the soak was fixed so every step is a real edit. The steps that fail all log `narrowed: …`; every step that logs `full rebuild: …` has `diffs=0`.

Examples:
- `PostTitle p1` (log `narrowed: 1 vertebra(e) in 1 round(s) — posts:p1`): `posts-list.html` keeps the old title.
- `AddLink n04->n05a` (log `… — notes:n04`): `ideas/n05a.html` (the link target's backlinks) stays stale, and stays stale in later steps.
- `Retitle n03a` (log `… — notes:n03, everything, notes:n07`): `ideas/n05a.html` differs.

So the narrowed set misses pages that read another page's metadata, titles or labels through cross-vertebra queries: a list over post titles, or a link target's backlinks.

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`. Narrowing lives in `crates/core/src/build.rs` (`rebuild_observed` ~2501, `changed_bytes` ~893, and the narrowed path that picks the vertebrae to re-render).

Not yet checked: whether this predates today's byte-identical-skip change. Before that change, the soak's repeated same-bytes steps may have hidden it.

## Repro

```
cargo build -p rheo
cd tests && ROOKERY_DIR=/home/lox/code/_tangled/fcl.ohrg.org/rookery RHEO_BIN=$PWD/../target/debug/rheo \
  cargo test --test watch_narrow_rookery_soak -- --ignored
```

## Found after filing (2026-12-26)

rheo already tracks cross-vertebra dependencies explicitly. Pages declare them through the ligament attach/bind protocol (`docs/contract.md`, "Ligaments"), and `Build::narrow_one_plugin` re-renders the pages that bind a changed key. The contract says a page that reads metadata must place `rheo-metadata-bind(h)`, or `rheo-ligament-bind("rheo-meta:*")` when it reads every page's.

- `tests/cases/watch_narrow_rookery/content/posts-list.typ` calls `metadata-of("posts:pN")` three times and places no bind. Under the contract, its staleness is the fixture's bug.
- The stale backlinks match `docs/spikes/narrowed-vs-full.md` finding 5, which is owned by rookery: a target note binds `backlinks:<id>` but not the linking notes' `idea:`/`idea-body:` keys.

So "option (a)" can mean either of two things:
- (a1) fix the missing binds in the fixture and in `@rookery/core`, which keeps the explicit protocol;
- (a2) have rheo infer the dependencies automatically, replacing or backing up explicit binds. That is a larger design change.

## Decision (operator, 2026-12-26): a1

Keep the explicit ligament protocol. Fix the missing binds; do not make rheo infer dependencies.

## Steps

1. In `tests/cases/watch_narrow_rookery/content/posts-list.typ`, declare the dependency the contract asks for: `rheo-metadata-bind("posts:pN")` for each `metadata-of` read. Import it the way the contract says project code does (`#import "/typ/rheo.typ": rheo-metadata-bind`), or check how other fixtures under `tests/cases/` already do it.
2. Rerun the soak (Repro above). `PostTitle` steps should now show `diffs=0`.
3. For every step that still differs, find the cause. Read the diffed page's source and the `@rookery/core` code that renders it, under `$ROOKERY_DIR/packages/core/0.2.1/src/`, which is what the fixture pins. Name the key the stale page reads but never binds. Also check whether rookery's unreleased `core/0.2.2` already binds it. To test 0.2.2, repin the fixture to `@rookery/core:0.2.2` (and `@rookery/search:0.2.3`) in a scratch copy or temporarily, and do not land the repin.
4. Fix in this bird only what rheo owns: fixture binds and rheo code. Do not edit rookery. Report each rookery-owned cause as a downstream finding: file and anchor, the key that should be bound, and whether 0.2.2 already fixes it.
5. If the soak still fails only on rookery-owned causes, land the fixture fix anyway, and say so plainly in the report.

## Verify

1. The soak (Repro) shows `diffs=0` for every `PostTitle` step.
2. Every remaining diff is explained in the report as rookery-owned, with an anchor.
3. `(cd tests && cargo fmt --check && cargo clippy --all-targets -- -D warnings)` is clean.

## Touches

Touches: tests/cases/watch_narrow_rookery/content/** (binds), crates/core/ only if a rheo-owned cause turns up
