---
id: rh-bundled-tinymist-prunes-its-old-2dab807d
short-id: 2da
title: Bundled tinymist prunes its old extractions
created-at: 2026-12-26T15:58:49+01:00
priority: 2
labels:
- austringer
- feat-lsp-bundled-tinymist
deps: []
closed: true
closed-at: 2026-12-26T16:05:12+01:00
---
## Problem

With the `bundled-tinymist` feature, `rheo lsp` extracts the embedded tinymist to `<cache dir>/rheo/tinymist/<version>-<hash>/tinymist[.exe]` (`crates/cli/src/lsp/tinymist.rs`, `rg -n 'fn extracted' crates/cli/src/lsp/tinymist.rs`). Each rheo release with a different tinymist adds another ~78 MB directory, and nothing ever removes the old ones.

## Steps

1. After a successful extraction (or when reusing the current one), remove sibling directories under `<cache dir>/rheo/tinymist/` whose name is not the current `<version>-<hash>`. Ignore errors removing them (another rheo may still be running an old copy; on Windows its exe is locked): log at `debug!` and carry on.
2. Keep it inside the `bundled` module; the feature-off build must not touch the cache.
3. Unit test with a temp cache dir: two stale sibling dirs and the current one; after extraction only the current one remains.

## Verify

`cargo test -p rheo --features rheo/bundled-tinymist` needs `RHEO_BUNDLED_TINYMIST`; if you cannot provide a tinymist binary, run the new unit test against the module's pruning function directly with the feature off and say so. `cargo clippy -p rheo --all-targets -- -D warnings` clean.

Touches: crates/cli/src/lsp/tinymist.rs