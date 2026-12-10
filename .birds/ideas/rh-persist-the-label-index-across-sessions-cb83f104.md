---
id: rh-persist-the-label-index-across-sessions-cb83f104
short-id: cb
title: Persist the label index across sessions
created-at: 2026-12-10T09:27:52+01:00
priority: 3
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T09:30:38+01:00
---
## Problem

Each time the editor starts `rheo lsp` on a large project, go-to-definition, hover, completion and workspace symbols for **template-minted labels** stay empty until the first full project check lands. Template-minted labels are those like `idea:gammelli-daniele`, produced by `#person(<gammelli-daniele>, ...)`. On waterline's rookery, that first check takes about 47 s.

At initialize, the syntax-scan seed only finds literal markup labels and page handles: about 1,000 of the 3,418 the compiled index holds. The study `docs/lsp/spikes/cold-check.md`, section "2. A persisted label index", measured that persisting the compiled index costs about 5 ms to write and about 1 ms to read, for a 427 KB file. It recommended exactly the design below; read that section for background.

## Decision (already made)

Persist the last accepted compiled `LabelIndex` to `<build dir>/.rheo-check/labels.json`, and merge it into the seed at initialize.

- **Format:** JSON via `serde`/`serde_json`. `serde` with the derive feature is already a dependency of `crates/core`; add `serde_json = { workspace = true }` to `crates/core/Cargo.toml` if core lacks it. Do not derive serde on `LabelIndex`, `CompiledLabel` or `Handle` themselves. Define flat cache types in a **new module** `crates/core/src/label_cache.rs`:
  - `LabelCache { format: u32 /* = 1 */, rheo_version: String /* env!("CARGO_PKG_VERSION") */, config_hash: u64, prelude_hash: u64, files: BTreeMap<String /* project-relative path */, u64>, labels: Vec<CachedLabel> }`
  - `CachedLabel { name: String, page: Option<String>, file: String, start: usize, end: usize }`
- **Hash:** a hand-written 64-bit FNV-1a over the bytes, as a small private fn in `label_cache.rs`. It must be deterministic across builds; do not use `DefaultHasher`, whose output may change between Rust versions.
  - `config_hash` hashes the text of `<root>/rheo.toml`.
  - `prelude_hash` hashes the text of the `[spine] prelude` file, or `0` if there is none. Find how the prelude path is resolved with `rg -n 'prelude' crates/core/src/reticulate/spine.rs` and `crates/core/src/build.rs` (e.g. `virtual_spine` near `let prelude_path = virtual_spine` in build.rs).
  - **Known limitation, accepted:** package changes are not hashed. Stale minted labels last only until the first check lands. Document this in the module doc.
  - `files` maps every distinct `site.file` among the cached labels to the hash of the text **the check compiled**: the open buffer's text from the `CheckRequest`'s buffers when present, otherwise the file on disk.
- **Write:** in `ProjectChecker::run` in `crates/cli/src/lsp/diagnostics.rs`, right after a check whose labels are accepted (`labels: (!failed).then_some(labels)`, i.e. not failed), build a `LabelCache` from the index and write it. Write to a temp file in the same dir, then rename, so a crash never leaves half a file. Failures only `warn!`; never fail the check. `Build::check_in` itself must stay write-free: a test in build.rs asserts that check writes nothing.
- **Build dir:** `rheo_core::output::OutputConfig::new(&project.root, rheo_core::build::resolve_build_dir(project, None)?)` then `.dir_for_plugin(".rheo-check")`. That gives `<build>/.rheo-check`, the same base `rheo compile` uses, defaulting to `<root>/build`. Check the exact public paths with `rg -n 'pub fn resolve_build_dir|pub fn dir_for_plugin' crates/core/src`.
- **Load and merge:** in the `seed_labels` thread in `crates/cli/src/lsp/proxy.rs`, after `LabelIndex::scanned(...)`, read the cache. If the file is missing or unreadable, or `format`, `rheo_version`, `config_hash` or `prelude_hash` mismatch, use the scanned index unchanged. Otherwise:
  - keep each cached label whose `file`'s **current** hash (open buffer text if open, else disk) equals the cached hash;
  - add every scanned label whose site file is **not** one of those kept files;
  - first occurrence by name wins, cached first.

  Feed the result through `ProjectView::seed` as now. It must NOT mark the project indexed: `seed` already has those semantics, so the missing-label diagnostics filter keeps waiting for a real check.
- Add to core the constructor the merge needs: `LabelIndex::from_labels(labels: Vec<CompiledLabel>) -> Self` (first duplicate wins, matching the struct's doc), in `crates/core/src/labels.rs` next to `pub fn get`.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'labels: (!failed).then_some(labels),' crates`: `ProjectChecker::run` in `crates/cli/src/lsp/diagnostics.rs`. `request.buffers` and `root` are in scope there, and `build: &Build` gives `build.project()`.
- `rg -nF 'fn seed_labels(&self, project: &RheoProject)' crates`: proxy.rs. Its spawned thread scans, then calls `view.lock().seed(labels)`. The open buffers are already collected into `buffers`.
- `rg -nF 'pub fn get(&self, name: &str) -> Option<&CompiledLabel>' crates`: `impl LabelIndex` in `crates/core/src/labels.rs`.
- `rg -nF 'pub mod parser;' crates/core/src/lib.rs`: add `pub mod label_cache;` to the module list there.

## Steps

1. Create `crates/core/src/label_cache.rs` (module doc, types, FNV-1a, `from_index`, `merge`, `read`, `write`), with unit tests:
   - a round trip through `write` and `read`;
   - a header mismatch returns the scanned index;
   - a changed file hash drops that file's cached labels and keeps its scanned ones;
   - an unchanged file keeps its minted label (e.g. `idea:x`), which the scan lacks;
   - write uses a temp file plus rename.
2. Add `LabelIndex::from_labels`.
3. Write the cache from `ProjectChecker::run`, and add a diagnostics.rs test that a clean project's check leaves `build/.rheo-check/labels.json` behind. Model it on `a_clean_project_has_no_diagnostics_and_keeps_its_labels` (`rg -nF 'fn a_clean_project_has_no_diagnostics_and_keeps_its_labels' crates`).
4. Merge at seed time in `seed_labels`.

## Non-goals

- Do not persist diagnostics.
- Do not set `indexed` from the cache.
- Do not change `Build::check_in`/`check`, label siting, completion ranking or references.
- No XDG or global cache location.

## Verify

- `cargo test -p rheo-core --lib label_cache` passes.
- `cargo test -p rheo --lib lsp::diagnostics` passes, with the new test.
- `cargo test -p rheo-core --lib` passes, including the existing "check writes nothing" test.
- `just lint` and `just test` pass.

Touches: crates/core/src/label_cache.rs, crates/core/src/lib.rs, crates/core/src/labels.rs, crates/core/Cargo.toml, crates/cli/src/lsp/diagnostics.rs, crates/cli/src/lsp/proxy.rs