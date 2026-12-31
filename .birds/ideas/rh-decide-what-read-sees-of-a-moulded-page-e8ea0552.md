---
id: rh-decide-what-read-sees-of-a-moulded-page-e8ea0552
short-id: e8e
title: Decide what read() sees of a moulded page
created-at: 2026-12-31T15:48:13+01:00
priority: 0
labels:
- fix-lsp-package-diagnostics
- austringer
- human
deps: []
closed: false
---
A Typst `read("/<path>")` of a project file goes through `World::file` in `crates/core/src/world.rs` (`rg -n 'fn file\(&self, id: FileId\)' crates`). That now serves an unsaved editor buffer before the disk, but never the Mould stage's rewrite: `source_overlay` (`rg -n 'pub source_overlay' crates/core/src/world.rs`), the per-vertebra rewritten source, reaches only `World::source` through `synthesize`. So a template that scans page text with `read()` (waterline's `_lib/template.typ` citation and claim scans) sees the author's text, while Typst compiles the moulded text.

## Decide

- **Author's text (today):** `read()` returns what the author wrote, plus unsaved buffers. Scans match what the author sees in their editor, but not what compiles.
- **Moulded text:** `World::file` also consults `source_overlay` before `buffers`, mirroring `synthesize`. Scans match what Typst compiles, but they also see rheo's rewrites, which no author typed.

**Then:** if moulded, file an agent bird to serve `source_overlay` in `World::file` (key it with `RheoWorld::rel_key`, as the buffer lookup does) with a unit test. If author's text, append the decision here and land it empty. Either way, record the rule in `docs/contract.md`.

**Done when.** The choice is recorded here and in `docs/contract.md`.