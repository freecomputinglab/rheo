---
id: rh-answer-label-references-056c1e4f
short-id: '0'
title: Answer label references
created-at: 2026-12-10T09:05:54+01:00
priority: 3
labels:
- fix-lsp-waterline
deps:
- blocked-by:rh-answer-workspace-symbols-from-labels-b055e1de
closed: true
closed-at: 2026-12-10T09:21:58+01:00
---
## Problem

Find-references on a label returns nothing through `rheo lsp`. In Neovim, `vim.lsp.buf.references()` with the cursor on `<gammelli-daniele>` in `#meeting(..., with: <gammelli-daniele>)`, or on `@idea:whye-teh-yee`, gives `nil`. tinymist only sees one synthesized page and cannot list references across a rheo project. For a large notes site like waterline's rookery (about 870 pages), "every place this person/idea is mentioned" is the core rust-analyzer-style navigation.

Two spellings refer to the same label:
- the compiled name, `@idea:gammelli-daniele`;
- the bare literal passed to a template, `<gammelli-daniele>`, which a template mints into `idea:gammelli-daniele`.

`LabelIndex::resolve(name)` in `crates/core/src/labels.rs` already resolves the second to the first. It does an exact match, then the first label whose name ends with `name` at a segment boundary (`:`, `.`, `-` or `/`). Check it exists: `rg -nF 'pub fn resolve(&self, name: &str)' crates`. If it does not, stop and report — this bird depends on it.

## Decision (already made)

1. **A reference index built off the pump.** In the same spawned thread as `EditorSession::seed_labels` in `crates/cli/src/lsp/proxy.rs`, also build a `ReferenceIndex`:
   - one syntax scan of every page with `rheo_core::parser::LabelSites::from_source(&Source::detached(text))`, collecting **every** site, both `definitions` and `references`;
   - stored as `HashMap<String /* site name */, Vec<(PathBuf /* project-relative page */, Range<usize>)>>`;
   - kept in `ProjectView` beside the labels. Add a field and a `pub fn seed_references(...)` / `pub fn references() -> Arc<ReferenceIndex>` pair, modelled on `seed` / `labels`.

   `seed_labels` already runs again on a watched-files reload (it is called from `reload_on_watched_files`), so the index refreshes then too.
2. **Answer `textDocument/references` in the proxy** (`EditorSession::answer`), when the cursor is on a label. Use the same `LabelCursor` lexical detection `LabelQuery::at` uses, and the same trailing `.`/`:` trim as `LabelQuery::reply`.
   - The canonical name is `labels.resolve(name).map(|l| l.name)`, else `name` itself.
   - A site name `s` matches canonical name `c` when `s == c`, or when `c` ends with `s` at a segment boundary with a non-empty head. For example `gammelli-daniele` matches `idea:gammelli-daniele`. Use the same boundary rule as `AuthorString::is_suffix` in `crates/core/src/labels.rs`. Make that fn `pub(crate)` or add a small public wrapper; do not duplicate its logic.
   - **Open buffers win.** For each open document, rescan its current text, and use those sites in place of the index's entries for that file. The index holds disk text, which is stale for edited buffers.
   - Honour `context.includeDeclaration`. When it is false, drop sites whose role is `Definition`, i.e. markup `<x>` labels. Store the role in the index to allow this.
   - Return a `Location[]` with UTF-16 positions. Convert byte ranges exactly as `LabelQuery::reply` in `crates/cli/src/lsp/proxy/definition.rs` does: `Utf16Text(&text).position(offset)`, with the open buffer text if open, otherwise disk. Reuse a shared helper there if one exists by then; otherwise factor one out. Read each file at most once per request.
   - If the cursor is not on a label, return `None` from `answer`, so the request still goes to tinymist (function and variable references keep working).

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'fn seed_labels(&self, project: &RheoProject)' crates`: proxy.rs, `EditorSession::seed_labels`. Its thread calls `LabelIndex::scanned(...)` over `project.vertebrae()` with `buffers`. Do the reference scan there too.
- `rg -nF 'pub fn seed(&mut self, labels: LabelIndex)' crates`: `ProjectView::seed` in `crates/cli/src/lsp/diagnostics.rs`.
- `rg -nF 'fn answer(&self, message: &Value) -> Option<Value>' crates`: `EditorSession::answer` in proxy.rs.
- `rg -nF 'pub fn from_source(source: &Source) -> Self' crates`: `LabelSites::from_source` in `crates/core/src/parser/labels.rs`. Site names are bare (no `<>` or `@`). The `range` covers the whole `<name>` token or `@name` marker. Roles are `Definition` (markup `<x>`) and `Reference` (`@x`, code `<x>`).
- `rg -nF 'fn is_suffix' crates`: `AuthorString::is_suffix` in `crates/core/src/labels.rs`.
- `rg -nF 'pub fn label_at' crates`: `LabelCursor::label_at` in `crates/cli/src/lsp/proxy/cursor.rs`.

## Steps

1. Create `crates/cli/src/lsp/proxy/references.rs` with `ReferenceIndex`:
   - `scan(root, pages, buffers)`;
   - `sites_matching(canonical) -> Vec<(PathBuf, Range<usize>, LabelRole)>`;
   - a fn that rescans one text.

   Add unit tests: a bare literal and an `@ns:x` marker both match canonical `ns:x`; `x-y` does not match `ns:xx-y` without a boundary; includeDeclaration filtering works.
2. Store the index in `ProjectView`, and fill it from `seed_labels`'s thread.
3. Answer `textDocument/references` in `EditorSession::answer` as described.
4. Proxy test, modelled on `definition_on_a_placed_label_is_answered_and_else_forwarded` (`rg -nF 'fn definition_on_a_placed_label_is_answered_and_else_forwarded' crates`): a project with two pages, one with `#f(<bee>)` and one with `@ns:bee`, where the index resolves `bee` to `ns:bee`. References on either site return both locations. References off a label are forwarded, i.e. `answer` returns `None`.

## Non-goals

- No `textDocument/rename`.
- No references for non-label symbols; tinymist keeps those.
- Do not change completion, the diagnostics filter, `LabelIndex::get`/`resolve` semantics or semantic tokens.
- No file-watching beyond what `seed_labels` already gets.

## Verify

- `cargo test -p rheo --lib lsp::proxy` passes, with the new tests.
- `cargo test -p rheo --lib lsp::diagnostics` passes.
- `just lint` and `just test` pass.

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/proxy/references.rs, crates/cli/src/lsp/diagnostics.rs, crates/cli/src/lsp/proxy/definition.rs, crates/core/src/labels.rs