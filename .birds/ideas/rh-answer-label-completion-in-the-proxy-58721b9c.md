---
id: rh-answer-label-completion-in-the-proxy-58721b9c
short-id: '587'
title: Answer label completion in the proxy
created-at: 2026-12-10T09:59:35+01:00
priority: 4
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T10:01:18+01:00
---
## Problem

Label completion through `rheo lsp` sometimes takes seconds, and the editor's completion menu then never appears. That happens after `@`, or after `<` inside a call such as `#meeting(with: <`.

Measured on waterline's rookery: completion requests that usually return in 25–130 ms sometimes take 4–9 s. Typing in Neovim with nvim-cmp then shows no menu, because cmp moves on before the reply lands.

Cause:
- `rheo lsp` forwards every completion request to its tinymist child and only post-processes the reply. `EditorSession::remember_label_completion` records it; `editor_message` later calls `LabelCompletion::reply` to merge rheo's index into tinymist's items.
- tinymist is occasionally slow on rheo's large synthesized page, worst while rheo's own project check is saturating the CPU.
- tinymist ignores `$/cancelRequest` (it logs `unhandled notification: $/cancelRequest`), so stale requests from earlier keystrokes run to completion and queue the new one behind them.
- On top of that, each reply carries **every** label, 3,418 items on rookery, with `isIncomplete: true`, so the editor re-requests and re-parses the full list on every keystroke.

## Decision (already made)

When the cursor is on a label reference (the same test as now, `LabelCompletion::at`), the proxy **answers the completion itself and never forwards it to tinymist**:
- Items come from rheo's label index (`self.view.lock().labels()`, as the existing merge uses), plus the label **definitions in the current buffer's text**, so a label typed but not yet saved or checked is offered. Get those from `rheo_core::parser::LabelSites::from_source(&typst::syntax::Source::detached(text)).definitions`; site names are bare.
- Keep `LabelCompletion::reply`'s ranking, `sortText`, `filterText`, `textEdit` and `>` suffix behaviour exactly. Call it with `Value::Null` as the child result plus the merged label list; `reply` already accepts a non-array result and yields only the given labels.
- **Cap** the returned items at the 100 best-ranked, keeping `isIncomplete: true` so the editor re-asks as the user types.

Off a label reference, completion is forwarded to tinymist exactly as now.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'fn answer(&self, message: &Value) -> Option<Value>' crates`: `EditorSession::answer` in `crates/cli/src/lsp/proxy.rs`. Its existing `Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))` shape stops a request reaching tinymist. Add the completion branch here.
- `rg -nF 'fn remember_label_completion(&mut self' crates`: proxy.rs. Today it stores the pending label completion for post-processing. Once `answer` handles label completions, this path only sees requests that `answer` declined, so it becomes dead for label completions. Delete it, along with the `completions` field and its use in `editor_message` (`rg -nF 'self.completions.remove(&id)' crates`), **only if** nothing else uses them; otherwise leave them.
- `rg -nF 'pub fn reply<' crates/cli/src/lsp/proxy/completion.rs`: `LabelCompletion::reply(&self, result, labels)`. Add the 100-item cap inside it (truncate `ranked` before building items), so both paths are capped.
- `rg -nF 'fn completion_on_a_label_answers_with_ranked_label_items' crates`: the proxy.rs test that drives a label completion through tinymist's reply. Rewrite it so the request is answered by `session.answer(...)` (returns `Some`), with no child reply involved.
- `rg -nF 'fn merges_the_page_childs_labels_and_drops_its_other_items' crates`: completion.rs unit test. Keep it passing; `reply` must still merge a child list when one is given.

## Steps

1. In `answer`: if the method is `textDocument/completion`, a project is open, the document text is known (`self.documents.text(uri)`), and `LabelCompletion::at(text, position)` is `Some`, then build the label list (index labels as `(name, page)`, plus current-buffer definitions with page `None`, deduplicated by name with index first) and return `completion.reply(&Value::Null, list)` as the response.
2. Cap `reply`'s output at 100 items.
3. Remove the now-dead post-processing path, if unused elsewhere.
4. Tests:
   - proxy.rs: a label completion is answered by the proxy (`answer` returns `Some`) and includes a label defined only in the open buffer's text.
   - completion.rs: with more than 100 candidates, `reply` returns exactly 100, best first.
   - proxy.rs: a non-label completion is still forwarded (`answer` returns `None`).

## Non-goals

- Do not change ranking (`LabelMatcher`), cursor detection (`cursor.rs`), definition, hover, references or symbols.
- Do not try to make tinymist itself faster or cancellable.

## Verify

- `cargo test -p rheo --lib lsp::proxy` passes, with the new and rewritten tests.
- `just lint` and `just test` pass. `crates/cli/tests/lsp_session.rs` completes `intro` in a real session; it must still pass.

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/proxy/completion.rs