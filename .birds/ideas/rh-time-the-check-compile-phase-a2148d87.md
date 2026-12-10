---
id: rh-time-the-check-compile-phase-a2148d87
short-id: a2
title: Time the check compile phase
created-at: 2026-12-10T09:27:52+01:00
priority: 1
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T09:29:24+01:00
---
## Problem

`RUST_LOG=rheo=debug` shows no Typst compile phase for an LSP project check. `Build::check_in`'s full path calls `world.compile_bundle()` outside `Build::timed`, so a 47 s cold check logs only the roughly 0.2 s of phases around it. The same is true of the compile inside `check_round`. Found by the study `docs/lsp/spikes/cold-check.md` (section "Follow-ups", third item).

## Decision

Wrap both compiles in the existing phase timer under the existing `TYPST_COMPILE` phase name, exactly as the build path already does for its own compile.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -n 'pub fn check_in\(' crates/core/src/build.rs`: `Build::check_in`. Find its `compile_bundle()` call.
- `rg -n 'fn check_round' crates/core/src/build.rs`: find its compile call.
- `rg -n 'TYPST_COMPILE' crates/core/src`: the phase constant and an existing call site wrapped in `timed`. Copy that call shape exactly.
- `rg -nF 'ONE FIELD NAME AND ONE UNIT' crates/core/src/build.rs`: the doc comment explaining the `phase=<name> ms=<n>` convention.

## Steps

1. Wrap the `compile_bundle()` call in `check_in`'s full path, and the compile in `check_round`, with the same `timed(phase::TYPST_COMPILE, || ...)` (or whatever the existing call-site shape is).
2. No behaviour change. Add no new phase names.

## Non-goals

- Do not change what is compiled.
- Do not add timing anywhere else.
- Do not touch `crates/cli`.

## Verify

- `cargo test -p rheo-core --lib check_in` passes (existing tests).
- `just lint` and `just test` pass.

Touches: crates/core/src/build.rs