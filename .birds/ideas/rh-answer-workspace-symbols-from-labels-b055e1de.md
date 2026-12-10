---
id: rh-answer-workspace-symbols-from-labels-b055e1de
short-id: b
title: Answer workspace symbols from labels
created-at: 2026-12-10T09:05:54+01:00
priority: 3
labels:
- fix-lsp-waterline
deps:
- blocked-by:rh-report-project-check-progress-d9a749e3
closed: true
closed-at: 2026-12-10T09:13:25+01:00
---
## Problem

`workspace/symbol` through `rheo lsp` returns `[]`: tinymist has no project-wide symbol list for a rheo spine. In a large rheo project (waterline's rookery has about 3,400 labels: people, ideas, pages) an author wants a fuzzy "jump to symbol" over every label and page handle, the way rust-analyzer's workspace symbols work. In Neovim that is `vim.lsp.buf.workspace_symbol()` or Telescope's `lsp_dynamic_workspace_symbols`.

rheo already holds every label with its authored site: `ProjectView::labels()` returns an `Arc<LabelIndex>`. Before the first check, it holds a syntax-scan seed of literal labels and page handles. After each successful check, it holds every compiled label, including template-minted ones like `idea:gammelli-daniele`.

## Decision (already made)

Answer `workspace/symbol` in the proxy from that index; never forward it to tinymist.
- Rank names with the existing fuzzy matcher `LabelMatcher::rank(&names, query)` in `crates/cli/src/lsp/proxy/labels.rs`. It already drops reserved labels and sorts best-first. With an empty query, return the first 100 labels in index order.
- Cap the results at 100.
- Each result is a `SymbolInformation`: `{"name": <label name>, "kind": K, "location": {"uri": ..., "range": ...}, "containerName": <site file path, project-relative>}`. Use `K = 1` (File) for page handles, i.e. a `CompiledLabel` whose `page` is `Some` and whose site range is `0..0`, and `K = 20` (Key) for every other label.
- Skip labels with no `site`.
- Convert a site's byte range to a UTF-16 line and character exactly as `LabelQuery::reply` does in `crates/cli/src/lsp/proxy/definition.rs`. It uses the open buffer's text when the file is open, otherwise the file read from disk under the project root, and `Utf16Text(&text).position(offset)`. Factor that file-text-and-position step into a shared helper in definition.rs rather than copying it. Read each distinct file at most once per request.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'fn answer(&self, message: &Value) -> Option<Value>' crates`: `EditorSession::answer` in `crates/cli/src/lsp/proxy.rs`. This is the proxy's own reply path; it returns `Some(response)` to stop the request reaching tinymist. Add a `workspace/symbol` branch at its top, before the `LabelQuery::at` call (which needs a document uri that `workspace/symbol` lacks). The project root is `project.build().project().root` and the labels are `self.view.lock().labels()`, as in the existing body.
- `rg -nF 'pub fn reply(' crates/cli/src/lsp/proxy/definition.rs`: `LabelQuery::reply`, which holds the site-to-location code to factor out.
- `rg -nF 'pub fn rank<' crates`: `LabelMatcher::rank` in proxy/labels.rs.
- `rg -nF 'pub struct CompiledLabel' crates`: `crates/core/src/labels.rs`, with fields `name`, `page: Option<Handle>` and `site: Option<LabelSite { file, range }>`.
- `rg -nF 'fn definition_on_a_placed_label_is_answered_and_else_forwarded' crates`: the proxy.rs test that drives `session.answer(...)`. Use it as the model.

## Steps

1. Add a new module `crates/cli/src/lsp/proxy/symbols.rs` (declared next to `mod definition;` in proxy.rs) with `pub fn workspace_symbols(labels: &LabelIndex, query: &str, root: &Path, open: &[OpenFile]) -> Value` that returns the JSON array described above.
2. Factor the site-to-`(uri, start, end)` conversion out of `LabelQuery::reply` into a `pub` helper in definition.rs. Use it from both `reply` and `workspace_symbols`. `reply`'s behaviour must not change.
3. In `EditorSession::answer`, when the method is `workspace/symbol` and a project is open, return `{"jsonrpc":"2.0","id":id,"result": workspace_symbols(...)}` using `params.query` (default `""`).
4. Tests:
   - In symbols.rs: ranking puts an exact or contiguous match first; the cap holds; a handle gets kind 1; an unsited label is skipped.
   - In proxy.rs: a `workspace/symbol` request is answered by the proxy, i.e. `session.answer` returns `Some`.

## Non-goals

- No `textDocument/documentSymbol` changes; tinymist answers that already.
- No new index and no rescanning: use `ProjectView::labels()` as it is.
- Do not touch completion, the diagnostics filter or semantic tokens.

## Verify

- `cargo test -p rheo --lib lsp::proxy` passes, with the new tests.
- `just lint` and `just test` pass.

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/proxy/symbols.rs, crates/cli/src/lsp/proxy/definition.rs