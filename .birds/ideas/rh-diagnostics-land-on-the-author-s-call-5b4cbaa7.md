---
id: rh-diagnostics-land-on-the-author-s-call-5b4cbaa7
short-id: 5b
title: Diagnostics land on the author's call site
created-at: 2026-12-31T14:53:23+01:00
priority: 3
labels:
- fix-lsp-package-diagnostics
deps: []
closed: true
closed-at: 2026-12-31T15:00:10+01:00
---
# Puts a rheo diagnostic on the author's call site

Goal: when `rheo lsp`'s whole-project check reports an error whose span is inside a package file or rheo-generated text, the editor shows it on the innermost line of the author's own project file in the error's trace (e.g. `nest/today.typ`, line 6, where `#todo(prioriry: 2)` is written) — not at line 0 of whichever file triggered the check.

Touches: crates/cli/src/lsp/diagnostics.rs

## Background

- `RheoDiagnostics::convert` (`rg -n 'fn convert\(&self, report: &DiagnosticReport\)' crates`, one hit, crates/cli/src/lsp/diagnostics.rs:237) reads only `diagnostic.span`, `message` and `hints`. It ignores `diagnostic.trace`.
- `RheoDiagnostics::locate` (`rg -n 'fn locate<' crates`, one hit, line 267) puts a span on its own file when `!file.generated && !file.name.starts_with('@')` (`rg -n "!file.name.starts_with\('@'\)" crates`, one hit, line 272); otherwise on `self.request.trigger` at `Self::TOP` (line 0, col 0), prefixing the message with the real file name.
- In crates/core/src/diagnostics/report.rs: `pub struct Diagnostic { severity, message, hints, span: Option<Span>, trace: Vec<TracePoint> }` (`rg -n 'pub trace: Vec<TracePoint>' crates`); `pub struct TracePoint { message: String, span: Option<Span> }` (`rg -n 'pub struct TracePoint' crates`); `Span { file: usize, range }` indexes `report.files()`; each trace point's span is resolved through the same `resolve` as the main span (`rg -n 'span: report.resolve\(world, point.span.into\(\)\)' crates`). Typst orders the trace innermost-first: for the waterline case it runs `src/fragment.typ` (package) → `src/todo.typ` (package) → `_lib/template.typ` (project) → `nest/today.typ (rheo-generated)` … → `rheo_spine.typ (rheo-generated)`.

Rule decided here: **"the author's own file" = a `SourceFile` with `generated == false` whose name does not start with `@`** — exactly the condition `locate` already uses for its first arm. Note that the authored-side of a generated page resolves to the page's real path (`resolve`'s `Some((file, authored_range))` arm), so `nest/today.typ` line 6 is an authored span even though the text Typst saw was synthesized.

## Steps

1. In `convert`, when `diagnostic.span` is `None` or points at a file that fails the author's-own-file test, walk `diagnostic.trace` in order and take the **first** point whose span passes the test. If one is found, locate the diagnostic there (its file's URI via `self.uri(&file.name)`, its range via the same `Utf16Text` conversion `locate` does) and prefix the message with the original location's name as `locate` does today for elsewhere-files (`"{name}: {message}"`; if the original span was `None`, no prefix). If none passes, keep today's behaviour exactly (trigger, `TOP`).
2. Keep a diagnostic whose own span is already in an author's file exactly as today — do not consult the trace for it.
3. Prefer a small helper (e.g. `fn authored<'f>(&self, report, span) -> Option<(&'f SourceFile, Range<usize>)>`) over growing `locate`'s match; `locate`'s existing tests must keep passing unchanged.
4. Tests in the same file's `mod tests`:
   - keep `package_generated_and_spanless_diagnostics_go_on_the_trigger` (`rg -n 'fn package_generated_and_spanless_diagnostics_go_on_the_trigger' crates`) passing as is;
   - add a test that builds a `DiagnosticReport` (see how existing tests here and in crates/core/src/diagnostics/report.rs `mod tests` build reports and `SourceFile`s; if `DiagnosticReport` has no public way to push a hand-made diagnostic with a trace, add a `#[cfg(test)]` constructor in report.rs — and then add crates/core/src/diagnostics/report.rs to what you report as touched) with a span in `@rheo/x:1.0.0/lib.typ` and a trace `[@rheo/x:1.0.0/other.typ, content/a.typ, main.typ (rheo-generated)]`, and asserts `convert` puts it on `file:///p/content/a.typ` at the trace point's line, with message prefix `@rheo/x:1.0.0/lib.typ: `;
   - add a test that a diagnostic with a package span and no authored trace point still lands on the trigger at line 0.
5. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do not change how `SourceFile` names are produced (crates/core/src/world.rs); a sibling bird (label `fix-lsp-package-diagnostics`, "Keeps the package name on a package file's synthesized source") fixes package files being named by bare vpath. This bird must work for names that already carry `@`, as the existing test fixtures do.
- Do not add `relatedInformation` or render the whole trace; one location per diagnostic.
- Do not touch tinymist's own diagnostics or the proxy.

## VERIFY

```
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

Both new tests pass; `package_generated_and_spanless_diagnostics_go_on_the_trigger` passes unchanged.

## Human follow-up (not for the worker)

End to end on waterline needs this bird AND the sibling world.rs bird landed, then `cargo install --path crates/cli`: with `#todo(prioriry: 2)[x]` in waterline's `rookery/nest/today.typ`, saving the file in the editor shows the `@rookery/core … #idea got unknown named argument(s) ("prioriry",)` error on that line.