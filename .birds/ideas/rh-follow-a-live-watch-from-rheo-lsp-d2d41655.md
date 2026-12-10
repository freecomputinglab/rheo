---
id: rh-follow-a-live-watch-from-rheo-lsp-d2d41655
short-id: d2
title: Follow a live watch from rheo lsp
created-at: 2026-12-10T10:27:29+01:00
priority: 3
labels:
- feat-watch-lsp-handoff
deps:
- blocked-by:rh-write-check-results-from-rheo-watch-673122f6
closed: true
closed-at: 2026-12-10T10:50:30+01:00
---
## Problem

When an author runs `rheo watch` (the dev server) alongside an editor, `rheo lsp` still runs its own full project checks. That is a second ~46 s compile on waterline's rookery, competing with the watch for CPU. The watch now writes its results after every build into the project's check directory:
- `labels.json` (the label cache; `CacheKey` in `crates/core/src/label_cache.rs`);
- `diagnostics.json` (already-converted LSP diagnostics keyed by `file://` URI; `check_files::read_diagnostics`);
- a heartbeat marker, `watch.json` (`check_files::WatchMarker::is_live`).

All three live in `crates/core/src/check_files.rs`. Confirm with `rg -nF 'pub fn is_live' crates/core/src/check_files.rs` and `rg -nF 'fn write_check_results' crates/cli/src/lib.rs`; if either is missing, stop and report.

This bird makes **the language server follow a live watch**: while a watch is live it runs no checks of its own, and loads the watch's results whenever they change.

## Decision (already made)

1. **A follower thread.** When `EditorSession::initialize` opens a project, spawn one thread that every **1 s**:
   - computes `live = WatchMarker::is_live(&dir)`, where `dir = check_files::check_dir(project config)`, computed once at spawn;
   - stores `live` in a shared `Arc<AtomicBool>` held by `EditorSession` as `watch_live`;
   - if live, compares the mtimes of `labels.json` and `diagnostics.json` with those it last loaded. If either changed (or nothing has been loaded yet), it loads both and sends `Checked` on the same `done: Sender<Checked>` channel that `ProjectChecker` uses, so `publish_checks` publishes them unchanged:
     - labels: `CacheKey::for_project(project, &Buffers::default())?.read()`, turned into a `LabelIndex` with `cache.merge(LabelIndex::default(), &Buffers::default())`, which keeps only labels whose file is unchanged on disk;
     - diagnostics: `read_diagnostics(&dir).unwrap_or_default()`.

   Add a `pub(crate) fn from_watch(diagnostics: ByUri, labels: Option<LabelIndex>) -> Checked` constructor in `crates/cli/src/lsp/diagnostics.rs`; `Checked`'s fields are private.

   Thread lifetime: it exits when sending on `done` fails, i.e. when the receiver is gone. Otherwise it lives for the process.
2. **Gate the language server's own checks** while `watch_live` is true:
   - `check_open_pages` returns early without calling `checker.check(...)`;
   - `progress_begin` returns `None`, so no progress opens that would never end.
3. **Hand back when the watch stops.** When the follower sees `live` go from true to false, it does nothing further. The next `didOpen` or `didSave` runs the language server's own check as before, because the gate is open again. Document this in a comment.
4. **Unsaved buffers.** While the watch is live, rheo's own diagnostics reflect saved files only, because the watch compiles disk. Put this in the module or field doc. tinymist's per-page diagnostics still follow the buffer.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'fn initialize(&mut self, params: Option<&Value>)' crates/cli/src/lsp/proxy.rs`: where the project is opened, and where `seed_labels` and `ProjectChecker::open` are called. Spawn the follower here.
- `rg -nF 'fn check_open_pages' crates/cli/src/lsp/proxy.rs`: the single place checks are requested. Gate it here.
- `rg -nF 'fn progress_begin(&self, message: &Value) -> Option<Value>' crates/cli/src/lsp/proxy.rs`: gate it too.
- `rg -nF 'done: Sender<Checked>,' crates/cli/src/lsp/proxy.rs`: the `EditorSession` field. Clone it for the follower.
- `rg -nF 'pub struct Checked' crates/cli/src/lsp/diagnostics.rs`: add `from_watch` beside it.
- `rg -nF 'pub fn checked(' crates/cli/src/lsp/diagnostics.rs`: `ProjectView::checked`. A `Checked` with `labels: Some` marks the project indexed. That is correct for watch results, since they come from a real compile.
- `rg -nF 'fn progress_begins_once_per_check_in_flight' crates`: the existing proxy.rs progress test. Use it as the model for the gating test.

## Steps

1. Add `Checked::from_watch`.
2. Add a `watch_live: Arc<AtomicBool>` field to `EditorSession`, initialised to false in the constructor, and the follower, preferably in a new module `crates/cli/src/lsp/follow.rs` declared in `crates/cli/src/lsp/mod.rs`. Give it a pure, testable function, e.g. `fn poll_once(dir, project, last: &mut Option<(SystemTime, SystemTime)>) -> (bool, Option<Checked>)`, called by the thread loop.
3. Gate `check_open_pages` and `progress_begin`.
4. Tests:
   - `follow.rs`, on a temp project dir:
     - no marker gives `(false, None)`;
     - a fresh marker plus files gives `(true, Some(_))` on the first poll and `(true, None)` on the second with unchanged files;
     - touching `diagnostics.json` gives `Some` again;
     - a stale marker (mtime set 10 s back with `File::set_modified`) gives `(false, None)`.
   - `proxy.rs`: with `watch_live` set true, `progress_begin` on `didOpen` returns `None`, and `check_open_pages` sends no check. The existing tests show how to observe this.

## Non-goals

- Do not change the watch side (`crates/cli/src/lib.rs`) or `check_files.rs`.
- No `notify` dependency: poll.
- Do not merge watch diagnostics with the language server's own `rheo` diagnostics; replace them, as `ProjectView::checked` already does.
- Do not try to restart checks automatically when the watch dies.

## Verify

- `cargo test -p rheo --lib lsp::follow` passes.
- `cargo test -p rheo --lib lsp::proxy` passes.
- `just lint` and `just test` pass.

Touches: crates/cli/src/lsp/follow.rs, crates/cli/src/lsp/mod.rs, crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/diagnostics.rs