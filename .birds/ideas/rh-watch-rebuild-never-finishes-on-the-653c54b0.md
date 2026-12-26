---
id: rh-watch-rebuild-never-finishes-on-the-653c54b0
short-id: '65'
title: Watch rebuild never finishes on the rookery soak with core 0.2.2
created-at: 2026-12-26T17:08:52+01:00
priority: 2
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T17:26:41+01:00
---
## Problem

With the rookery soak fixture repinned to `@rookery/core:0.2.2` / `@rookery/search:0.2.3`, `rheo watch` gets stuck partway through the soak. It logs `INFO files changed, recompiling` about every 1.5 s and never logs a `wrote`, `narrowed:` or `full rebuild:` line. The harness panics at `tests/src/helpers/devserver.rs:223` ("no new rebuild line within 60s").

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

History, all from 2026-12-26:
- First seen before rookery's two bind fixes (488, 7b5) landed: the stuck step was `Retitle n02a`.
- An earlier bird (affc) then saw the soak PASS once, with 488 landed and 7b5 possibly still in flight. It closed as "cannot reproduce".
- Now it reproduces every time with the rookery nest's current core 0.2.2, which has 488, 7b5 and 6b3 (per-target `page-link:` binds):
  - seed 1 stalls at step 5;
  - seeds 2 and 3 stall after 12 and 8 rebuilds.
  - The same happens with 6b3 reverted, so 6b3 did not cause it.
- Both runs log `ligaments harvest dropped malformed node(s) dropped=6` at startup. That may be related.

A scratch copy of rheo with the repin already done is at `/tmp/austringer/aad796fa/rheo` (target/ may be built), with logs `soak.log`, `s2.log`, `s3.log`, `base.log` beside it. Reuse it, or make your own scratch copy.

## Steps

1. Reproduce small: in the scratch copy, run `RHEO_SOAK_SEED=1 RHEO_SOAK_STEPS=5 RUST_LOG=rheo=debug ROOKERY_DIR=/home/lox/code/_tangled/fcl.ohrg.org/rookery RHEO_BIN=<scratch>/target/debug/rheo cargo test --test watch_narrow_rookery_soak -- --ignored --nocapture`. Note which edit step stalls.
2. Find what the watch loop is doing during the stall:
   - Does each "files changed" come from a real file event? Log the changed paths at debug. Check for rheo's own output, or the soak harness, writing inside a watched directory, which would make a self-triggering loop.
   - Or does a compile start and get restarted or cancelled each time before it finishes?
   - Or does the narrowed fixpoint never settle?
   Read the watch loop in `crates/cli/src/lib.rs` (`run_watch`) and `Build::rebuild` / `narrow_one_plugin` in `crates/core/src/build.rs`.
3. Freeze the project tree as it stands at the stalled step (copy it out), then run `rheo compile` on it once. Does it finish, and with errors?
4. Track down the 6 dropped malformed ligament nodes: which page and key, and whether rookery emits them (`_attach`/`_bind` with a non-string page). The harvest is in `build.rs`.
5. Fix what rheo owns, with a regression test. Report rookery-owned causes with anchors. Do not edit rookery. Do not land the fixture repin.

## Touches

Touches: crates/cli/src (watch loop), crates/core/src/build.rs — only where rheo is at fault

## Verify

1. With the repin in a scratch copy only, the soak passes for seeds 1, 2 and 3. If it fails, the report names the rookery cause with anchors.
2. `cargo fmt --check && cargo clippy --all-targets -- -D warnings` is clean. Use `just lint`, which supplies a stub for the bundled-tinymist feature.