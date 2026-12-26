---
id: rh-narrowed-rebuilds-leave-pages-that-read-c1b90459
short-id: c1b
title: Narrowed rebuilds leave pages that read an edited page stale
created-at: 2026-12-26T16:22:48+01:00
priority: 2
labels:
- austringer
- human
deps: []
closed: false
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

## Decision needed (operator)

How to widen narrowing. Options:
(a) Track which vertebrae query which (Typst introspection dependencies) and re-render the dependents.
(b) Re-render every page that runs a bundle-wide query (`query`, `metadata-of`, backlinks) whenever any page's metadata or labels change.
(c) Fall back to a full rebuild whenever an edit changes a page's metadata or label set.

Once decided, remove `human`, add Steps and Verify (soak passes), and fly.

## Touches

Touches: crates/core/src/build.rs (narrowed path)