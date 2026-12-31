---
id: rh-vertebra-frames-resolve-as-authored-6bede654
short-id: 6be
title: Vertebra frames resolve as authored
created-at: 2026-12-31T15:16:14+01:00
priority: 3
labels:
- fix-lsp-package-diagnostics
- austringer
deps: []
closed: true
closed-at: 2026-12-31T15:25:32+01:00
---
# Resolves a vertebra's own frames to the authored file

Goal: when a diagnostic's trace passes through a call written in a vertebra (a spine page that receives an injected `rheo-context()` prelude and/or the project's `[spine] prelude`), that trace point resolves to the vertebra's authored file and line — not to `"<path> (rheo-generated)"`. Then `rheo lsp` can place package diagnostics on the page the author wrote (its placement logic already prefers the triggering page's frame, but only among frames that resolve as authored).

Touches: crates/core/src/world.rs, crates/core/src/synth/source_injector.rs, crates/core/src/diagnostics/report.rs (the cause is narrowed, not named — edit only the one(s) the fault is actually in, and add the regression test beside it)

## Observed

On the waterline project (`rheo.toml` with `[spine] prelude = "_lib/prelude.typ"`), a typo `#todo(prioriry: 2)[…]` on line 6 of `nest/today.typ` makes `rheo compile . --html` print this trace (innermost first):

```
┌─ @rookery/core:0.2.2/src/idea.typ:170:3
┌─ @rookery/timeline:0.2.2/src/fragment.typ:300:5
┌─ @rookery/todos:0.2.3/src/todo.typ:208:5
┌─ _lib/template.typ:1996:46            ← imported library: resolves as authored, correct
┌─ nest/today.typ (rheo-generated):174:2   ← the vertebra: WRONG, should be nest/today.typ:6:2
┌─ rheo_spine.typ (rheo-generated):6767:4  ← bundle main: correctly generated
```

The synthesized line 174 holds exactly the author's text (`#todo(prioriry: 2)[…]`), i.e. it is inside the vertebra's body, yet it resolved as generated. This predates the recent package-naming change (an older build printed the same line).

## What is known (narrowing, not a diagnosis)

- `DiagnosticReport::resolve` (`rg -n 'fn resolve\(&mut self, world' crates`, crates/core/src/diagnostics/report.rs) calls `world.locate(span)` and names the file `"{name} (rheo-generated)"` when `located.authored` is `None`.
- `RheoWorld::locate` (`rg -n 'pub\(crate\) fn locate\(&self, span' crates`, crates/core/src/world.rs) gets `authored` from `self.source_map(id).resolve(&range)`. `fn source_map` (`rg -n 'pub fn source_map\(&self, id: FileId\)' crates`) returns the map stored in `self.slots` for `id`, **or an empty default map if there is no slot** — an empty map resolves nothing, so every span would look generated. Check first whether the world the report resolves against actually has a slot (with a populated map) for the vertebra: e.g. the report may be resolved against a different `RheoWorld` than the one that compiled (look at how `Build` compiles the bundle — `rg -n 'fn compile_bundle_once' crates` — and which world it passes to the report), or the slot may have been reset between compile and report.
- `SourceInjector::vertebra` (`rg -n 'pub fn vertebra\(&self, rel_path: &str, body: &str\)' crates`, crates/core/src/synth/source_injector.rs) builds the map as: injected(head + generated + SEPARATOR), authored(project prelude), injected(SEPARATOR), authored(body), injected(epilogue), and the text as `{head}{generated}{SEPARATOR}{project_splice}{body}{epilogue}`. If `generated` differs in length between what is put in the text and what is measured for the map (e.g. `inline_context` rewriting), every later segment is shifted. Check these lengths agree.
- `SourceMap::resolve` (`rg -n 'pub fn resolve\(&self, range: &Range<usize>\)' crates`, crates/core/src/synth/source_map.rs) returns `None` when the range starts in an injected segment **or ends past its segment**. A call span like `todo(prioriry: 2)[…]` that extends past the body's end (into the epilogue) would fail; unlikely for line 6 of a long file, but rule it out.
- Template/imported files with no injection (e.g. `_lib/template.typ`) resolve fine; the failure appears specific to vertebrae with an injection.

## Steps

1. Reproduce in a test before changing anything. Build a minimal project in a tempdir: `rheo.toml` with a `[spine] prelude = "_lib/prelude.typ"` (copy the smallest existing test project's `rheo.toml` that uses a spine prelude — `rg -l 'prelude' tests --glob rheo.toml` — or write one; check the format in `tests/`), a prelude defining `#let boom(..args) = assert(args.named().len() == 0, message: "boom")`, a library file the prelude imports if needed, and a vertebra `content/a.typ` with some lines then `#boom(x: 1)`. Compile it the way `rheo compile` does (find an existing test that compiles a project and inspects a `DiagnosticReport` — `rg -n 'DiagnosticReport' tests/ crates --glob '*.rs' -l`), and assert that some trace point's file name is the vertebra's project path with no ` (rheo-generated)` suffix and its line is the `#boom` line. Confirm it FAILS now. If it passes, the repro is missing a factor present in waterline (try: a `[spine] prelude` that imports a large library, `[html]`/`--html`, multiple vertebrae, `#include` of the vertebra from the bundle main) — report what you tried if you cannot reproduce, and stop without changing code.
2. Find the cause using the narrowing above (instrument with `tracing::debug!` or a temporary `eprintln!` if needed, and remove it afterwards). State the cause in one or two sentences in your report.
3. Fix it at the cause. Keep the fix minimal.
4. Make the step-1 test pass; keep it as the regression test.
5. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do not change `rheo lsp`'s placement logic in crates/cli/src/lsp/diagnostics.rs.
- Do not change how package files are named.
- Do not "fix" it by stripping the ` (rheo-generated)` suffix or by treating generated frames as authored — the frame must genuinely resolve through the source map.

## VERIFY

```
cargo test --lib -p rheo-core
cargo test --lib -p rheo
(cd tests && cargo test --test harness)
cargo fmt --check && cargo clippy -- -D warnings
```

All pass, and the step-1 regression test fails if the fix is reverted.

## Human follow-up (not for the worker)

With the waterline typo still present, a release build's `rheo compile . --html` in `rookery/` should show `┌─ nest/today.typ:6:2`, and `rheo lsp` should publish the error on `nest/today.typ` line 6.