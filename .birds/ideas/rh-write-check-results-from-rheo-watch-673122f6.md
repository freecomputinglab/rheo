---
id: rh-write-check-results-from-rheo-watch-673122f6
short-id: '67'
title: Write check results from rheo watch
created-at: 2026-12-10T10:27:29+01:00
priority: 3
labels:
- feat-watch-lsp-handoff
deps:
- blocked-by:rh-add-the-shared-check-file-layer-bac03e79
closed: true
closed-at: 2026-12-10T10:31:44+01:00
---
## Problem

`rheo watch` and `rheo lsp` each compile the whole project independently: about 46 s cold each on waterline's rookery, running concurrently when an author keeps the dev server and an editor open. The shared file layer in `crates/core/src/check_files.rs` (`check_dir`, `WatchMarker`, `write_diagnostics`) and `crates/core/src/label_cache.rs` (`CacheKey`) already exists. Check it with `rg -nF 'pub fn check_dir' crates/core/src/check_files.rs`; if it is missing, stop and report. This bird makes **the watch write its results** there, for the language server to load in a later change.

## Decision (already made)

In `run_watch` (`crates/cli/src/lib.rs`):

1. **The check directory.** Compute `let check_dir = rheo_core::check_files::check_dir(build.project())` once. A `ConfigChanged` event rebuilds `build`, so recompute it there.
2. **Heartbeat.** Spawn a thread that calls `WatchMarker::write(&dir)` immediately and then every `check_files::HEARTBEAT`, logging failures at `debug!`. Stop it and call `WatchMarker::remove(&dir)` when `run_watch` returns, via a guard struct with `Drop` that sets an `AtomicBool` stop flag and removes the marker. A crash simply leaves a marker that goes stale after `STALE_AFTER`.
3. **Results after each build.** After the initial build, after each `FilesChanged` rebuild (unless `build.rebuild_skipped()` is true for that rebuild) and after each `ConfigChanged` rebuild:
   - Call `build.check_in(&mut session, &rheo_core::buffers::Buffers::default())`, with `session: rheo_core::check_session::CheckSession` kept across rebuilds in `run_watch` (`CheckSession` derives `Default`). Reset it to `Default` on `ConfigChanged`.
   - `check_in` is the language server's own check routine. It reuses Typst's in-process cache, so after the watch's own compile it is mostly cache hits, and it narrows to changed pages like the language server does. It returns `(DiagnosticReport, LabelIndex)`.
   - Write the labels with `CacheKey::for_project(build.project(), &Buffers::default())` then `.write(&labels, &Buffers::default())`, but only when the report has no errors. That is the same rule as `persist_labels` in `crates/cli/src/lsp/diagnostics.rs`.
   - Write diagnostics with `check_files::write_diagnostics(&dir, &by_uri)`, where `by_uri` comes from a new `pub(crate) fn lsp_diagnostics_by_uri(root: &Path, report: &DiagnosticReport) -> BTreeMap<String, Vec<Value>>` in `crates/cli/src/lsp/diagnostics.rs`. It converts with the existing private `RheoDiagnostics` using a `CheckRequest` whose `buffers` and `uris` are empty and whose `trigger` is the `file://` URI of `<root>/rheo.toml`, so diagnostics without a position land on the manifest.
   - Log the elapsed time at `info!` as `"wrote check results for the language server"` with `elapsed_ms`.
   - Errors from `check_in` or the writes are logged at `warn!` and never stop the watch.
4. Run step 3 on the watch's own thread, after the rebuild report is printed, so the browser reload is never delayed by it.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'fn run_watch(' crates/cli/src/lib.rs`: `run_watch` (~779), the whole watch session.
- `rg -nF 'let initial_result = compile_and_report' crates/cli/src/lib.rs`: the initial build.
- `rg -nF 'fn rebuild_and_report(' crates/cli/src/lib.rs`: the `FilesChanged` rebuild helper (~734).
- `rg -nF 'WatchEvent::ConfigChanged => {' crates/cli/src/lib.rs`: the config arm. It replaces `build` with a new prepared build.
- `rg -nF 'pub fn rebuild_skipped(&self) -> bool' crates/core/src/build.rs`: true when a rebuild was skipped as byte-identical.
- `rg -nF 'pub fn check_in(' crates/core/src/build.rs`: `Build::check_in(&self, session, buffers) -> Result<(DiagnosticReport, LabelIndex)>`.
- `rg -nF 'struct RheoDiagnostics' crates/cli/src/lsp/diagnostics.rs` and `rg -nF 'fn convert(&self' crates/cli/src/lsp/diagnostics.rs`: the converter to reuse. `pub struct CheckRequest` sits in the same file; read its fields there.
- `rg -nF 'fn persist_labels' crates/cli/src/lsp/diagnostics.rs`: the existing label write in the language server, for the no-errors rule.

## Steps

1. Add `lsp_diagnostics_by_uri` to diagnostics.rs, with a unit test: a report with one positioned error yields it under its file's `file://` URI, and a spanless one lands under the `rheo.toml` URI. Model it on `a_broken_buffer_is_reported_on_its_own_uri_in_utf16_columns` (`rg -nF 'fn a_broken_buffer_is_reported_on_its_own_uri_in_utf16_columns' crates`).
2. Add the heartbeat guard and the post-build write to `run_watch`, as decided.
3. Factor the post-build write into one function, e.g. `fn write_check_results(build: &Build, session: &mut CheckSession)`, called from the three sites. Unit-test it on a tiny temp project; the test helpers in diagnostics.rs (`project(...)`) or build.rs show how to make one. It must leave `.rheo-check/labels.json` and `.rheo-check/diagnostics.json` behind.

## Non-goals

- Do not change the language server (`crates/cli/src/lsp/proxy.rs`); a later change reads these files.
- Do not change `Build::check_in`, `rebuild_observed` or the dev server's reload behaviour.
- No new dependencies.

## Verify

- `cargo test -p rheo --lib write_check_results` passes, along with the new diagnostics test (`cargo test -p rheo --lib lsp::diagnostics`).
- `just lint` and `just test` pass.
- Manual and optional: `cargo run -- watch <some small project> --html`, then confirm `<project>/build/.rheo-check/watch.json` exists and its mtime keeps moving while the watch runs.

Touches: crates/cli/src/lib.rs, crates/cli/src/lsp/diagnostics.rs