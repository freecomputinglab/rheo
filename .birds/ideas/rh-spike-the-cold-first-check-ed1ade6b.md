---
id: rh-spike-the-cold-first-check-ed1ade6b
short-id: e
title: Spike the cold first check
created-at: 2026-12-10T08:58:50+01:00
priority: 2
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T09:25:00+01:00
---
## Problem

When the editor opens a page in a large rheo project, `rheo lsp`'s label features (go-to-definition, hover, label completion) and project-wide diagnostics stay empty until the first `Build::check_in` finishes. On waterline's rookery (about 870 `.typ` files) that first check takes about 30 s, and a full `rheo compile --html` there took 46 s on 2026-12-10.

The existing spike `docs/lsp/spikes/check-latency.md` solved the *later* checks: `Build::check_in` narrows to the changed pages and takes about 1.4 s after one edit. Under "Options", item (iv), it explicitly left the cold first check out of scope ("a persistent cross-process cache"). This spike scopes that gap.

A separate change adds an in-editor "rheo: checking the project" progress indicator, so the wait is no longer silent. This spike is about making the wait shorter, or making label features useful during it.

## Deliverable

A design study, **not an implementation**: a new file `docs/lsp/spikes/cold-check.md`, in the same shape as `check-latency.md`:
- a bold **Verdict** paragraph at the top
- `## What was measured`
- `## Options`
- `## Recommendation`
- a closing `## Follow-ups`, listing each recommended change as a one-line title plus a short paragraph

Do not file birds yourself; the operator files follow-ups from that list.

## Questions the study must answer

1. **Where do the ~30 s go?** Break the cold first check into phases with the project's own timing log: `RUST_LOG=rheo=debug ... 2>&1 | grep 'phase='` (the convention is documented on the doc comment found by `rg -nF 'ONE FIELD NAME AND ONE UNIT' crates`). Compare with the older `docs/spikes/rookery-compile-profile.md`, which found Typst iterations 3 and 4 dominating.
2. **Persisted label index.** Evaluate writing the last successful check's `LabelIndex`, and optionally its diagnostics, to disk under the project's build dir, then loading it at `initialize` so label features answer immediately, marked stale until the first check lands. The index is `struct LabelIndex` in `crates/core/src/labels.rs` (`rg -nF 'pub struct LabelIndex' crates`). There is already a syntax-only seed at initialize, `EditorSession::seed_labels` in `crates/cli/src/lsp/proxy.rs` (`rg -nF 'fn seed_labels(&self' crates`), which only finds literal markup labels, not template-minted ones like `idea:x`. Cover:
   - the cost of serializing about 3,400 labels
   - invalidation (`rheo.toml` or prelude changes, files edited while the editor was closed)
   - where the file lives
   - whether stale sites can mislead
3. **Open page first.** Can the first check compile the opened page (and what it needs) before, or instead of, the whole bundle, so that page's own diagnostics arrive early? Look at how `Build::check_in` and its narrowing (`rg -nF 'fn check_narrowed' crates`) choose pages, and say plainly if the bundle model makes this impossible, and why.
4. **Cross-process Typst caching.** Confirm or refute that `comemo` state cannot persist across processes, so that a long-lived daemon shared by `rheo lsp` and `rheo watch` would be the only way to keep a warm cache. Estimate that design's cost only roughly; do not design it in full.
5. **Cheaper cold compile.** Are there obvious wins in the cold compile itself (e.g. the iteration count), using the phase breakdown from question 1?

## How to measure

- Reuse the ignored benchmark `crates/core/tests/check_latency.rs`: `RHEO_CHECK_BENCH=<project dir> cargo test --release -p rheo-core --test check_latency -- --ignored --nocapture`, as described in `check-latency.md` under "What was measured". Extend it in place if a new timing is needed. Keep it `#[ignore]` and inert without the env var.
- Measure against a **scratch copy** of `/home/lox/code/waterline/rookery`, copied into a temp dir with its build output excluded. Never write into `/home/lox/code/waterline`. That project resolves its `@rookery` packages from `/home/lox/code/_fcl/rookery`, a read-only local path, through its `rheo.toml` `[packages]` section. If that path is unavailable, use the largest project in `../rheo-tests` and say so in the doc.
- Release builds only. Note the machine and load, as `check-latency.md` does.

## Non-goals

- Do not change `rheo lsp`, `Build::check_in` or any non-test source file. The only code change allowed is extending the ignored benchmark test.
- Do not implement a persisted index or a daemon.
- Do not revisit the narrowed later-check path; `check-latency.md` settled it.

## Verify

- `docs/lsp/spikes/cold-check.md` exists and has the headings `## What was measured`, `## Options`, `## Recommendation` and `## Follow-ups`, and a bold verdict paragraph at the top.
- The doc answers questions 1 to 5 above, each with a measured number or a cited code location.
- If the benchmark test was edited: `cargo test -p rheo-core --test check_latency` still passes (the test stays ignored and inert), and `just lint` passes.

Touches: docs/lsp/spikes/cold-check.md, crates/core/tests/check_latency.rs