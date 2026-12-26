---
id: rh-soak-hangs-on-core-0-2-2-at-retitle-n02a-affce8a2
short-id: aff
title: Soak hangs on core 0.2.2 at Retitle n02a
created-at: 2026-12-26T16:32:48+01:00
priority: 2
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T16:36:23+01:00
---
## Problem

With the rookery soak fixture repinned to `@rookery/core:0.2.2` and `@rookery/search:0.2.3` (both unreleased in the rookery checkout), the soak stops at step `Retitle n02a`. `rheo watch` logs `INFO files changed, recompiling` again and again (about every 1.5–4 s) and never logs `wrote`/`narrowed`/`full rebuild`. The harness panics after 60 s (`tests/src/helpers/devserver.rs:223`). The earlier steps behave as they do on 0.2.1.

Seen 2026-12-26. The log was at `/tmp/austringer/bd46c060/soak022.out` (it may be gone). Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

This matters because rookery's bind fixes land in core 0.2.2, and the soak is how they get checked end to end.

## Steps

1. Repin the fixture (`tests/cases/watch_narrow_rookery/content/**` and the inline sources in `tests/tests/watch_narrow_rookery_*.rs`) to core 0.2.2 / search 0.2.3, in the flight only.
2. Reproduce: `cargo build -p rheo`, then in `tests/` run `ROOKERY_DIR=/home/lox/code/_tangled/fcl.ohrg.org/rookery RHEO_BIN=<flight>/target/debug/rheo RUST_LOG=rheo=debug cargo test --test watch_narrow_rookery_soak -- --ignored`.
3. Find out why the rebuild never finishes. Candidates: a compile error the watch loop swallows; a fixpoint that never settles (`Build::narrow_one_plugin`, round limit); the watch loop re-triggering itself. Also run `rheo compile` on the scenario's tree as it stands at that step.
4. If rheo is at fault (a hang, a swallowed error, a fixpoint that never stops), fix it, with a test. If rookery 0.2.2 is at fault, report it with anchors and do not edit rookery.
5. Do not land the repin. Revert it before banking. The fixture stays on the released versions.

## Touches

Touches: crates/core/src/build.rs or crates/cli/src (watch loop), only if rheo is at fault

## Verify

1. Either rheo's fix plus a test, or a report naming the rookery cause with anchors.
2. `cargo fmt --check && cargo clippy --all-targets -- -D warnings` is clean.