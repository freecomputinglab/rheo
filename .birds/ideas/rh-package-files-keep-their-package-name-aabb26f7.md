---
id: rh-package-files-keep-their-package-name-aabb26f7
short-id: aab
title: Package files keep their package name
created-at: 2026-12-31T14:53:23+01:00
priority: 3
labels:
- fix-lsp-package-diagnostics
deps: []
closed: true
closed-at: 2026-12-31T15:01:03+01:00
---
# Keeps the package name on a package file's synthesized source

Goal: a file served out of a Typst package (a `FileId` whose root is `VirtualRoot::Package`) is synthesized under its package-qualified name, e.g. `@rookery/core:0.2.2/src/idea.typ`, never under its bare vpath `src/idea.typ`.

Touches: crates/core/src/world.rs

## The bug

`RheoWorld::synthesize` computes the key it looks files up by, and the name it records them under, from the vpath alone and never consults `id.root()`:

```
rg -n 'let rel = id$' crates            # one hit: crates/core/src/world.rs:629, inside `fn synthesize(&self, id: FileId)`
```

`rel` (lines 629–633) is `id.vpath().get_with_slash()` with the leading `/` trimmed. It is then used for four things, all wrong for a package file:

1. `injector.template_at(&rel)` — `rg -n 'injector.template_at\(&rel\)' crates` (one hit, line 634).
2. the `source_overlay` / `buffers` lookup — `rg -n 'self.buffers.get\(&rel\)' crates` (one hit, line 647; the overlay `.get(&rel)` is the line above).
3. `injector.vertebra(&rel, &text)` — `rg -n 'false => injector.vertebra\(&rel, &text\)' crates` (one hit, line 657). Inside `SourceInjector::vertebra` (`rg -n 'let injection = self.injections.get\(rel_path\)' crates`, one hit in crates/core/src/synth/source_injector.rs) `rel_path` is both the `injections` key and the `AuthoredFile { name: … }` recorded in the source map.

Consequences, observed on the waterline project: a runtime `assert` inside `@rookery/core`'s `src/idea.typ` is reported by `rheo compile` as `┌─ src/idea.typ:170:3` (no package), and `rheo lsp` publishes it at `file://<project root>/src/idea.typ` — a file that does not exist — because `RheoDiagnostics::locate` in crates/cli/src/lsp/diagnostics.rs only treats names beginning with `@` as package files. Latent second bug: a package file whose vpath equals a project vertebra's path would receive that vertebra's injected prelude/epilogue, or an open editor buffer's text.

## The fix (decided)

For a package id, make `rel` the package-qualified name, the same string `fn name` already produces for codespan:

```
rg -n 'format!\("\{package\}\{\}", vpath.get_with_slash\(\)\)' crates    # one hit, world.rs:747, in `fn name(&'a self, id: FileId)`
```

That is: `format!("{spec}{}", id.vpath().get_with_slash())` when `id.root()` is `VirtualRoot::Package(spec)`; unchanged otherwise. Because the result starts with `@`, it can never match a template, an overlay, a buffer or an injection key (all project-relative), so items 1–3 above are fixed by this one change, and the target() polyfill still applies (packages call `target()` too, so it must). The disk read below already goes through `self.path_for_id(id)`, which handles packages — leave it.

## Steps

1. In `fn synthesize`, replace the `let rel = id …` expression with a `match`/`if let` on `id.root()` as described. `VirtualRoot` is already imported in world.rs (`rg -n 'VirtualRoot::Package\(spec\)' crates` hits `path_for_id`). Put a short comment saying why: package files must not share a namespace with project paths.
2. Add a unit test in world.rs's `mod tests` (`rg -n '^mod tests' crates/core/src/world.rs`) that builds a world with a path-backed package and asserts the package file's source map names it with the `@ns/name:ver/` prefix. Model the world construction on `resolve_marks_generated_only_for_a_synthesized_only_source` in crates/core/src/diagnostics/report.rs (`RheoWorld::new_for_bundle(root, …, WorldSpec { … })`), and set `WorldSpec.packages` to a `PackageResolver::new(&sources)` whose map has one path-backed `NamespaceEntry` pointing at a temp dir containing `typst.toml` + `src/lib.typ`. Find how a path-backed `NamespaceEntry` is built in the existing tests with `rg -n 'NamespaceEntry' crates/core/src/packages`. Then call `World::source(&world, pkg_id)` and assert on `world.source_map(pkg_id)` resolving to an `AuthoredFile` whose `name` starts with `@`. **Unverified:** if building a path-backed resolver in a unit test turns out to need machinery that is not reachable from world.rs tests, instead put the test in `tests/` beside an existing package-using integration test (`rg -ln 'packages\.' tests/tests`), compiling a project whose package asserts, and asserting the diagnostic's file name starts with `@`; say in your report which you did.
3. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do not touch crates/cli/src/lsp/diagnostics.rs or `RheoDiagnostics::locate`; moving the diagnostic onto the author's line is a separate bird (label `fix-lsp-package-diagnostics`, "rheo's diagnostics land on the author's call site").
- Do not change `fn name`, `path_for_id`, or `SourceInjector`'s signature.
- Do not stop the polyfill from being injected into package files.

## VERIFY

```
cargo test --lib -p rheo-core
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

All pass, and the new test fails if step 1 is reverted.

## Human follow-up (not for the worker)

After landing, `cargo install --path crates/cli` and, in waterline's `rookery/` with a deliberate `#todo(prioriry: 2)[x]` in `nest/today.typ`, `rheo compile . --html` should print `┌─ @rookery/core:0.2.2/src/idea.typ:170:3`. waterline runs the installed `~/.cargo/bin/rheo`, so the flight cannot check this itself.