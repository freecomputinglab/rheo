---
id: rh-serve-buffers-to-read-f7a3df9f
short-id: f7
title: Serve buffers to read()
created-at: 2026-12-31T15:29:44+01:00
priority: 1
labels:
- fix-lsp-package-diagnostics
- austringer
deps: []
closed: true
closed-at: 2026-12-31T15:47:50+01:00
---
# Serves unsaved editor buffers to read()

Goal: under `rheo lsp`, a Typst `read("/<path>")` of a project file that is open in the editor with unsaved changes returns the buffer's text, the same text `World::source` already serves for that file — not the stale bytes on disk.

Touches: crates/core/src/world.rs

## Background

- `World::file` for `RheoWorld` (`rg -n 'fn file\(&self, id: FileId\) -> FileResult<Bytes>' crates`, crates/core/src/world.rs ~line 721) serves ligament/spine tokens, then a cached `slot.file`, then falls straight to `self.path_for_id(id)` + `fs::read` (`rg -n 'let data = fs::read\(&path\)' crates`).
- `RheoWorld::synthesize` (`rg -n 'fn synthesize\(&self, id: FileId\)' crates`) instead looks up `self.source_overlay.get(&rel).or_else(|| self.buffers.get(&rel))` before disk, where `rel` is the project-relative path (package ids get a `@…`-prefixed key and so never match).
- Effect: waterline's `_lib/template.typ` scans page text with `read("/" + p)` (citation and claim scans). In `rheo lsp`, those scans see the saved file, not what the author is typing.

## Steps

1. In `World::file`, before the disk read, for a project-root id (not `VirtualRoot::Package`), compute the same `rel` as `synthesize` does and, if `self.buffers.get(&rel)` has text, return `Bytes::new(text.as_bytes().to_vec())` (and cache it in the slot the same way the disk path does).
2. Add a unit test in world.rs's `mod tests`: a world with a buffer for `content/a.typ` differing from the file on disk; `World::file` on that id returns the buffer's bytes.
3. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals — needs the operator's decision first

- **Do not serve `source_overlay` (moulded) text to `read()`.** Whether a template scanning page text should see the author's text or rheo's moulded rewrite is an open design question; this bird serves only editor buffers, which are unambiguously the author's text.
- Do not change `synthesize` or the slot structure.

## VERIFY

```
cargo test --lib -p rheo-core
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

All pass, including the new test.