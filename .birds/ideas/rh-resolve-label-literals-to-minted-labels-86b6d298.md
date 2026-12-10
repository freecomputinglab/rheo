---
id: rh-resolve-label-literals-to-minted-labels-86b6d298
short-id: '8'
title: Resolve label literals to minted labels
created-at: 2026-12-10T08:58:49+01:00
priority: 2
labels:
- fix-lsp-waterline
deps:
- blocked-by:rh-remap-semantic-tokens-to-author-lines-58cbed5f
- blocked-by:rh-site-minted-labels-at-label-literals-6b9cbd56
closed: true
closed-at: 2026-12-10T09:07:11+01:00
---
## Problem

Go-to-definition and hover do nothing on a bare label literal that a template later turns into a namespaced label.

Real case (waterline, `rookery/nest/meetings.typ` line 120): `#meeting(on: datetime(...), with: <gammelli-daniele>)[...]`. With the cursor on `gammelli-daniele`, definition and hover return null. The same literal is passed to `#person(<gammelli-daniele>, ...)` in `nest/people.typ`, and the `person` template mints the compiled label `idea:gammelli-daniele`. The author expects definition to jump to that `person` call.

Cause:
- The cursor logic already treats `<gammelli-daniele>` as a label reference. `LabelCursor::opens` in `crates/cli/src/lsp/proxy/cursor.rs` accepts any `<`.
- The proxy's answer then looks the name up with `labels.get(name)`, in `EditorSession::answer` in `crates/cli/src/lsp/proxy.rs`.
- `LabelIndex` (`crates/core/src/labels.rs`) is keyed by the exact compiled name only (`by_name: HashMap<String, usize>`), so `gammelli-daniele` misses `idea:gammelli-daniele`. The request then falls through to tinymist, which returns null.

## Decision (already made)

- Add `LabelIndex::resolve(&self, name: &str) -> Option<&CompiledLabel>` and use it only for definition and hover.
- `resolve` first does an exact lookup, which is the same as `get`. Otherwise it returns the **first label in index order** whose name ends with `name` at a segment boundary, with a non-empty head. That means the name is `<head><name>`, where head is non-empty and ends in `:`, `.`, `-` or `/`.
- Reuse the private `AuthorString::is_suffix(name, value)` in labels.rs. Note its argument order: the first argument is the full label name, the second the candidate suffix.
- Do **not** change `get`. Missing-label diagnostics filtering and completion depend on exact names and must keep them.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'pub fn get(&self, name: &str) -> Option<&CompiledLabel>' crates`: one hit, `crates/core/src/labels.rs` (~172), `impl LabelIndex`. Add `resolve` directly after `get`. `self.labels` is the ordered `Vec<CompiledLabel>`.
- `rg -nF 'fn is_suffix' crates`: labels.rs (~264), `impl AuthorString`. It is a private associated fn in the same module, so it is callable as `AuthorString::is_suffix`.
- `rg -nF 'labels.get(name)?.site.clone()' crates`: one hit, `crates/cli/src/lsp/proxy.rs` (~425), `EditorSession::answer`. Change `get` to `resolve` here, and nowhere else.
- `rg -nF 'fn definition_on_a_placed_label_is_answered_and_else_forwarded' crates`: proxy.rs test module (~969). This is the model for an end-to-end proxy test.
- `rg -nF 'fn scanned_finds_labels_and_keeps_the_first_duplicate' crates`: labels.rs test module (~292). It shows how tests build a `LabelIndex`.

## Steps

1. Add `pub fn resolve` to `impl LabelIndex`, with a `///` doc comment. Use the exact-match-then-first-segment-suffix rule above. Skip the suffix scan when `name` is empty.
2. In `EditorSession::answer`, use `labels.resolve(name)` in place of `labels.get(name)`.
3. Add unit tests in labels.rs's test module, building an index that holds `idea:gammelli-daniele`, `other:x-gammelli-daniele` and `daniele`:
   - `resolve("gammelli-daniele")` returns `idea:gammelli-daniele`. It is the first match in order, and `other:x-gammelli-daniele` also matches through the `-` boundary, which shows that order decides.
   - `resolve("daniele")` returns the exact `daniele`.
   - `resolve("niele")` returns `None`, because `gammelli-da` + `niele` has no boundary.
   - `get("gammelli-daniele")` is still `None`.

   If no test helper can build an index with chosen names, construct one with the private fields from inside the module.
4. Optionally extend the proxy definition test with a label literal `<bee>` whose compiled name is `ns:bee`, if that test's setup makes it cheap. Skip this if it needs a real compile.

## Non-goals

- Do not change `LabelIndex::get`, completion (`proxy/completion.rs`), the diagnostics filter (`crates/cli/src/lsp/diagnostics.rs`) or `cursor.rs`.
- Do not add an alias table recorded during the compile. The suffix rule is the chosen design.
- Do not rank or disambiguate several matches beyond "first in index order".

## Verify

- `cargo test -p rheo-core --lib labels` passes, with the new `resolve` tests.
- `cargo test -p rheo --lib lsp::proxy` passes.
- `just lint` and `just test` pass.

Touches: crates/core/src/labels.rs, crates/cli/src/lsp/proxy.rs