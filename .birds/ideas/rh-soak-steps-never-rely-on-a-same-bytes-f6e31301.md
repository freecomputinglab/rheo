---
id: rh-soak-steps-never-rely-on-a-same-bytes-f6e31301
short-id: f6
title: Soak steps never rely on a same-bytes rewrite
created-at: 2026-12-26T16:11:21+01:00
priority: 1
labels:
- austringer
- fix-package-asset-resolution
deps: []
closed: true
closed-at: 2026-12-26T16:22:18+01:00
---
## Goal

No step of the rookery soak scenario expects a rebuild from rewriting a file with bytes rheo has already seen.

## Facts

Paths are relative to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`.

- rheo's watch loop now skips byte-identical rewrites of a file it has already read: `Build::changed_bytes` (`crates/core/src/build.rs` ~893) and `rebuild_observed` (~2501).
- `tests/tests/watch_narrow_rookery_soak.rs` ~208, `fn body_word_pair`: its doc says "Reapplying the same pair to the same note a second time is harmless: `Step::replace` rewrites the already-swapped text unchanged". A second application is now a same-bytes write, so it fires no rebuild. A step that then expects a rebuild line (`Expect::...`) would wait and time out.
- The structure test hit the same thing in `revert_to_start`'s last step and was fixed by appending an idempotent trailing comment to `content/search.typ` (`tests/tests/watch_narrow_rookery_structure.rs` ~355). Follow that precedent.
- `tests/src/helpers/devserver.rs` `wait_for_edit` (~141) re-writes the same bytes on retry. That still works: the retry is for an edit the watcher missed, so rheo's last-read bytes are the old ones. Leave it.
- The soak test is `#[ignore]`d and needs a rookery checkout: run with `ROOKERY_DIR=/home/lox/code/_tangled/fcl.ohrg.org/rookery`. Build rheo once (`cargo build -p rheo` at the repo root) and set `RHEO_BIN=<repo>/target/debug/rheo` to avoid cargo lock waits. Inside a flight, use the flight's own target dir.

## Steps

1. Read the soak scenario's step generator and find each step that can apply the same edit to a file twice and still expects a rebuild.
2. Make such a step a real change: toggle between the two words of the pair (swap back when already swapped), or append a counter-bearing comment. Update `body_word_pair`'s doc to match.
3. If no step can repeat an edit while expecting a rebuild, change no code. Correct the doc comment only, and say so in the report.

## Touches

Touches: tests/tests/watch_narrow_rookery_soak.rs

## Verify

1. `(cd tests && ROOKERY_DIR=… RHEO_BIN=… cargo test --test watch_narrow_rookery_soak -- --ignored)` passes.
2. `(cd tests && cargo fmt --check && cargo clippy --all-targets -- -D warnings)` is clean.