---
id: rh-prefer-the-trigger-s-frame-56500913
short-id: '56'
title: Prefer the trigger's frame
created-at: 2026-12-31T15:10:21+01:00
priority: 3
labels:
- fix-lsp-package-diagnostics
- austringer
deps: []
closed: true
closed-at: 2026-12-31T15:11:40+01:00
---
# Prefers the triggering page's frame when placing a rheo diagnostic

Goal: when `rheo lsp` moves a package-originated diagnostic onto an author's file via its trace, and the trace passes through the document that triggered the check, the diagnostic lands on **that document's** frame — not on an inner library frame the author is not looking at.

Touches: crates/cli/src/lsp/diagnostics.rs

## Observed (waterline, release build of current main)

A typo `#todo(prioriry: 2)[…]` on line 6 of `nest/today.typ` fails an `assert` inside the `@rookery/core` package. The trace, innermost first, is: `@rookery/timeline…/src/fragment.typ` → `@rookery/todos…/src/todo.typ` → `_lib/template.typ:1996` (the project's own `todo` wrapper) → `nest/today.typ:6` → `rheo_spine.typ (rheo-generated)`. With `nest/today.typ` open (the check's trigger), rheo publishes the diagnostic on `_lib/template.typ` line 1996 — a library file the author didn't touch and doesn't have open — and nothing on `today.typ`.

## Where

`RheoDiagnostics::authored` in crates/cli/src/lsp/diagnostics.rs: `rg -n 'fn authored<' crates` (one hit, ~line 274). It is an associated fn (no `self`) that returns the first trace point whose file passes `is_authored` (`!file.generated && !file.name.starts_with('@')`). Its caller is `fn convert` (`rg -n 'fn convert\(&self, report: &DiagnosticReport\)' crates`). `self.request.trigger` is the trigger document's URI (`pub trigger: String` in `pub struct CheckRequest`), and `fn uri(&self, name: &str)` maps a project-relative `SourceFile` name to the URI the editor uses for it (`rg -n 'fn uri\(&self, name: &str\)' crates`).

## Steps

1. Make `authored` take `&self` (update its call in `convert`). Collect the trace points that pass `is_authored`, in trace order.
2. Return the first of those whose `self.uri(&file.name) == self.request.trigger`; if none matches, return the first of them (today's behaviour). Leave the early `return None` for an already-authored own span unchanged.
3. Update the doc comment above `authored` to state the new rule in one or two sentences.
4. Tests in this file's `mod tests` (see `a_package_diagnostic_lands_on_the_authors_call_site` — `rg -n 'fn a_package_diagnostic_lands_on_the_authors_call_site' crates` — for how a report with a trace and a `CheckRequest` with `trigger: "file:///p/content/t.typ"` are built):
   - new: span in `@rheo/x:1.0.0/lib.typ`, trace `[content/lib.typ, content/t.typ, main.typ (rheo-generated)]`, trigger `file:///p/content/t.typ` → lands on `file:///p/content/t.typ` at the `content/t.typ` point's line;
   - new: the same trace with trigger `file:///p/content/other.typ` → lands on `file:///p/content/lib.typ` (innermost authored);
   - the two existing call-site tests must pass unchanged.
5. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do not change `locate`, `is_authored`'s condition, or handling of diagnostics whose own span is already authored.
- Do not prefer other open-but-not-trigger documents; trigger only.
- Do not touch crates/core.

## VERIFY

```
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

All pass, including both new tests and the two existing `a_package_diagnostic_*` tests unchanged.