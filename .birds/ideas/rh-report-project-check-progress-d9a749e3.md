---
id: rh-report-project-check-progress-d9a749e3
short-id: d
title: Report project-check progress
created-at: 2026-12-10T08:58:49+01:00
priority: 3
labels:
- fix-lsp-waterline
deps:
- blocked-by:rh-resolve-label-literals-to-minted-labels-86b6d298
closed: true
closed-at: 2026-12-10T09:09:35+01:00
---
## Problem

While rheo's project check runs, the editor gets no sign that anything is happening. On a large project the first check takes about 30 seconds: waterline's rookery has about 870 `.typ` files, and a cold check there takes 30 to 46 s. Label go-to-definition, hover and completion stay empty until that check lands, and nothing tells the author to wait. The only `window/showMessage` the proxy sends warns about a project that cannot open. `rg -n 'progress' crates/cli/src/lsp` finds no `$/progress` or `workDoneProgress` code.

## Decision (already made)

Use LSP work-done progress, which Neovim surfaces as `LspProgress` / `vim.lsp.status()` and which statuslines and fidget-style plugins display:

1. In `initialize`, read the editor's `capabilities.window.workDoneProgress` (bool, default false) into a new `EditorSession` field `work_done_progress: bool`. Read it the same way `dynamic_watch` is read.
2. On the editor's `initialized` notification, when `work_done_progress` is true and a project is open, send the editor a `window/workDoneProgress/create` **request** with id `"rheo-progress-create"` and params `{"token": "rheo-check"}`. Model it exactly on `watch_registration`, the proxy's existing `client/registerCapability` request, and swallow its response the same way `is_watch_registration_response` does, so tinymist never sees it.
3. When a check is requested (on `didOpen` / `didSave`, the same condition as `check_on_open_or_save`), send `$/progress` with `{"token": "rheo-check", "value": {"kind": "begin", "title": "rheo", "message": "checking the project"}}`. Send it only if progress is enabled, a checker exists, and no progress is currently open.
4. When a finished check is published, send `$/progress` with `{"token": "rheo-check", "value": {"kind": "end"}}` if a progress is open, then mark it closed. `ProjectChecker` sends one `Checked` only when its queue empties (a newer request replaces the pending one), so one begin is matched by one end.
5. The "progress is open" flag must be visible to both the stdin pump thread (begin) and the `publish_checks` thread (end). Put it in `ProjectView` as `progress_open: bool`. `ProjectView` is already shared between those threads as `Shared<ProjectView>` (`self.view`).

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'dynamic_watch: bool,' crates`: `EditorSession` field in `crates/cli/src/lsp/proxy.rs` (~190). Add `work_done_progress: bool` beside it. It is initialized to false in the constructor next to `dynamic_watch: false,`.
- `rg -nF 'didChangeWatchedFiles/dynamicRegistration' crates`: inside `fn initialize(&mut self, params: Option<&Value>)` (proxy.rs ~224). Read `/capabilities/window/workDoneProgress` the same way, just after it.
- `rg -nF 'const WATCH_REGISTRATION_ID' crates`, `rg -nF 'fn watch_registration(&self, message: &Value)' crates`, `rg -nF 'fn is_watch_registration_response' crates`: the pattern to copy (proxy.rs ~310 to 336).
- `rg -nF 'if EditorSession::is_watch_registration_response(&message)' crates`: the stdin pump in `run_on` (proxy.rs ~95). Swallow the create response here too.
- `rg -nF 'let registration = editor_session.lock().watch_registration(&message);' crates`: the stdin pump, after `page_message`. Add the create request and the begin notification here, sent with `answers.send(...)` the way `registration` is.
- `rg -nF 'fn check_on_open_or_save' crates`: proxy.rs ~282. Reuse its method/uri condition, ideally through a small shared helper, for deciding when to send begin.
- `rg -nF 'fn publish_checks<O: Write + Send + ' crates`: proxy.rs. Inside `for checked in checked`, after sending `view.checked(checked)`'s messages, send the end notification if `view.progress_open`, then clear it.
- `rg -nF 'pub struct ProjectView' crates`: `crates/cli/src/lsp/diagnostics.rs` (~285). Add `progress_open: bool` (it derives `Default`, which gives false). Add small `pub` methods to set, take or clear it rather than making the field public.
- `rg -nF 'fn registration_is_sent_only_to_a_client_that_can_register' crates`: proxy.rs test module (~1200). This is the model for the new tests.

## Steps

1. Add the `work_done_progress` field and read it in `initialize`.
2. Add `const PROGRESS_CREATE_ID: &'static str = "rheo-progress-create";`, `const PROGRESS_TOKEN: &'static str = "rheo-check";`, `fn progress_create(&self, message: &Value) -> Option<Value>` (modelled on `watch_registration`) and `fn is_progress_create_response(message: &Value) -> bool`.
3. Add `fn progress_begin(&self, message: &Value) -> Option<Value>`. It returns the begin notification when the condition in Decision 3 holds, and sets `progress_open` through `self.view.lock()`.
4. Wire both into the stdin pump next to the watch-registration code, and swallow the create response.
5. Add the end notification in `publish_checks`.
6. Tests in proxy.rs:
   - (a) A client with `window.workDoneProgress: true` gets the create request after `initialized`. A client without it gets nothing.
   - (b) `progress_begin` returns a begin for `didOpen` in a project, and `None` for a second `didOpen` while one is open.
   - (c) The create response is recognised by `is_progress_create_response`.

   If testing `publish_checks` end-to-end is impractical, unit-test the `ProjectView` open/take methods in diagnostics.rs instead.

## Non-goals

- No percentage reporting and no `report` messages. Begin and end only.
- No `window/showMessage` popups.
- Do not make the check faster. That is a separate spike.
- Do not change `ProjectChecker`'s queueing or `Build::check_in`.
- Do not touch semantic-token, label or definition code.

## Verify

- `cargo test -p rheo --lib lsp::proxy` passes, with the new tests.
- `cargo test -p rheo --lib lsp::diagnostics` passes.
- `just lint` and `just test` pass. The latter runs `crates/cli/tests/lsp_session.rs` against a real tinymist; it must still pass, which shows that the extra request and notifications do not disturb a session.

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/diagnostics.rs