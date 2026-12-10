---
id: rh-ignore-lsp-support-files-in-rheo-watch-2bdd29de
short-id: '2'
title: Ignore LSP support files in rheo watch
created-at: 2026-12-10T11:04:00+01:00
priority: 2
labels:
- feat-watch-lsp-handoff
deps: []
closed: true
closed-at: 2026-12-10T11:05:26+01:00
---
## Problem

When `rheo lsp` opens or closes a project, it writes and later deletes support files under `<project root>/.rheo/lsp/`, such as `.rheo/lsp/typ/metadata.typ` and `.rheo/lsp/typ/rheo.typ`. A running `rheo watch` sees those changes and does a **full rebuild**. Its log says `full rebuild: non-vertebra file changed: <root>/.rheo/lsp/typ/metadata.typ`.

On waterline's rookery, with a warm cache, that is about 0.65 s of wasted work, and it writes no output. It happens every time an editor opens or closes a project while the dev server runs. Nothing the build reads lives under `<root>/.rheo/lsp/`: those files are inputs only for the language server's tinymist child.

## Decision

In the watch's path classifier, ignore every path under `<project root>/.rheo/lsp/`, exactly as paths under the build directory are ignored. Only that subdirectory: do not ignore all of `<root>/.rheo/`.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'canonical_path.starts_with(build_dir)' crates/core/src/assets/watch.rs`: one hit, in `fn classify(path, project, build_dir, asset_spec) -> Option<Relevance>` (~477). Add the new exclusion right after the build-dir block. Handle both the canonicalized path and the non-canonical fallback, as that block does. `project.root` is the project root.
- `rg -n '#\[test\]' crates/core/src/assets/watch.rs`: the test module after `classify` (~546 onwards). Existing tests call `classify` with `project.root.join("build")`; use them as the model.

## Steps

1. Compute `let lsp_support = project.root.join(".rheo").join("lsp");` (and its canonical form when it exists) and return `None` for paths under it.
2. Add tests: `<root>/.rheo/lsp/typ/metadata.typ` classifies as `None`, and a page under the content dir still classifies as relevant.

## Non-goals

- Do not change any other exclusion or classification.
- Do not touch `crates/cli`.

## Verify

- `cargo test -p rheo-core --lib assets::watch` passes, with the new test.
- `just lint` and `just test` pass.

Touches: crates/core/src/assets/watch.rs