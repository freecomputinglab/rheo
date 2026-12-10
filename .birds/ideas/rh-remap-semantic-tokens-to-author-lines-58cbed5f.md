---
id: rh-remap-semantic-tokens-to-author-lines-58cbed5f
short-id: '5'
title: Remap semantic tokens to author lines
created-at: 2026-12-10T08:58:49+01:00
priority: 3
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T09:04:40+01:00
---
## Problem

`rheo lsp` forwards tinymist's `textDocument/semanticTokens/full` response to the editor unchanged. tinymist computed those tokens for the *synthesized* page (rheo's injected prefix + the author's body), so the editor receives tokens for lines it does not have. Observed on a 141-line page in waterline: 51,778 tokens, the last on line 373. Highlighting lands on the wrong lines, and the editor is slowed by the token volume.

Why nothing remaps them: the generic response walker in `crates/cli/src/lsp/proxy/positions.rs` (`PositionTranslator::walk`) only rewrites `line` inside objects keyed `range`, `targetRange`, `selectionRange`, ... or `position` (`const RANGE_KEYS`). Semantic tokens are a flat integer array `result.data = [deltaLine, deltaStart, length, tokenType, tokenModifiers, ...]` in groups of 5. The first token's `deltaLine` is relative to line 0; every later token's is relative to the previous token's line; `deltaStart` is relative to the previous token's start only when both are on the same line. Nothing in the repo mentions `semanticTokens` (`rg -n semanticTokens crates` prints nothing).

tinymist also advertises `"semanticTokensProvider": {"full": {"delta": true}, "legend": {...}}` (verified by running `tinymist lsp`); it does not advertise `range`. The proxy passes the `initialize` response through untouched, so editors will also send `textDocument/semanticTokens/full/delta`, whose edits are offsets into the unmapped array.

## Decision (already made — do not revisit)

- Remap `semanticTokens/full` responses: decode to absolute lines, drop every token whose synthesized line has no author line, translate the rest, re-encode.
- Do NOT implement delta remapping. Instead rewrite the `initialize` response so `capabilities.semanticTokensProvider.full` is `true` (plain), which tells the editor never to send `full/delta`. Keep `legend` as is.
- If a `semanticTokens/full/delta` response still arrives (old client), replace its `result` with `null`.

## Locate by anchor (run from the flight root; paths/lines are hints as of filing)

- `rg -nF 'fn editor_message(&mut self' crates` — one hit, `crates/cli/src/lsp/proxy.rs:451`, `EditorSession::editor_message`. The response branch (`if message.get("method").is_none()`) looks up the request's uri with `self.requests.remove(id)` and then calls `self.documents.to_author(result, uri.as_deref())` (`rg -nF 'self.documents.to_author(result, uri.as_deref())' crates`, one hit, line 460).
- `rg -nF 'fn page_message(&mut self' crates` — one hit, proxy.rs:395. It records `self.requests.insert(id.to_string(), uri.to_string())` for each request, and returns early for `initialize` via `Self::utf16_initialize(message)`.
- `rg -nF 'requests: HashMap<String, String>,' crates` — the `EditorSession` field (proxy.rs ~183), keyed by serialized request id. It stores no method; you need one.
- `rg -nF 'pub fn synth_line_to_author' crates` — `SynthesizedPage::synth_line_to_author(synth_line) -> Option<usize>` in `crates/cli/src/lsp/synth.rs` (~line 360); `None` for injected lines above or below the body. Use it; do not read `line_delta` directly.
- `rg -nF 'pub fn page(&self, uri: &str) -> Option<&SynthesizedPage>' crates` — `OpenDocuments::page` in `crates/cli/src/lsp/proxy/documents.rs` (~107). It is currently `#[cfg(test)]`; remove that attribute so non-test code can use it (keep its doc comment).
- `rg -nF 'mod positions;' crates` — the module list at the top of proxy.rs; add `mod semantic_tokens;` next to it.

## Steps

1. Create `crates/cli/src/lsp/proxy/semantic_tokens.rs` with a `//!` doc comment and one function:
   `pub fn to_author(data: &[u64], map: impl Fn(usize) -> Option<usize>) -> Vec<u64>`.
   Decode each 5-tuple to (absolute line, absolute start, len, type, mods); keep only tokens where `map(line)` is `Some`; re-encode with author lines (deltaStart is relative to the previous *kept* token's start only when on the same author line, else absolute). Add unit tests in the same file: (a) tokens on injected lines are dropped; (b) a body token's line is shifted and the first kept token becomes absolute; (c) two tokens on one line keep their relative start; (d) empty input gives empty output.
2. In `EditorSession`, remember which pending request ids are semantic-token requests. Simplest: add a field `semantic_tokens: HashMap<String, bool>` (id → is_delta) filled in `page_message` next to the `self.requests.insert`, when method is `textDocument/semanticTokens/full` (false) or `textDocument/semanticTokens/full/delta` (true). Initialize it in the `EditorSession` constructor where `requests` is.
3. In `editor_message`'s response branch, before the generic `to_author` call: if the id was a semantic-token request, remove it; for delta set `result` to `Value::Null`; for full, take `result.data` as `u64`s, call `semantic_tokens::to_author` with `|l| page.synth_line_to_author(l)` where `page = self.documents.page(&uri)`, write the new array back, and leave `resultId` untouched. If no page is known for the uri, leave the result unchanged.
4. Rewrite the `initialize` response: remember the `initialize` request id in `page_message` (it is handled before `requests.insert`, so store it in a new `initialize_id: Option<String>` field), and in `editor_message` when the response with that id arrives, if `result.capabilities.semanticTokensProvider.full` is an object, replace it with `true`.
5. Add a unit test in proxy.rs's test module modelled on `hover_goes_in_on_the_synthesized_line_and_comes_back_on_the_author_line` (`rg -nF 'fn hover_goes_in_on_the_synthesized_line_and_comes_back_on_the_author_line' crates`): open a page with the same `open_page()` helper, send a `textDocument/semanticTokens/full` request through `session.page_message`, feed back a reply whose `data` has one token on line `delta - 1` (injected) and one on line `delta + 2`, and assert the editor gets exactly one token with deltaLine `2`. Add a second test that an `initialize` response with `{"full": {"delta": true}}` reaches the editor as `"full": true`.

## Non-goals

- No delta-edit remapping, no `semanticTokens/range` support.
- Do not change `positions.rs`'s walker or `RANGE_KEYS`.
- Do not touch label/definition/hover code or `crates/core`.
- Prelude spans (`SynthesizedPage`'s `prelude` field) are out of scope: tokens on prelude lines are simply dropped.

## Verify

- `cargo test -p rheo --lib semantic_tokens` passes (the new module's tests).
- `cargo test -p rheo --lib lsp::proxy` passes, including the two new proxy tests.
- `just lint` passes (fmt + clippy `-D warnings`).
- `just test` passes (LSP integration tests need `tinymist` on PATH; it is in the devShell).

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/proxy/semantic_tokens.rs, crates/cli/src/lsp/proxy/documents.rs