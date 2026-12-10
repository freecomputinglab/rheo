---
id: rh-map-folding-ranges-to-author-lines-77946756
short-id: '7'
title: Map folding ranges to author lines
created-at: 2026-12-10T09:05:54+01:00
priority: 1
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T09:07:50+01:00
---
## Problem

`rheo lsp` forwards tinymist's `textDocument/foldingRange` response without mapping its lines. tinymist computed the folds on the *synthesized* page, which is rheo's injected prefix followed by the author's body. So the editor receives folds at the wrong lines, including folds of kind `comment` for comments in rheo's injected text. On waterline's `rookery/nest/meetings.typ`, a page with no comments at all, the editor got comment folds at lines 0–1, 7–8, 11–15 and so on.

Cause: a `FoldingRange` is `{"startLine": n, "endLine": m, "startCharacter"?, "endCharacter"?, "kind"?, "collapsedText"?}`. It has no `range` or `position` object, and the generic walker in `crates/cli/src/lsp/proxy/positions.rs` only rewrites `line` inside those.

## Decision

Teach `PositionTranslator::walk` to map objects that carry numeric `startLine` and `endLine` keys:
- Map both lines through the same `LineMap` as positions.
- If either line is unmappable, or maps into a different file (a "retarget" into the prelude), the object is unmappable. The existing array logic then drops it.
- `startCharacter` and `endCharacter` are unchanged, because the injection is a whole-line prefix.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'fn walk(&self, value: &mut Value, uri: Option<&str>, to_author: bool) -> bool' crates`: one hit, positions.rs (~102), `impl PositionTranslator`. In the `Value::Object(map)` arm, handle the new shape before iterating children.
- `rg -nF '    fn position(' crates/cli/src/lsp/proxy/positions.rs`: `PositionTranslator::position(&self, pos, uri, to_author, file: &mut Retarget) -> bool`. The simplest implementation maps each line by building a temporary `json!({"line": n, "character": 0})`, calling `position` on it, reading the line back, and treating `Some(file)` in the retarget as unmappable. A small private `fn line(...) -> Option<u64>` helper wrapping that is fine.
- `rg -nF 'fn diagnostic_in_injected_prefix_is_dropped_not_moved' crates`: positions.rs test module (~266). This is the model for tests; it uses the `Fake` `LineMap` with `delta`, `body` and `prelude`.

## Steps

1. In `walk`'s object arm: if `map.get("startLine")` and `map.get("endLine")` are both `u64`, map both lines (when `to_author`; the editor never sends folding ranges, but mapping to synth as well is harmless). Write them back, or return `false` when unmappable or retargeted. Then continue walking the remaining keys as now.
2. Tests in positions.rs:
   - (a) A fold fully inside the body is shifted by `-delta` on both lines.
   - (b) A fold wholly in the injected prefix is dropped from its array.
   - (c) A fold starting in the prefix and ending in the body is dropped.
   - (d) `startCharacter` and `endCharacter` are unchanged.

## Non-goals

- Do not touch `proxy.rs`, semantic tokens or any request handling.
- Do not change how `range` or `position` objects are handled.

## Verify

- `cargo test -p rheo --lib lsp::proxy::positions` passes, including the four new tests.
- `just lint` and `just test` pass.

Touches: crates/cli/src/lsp/proxy/positions.rs