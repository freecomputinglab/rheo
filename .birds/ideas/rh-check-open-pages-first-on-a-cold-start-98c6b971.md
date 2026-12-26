---
id: rh-check-open-pages-first-on-a-cold-start-98c6b971
short-id: '9'
title: Check open pages first on a cold start
created-at: 2026-12-10T09:27:52+01:00
priority: 1
labels:
- fix-lsp-waterline
- human
- parked
deps: []
closed: false
---
## Problem

On a cold start (the first check of an editor session) `rheo lsp` publishes nothing of its own until the whole project compiles: about 47 s on waterline's rookery. The persisted label index (its own bird, `rh-persist-the-label-index-across-sessions-cb83f104`, now retired) fixes label navigation across sessions, but not diagnostics. On the very first session in a fresh checkout, it fixes nothing at all.

## Solution

When `Build::check_in` has no baseline, first compile only the open pages. The study measured about 8 s against 47 s. Publish diagnostics and labels for the pages that read nothing from other pages, then run the full compile as today.

## Method and context

- The full design and its numbers are in `docs/lsp/spikes/cold-check.md`, section "3. The opened page first", and the second item under "Follow-ups". It names `check_round` / `subset_inputs` in `crates/core/src/build.rs` as the machinery for a subset round with empty ligaments. A page's harvested `binds` being empty is the test for "reads nothing from other pages".
- **Caveat from the study:** cross-page data (ligament values) cannot be persisted, because Typst `Value` content does not round-trip. So on a true cold start, pages that read other pages are not exact, and must not be published from the subset round.
- **Decision for you:** whether the extra complexity in `Build::check_in` is worth faster diagnostics. Navigation is not affected; that is covered by the persisted index. Optionally, persist each page's `binds` set next to the label cache, so the decision can be made before compiling.