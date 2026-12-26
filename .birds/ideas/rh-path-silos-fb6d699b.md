---
id: rh-path-silos-fb6d699b
short-id: fb6
title: Path silos
created-at: 2026-12-26T17:46:01+01:00
priority: 1
labels:
- silos
- parked
deps: []
closed: false
---
## Status: parked, design undecided

Parked on purpose. Do not fly it until the open question below is answered and this description is rewritten with the decision.

## Goal

Let a rheo build skip whole vertebrae that belong to silos the build does not admit, so large projects compile faster: rheo's `docs/spikes/watch-rebuild-latency.md` measured 92-95 ms per rebuild for 13 pages against 626-658 ms for a full site. References from compiled vertebrae into skipped ones should then degrade or fail according to the project's policy, not panic as typos.

## Context

- `@rookery/core` is getting **named silos** (rookery repo, label `silos`). Its gate in `#idea` excludes ideas per build via `--input rookery-silo=<names>`, so they are never placed. That covers privacy but saves little time: every vertebra is still parsed and evaluated. The time saving needs rheo to not compile the files at all.
- rheo already skips files per build: `[spine] exclude` globs, applied by `SpineScan` (`rg -n '&spine.exclude' crates/core/src`, build.rs ~1481). Config tables are popped from `RheoConfigRaw.extra` by name in `TryFrom<RheoConfigRaw> for RheoConfig` (`rg -n 'raw.extra.remove' crates/core/src/config`). Build data reaches Typst through `global_context` in `crates/core/src/reticulate/spine/serialize.rs` (`rg -n 'pub fn global_context' crates/core/src`).
- Narrowed `watch` already compiles a subset and keeps cross-references working through **ligaments**: a store of records for notes whose vertebra did not run this pass. rookery's `#hyperlink` reads it.

## The open question

When rheo skips a vertebra, rookery must learn **which idea ids were skipped**, as ids only, so its existing "excluded, not typo" handling (`_excluded-ids` in core) applies. Candidates:

1. **Static scan.** rheo's `LabelSites` (`crates/core/src/parser/labels.rs`) only sees syntactic `<label>` tokens. rookery mints idea labels dynamically (`#label(id)` inside `#idea`), so a scan finds nothing unless rheo learns a rookery-specific call pattern (`#idea(name: "x")`), which goes against rheo staying generic.
2. **Ligament store, filtered to ids.** It has every note's record, but records carry titles and bodies (`idea-body:<id>` keys). A private build must receive ids only. A fresh CI build also has no store unless a full compile runs first.
3. **Declared id list.** The skipped silo's files declare their ids in a manifest that rheo passes through untouched. Simple, but it can drift.
4. **Skipped handles only.** rheo passes the skipped vertebra paths; rookery treats every unknown id as excluded in such builds. Typo detection is lost in path-silo builds.

Also undecided: whether path silos share rookery's silo names and `--input rookery-silo` selection, or have a rheo-level `[silos.<name>] paths = [..]` table and flag.

## When unparked

Rewrite this bird with the chosen option, exact steps, and a VERIFY that compares timings on a split example project (rookery's `example-rfd/` is a candidate).

Touches: crates/core/src/config/mod.rs, crates/core/src/build.rs, crates/core/src/reticulate/spine/serialize.rs, CLAUDE.md