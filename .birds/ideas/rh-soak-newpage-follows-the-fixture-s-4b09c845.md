---
id: rh-soak-newpage-follows-the-fixture-s-4b09c845
short-id: 4b
title: Soak NewPage follows the fixture's rookery version
created-at: 2026-12-26T17:27:31+01:00
priority: 1
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T17:30:59+01:00
---
## Problem

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

1. `tests/tests/watch_narrow_rookery_soak.rs` `fn new_page` (~377) hardcodes `#import \"@rookery/core:0.2.1\"`. A repin of the fixture to a new core then leaves NewPage on the old version, and the build fails with `asset path collision: output 'rookery/core/core.css' would be written by both …/core/0.2.2/… and …/core/0.2.1/…`. That cost two debugging rounds on 2026-12-26.
2. `tests/src/helpers/devserver.rs` `fn edit_and_wait_for_rebuild` (~196) waits the full 60 s and then panics with "no new rebuild line", even after `rheo watch` has logged `rebuild failed` (it logs that now, since `run_watch` stopped swallowing rebuild errors).

## Steps

1. Give the rookery scenarios one shared source for the core version. Read it from the fixture (e.g. the `@rookery/core:<v>` in `tests/cases/watch_narrow_rookery/content/lib.typ`, or whichever file every page imports), or keep one `const ROOKERY_CORE` in a shared helper. Have `new_page`, and any other inline `@rookery/…` sources in `tests/tests/watch_narrow_rookery_*.rs`, use it. Do not change the pinned versions (core 0.2.1 / search 0.2.2).
2. In `edit_and_wait_for_rebuild`, fail fast: if the watch log shows a new `rebuild failed` line after the edit, panic at once with that line rather than waiting out the timeout.

## Touches

Touches: tests/tests/watch_narrow_rookery_soak.rs, tests/tests/watch_narrow_rookery_*.rs (inline sources), tests/src/helpers/devserver.rs, tests/src/helpers/scenario.rs (if the shared version lives there)

## Verify

1. `rg -n 'rookery/core:0\.2\.1' tests/tests` finds at most the single shared definition.
2. `(cd tests && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --test watch_narrow)` passes.
3. With `ROOKERY_DIR=/home/lox/code/_tangled/fcl.ohrg.org/rookery`, `cargo test --test watch_narrow_rookery_smoke -- --ignored` passes.