---
id: rh-rheo-ci-and-compat-engine-and-speed-010f088f
short-id: '01'
title: 'rheo: ci and compat engine and speed'
created-at: 2026-12-10T17:05:23+01:00
priority: 1
labels:
- tangled-migration-ci-speed
- human
deps: []
closed: false
---
> Moved from the tangled_migration tracker (`/home/lox/box/tangled_migration`) on 2026-12-10.

**Human bird.** A judgement call about CI speed against risk, then a trial only the hosted spindle can measure.

## Problem

`ci.yml` and `compat.yml` in rheo run on `engine: microvm`, `image: nixos`. The guest builds and activates its
NixOS config before any step runs, so every run pays a fixed startup cost. The operator asked (2026-12-10) whether
nixery plus a plain Rust/cargo setup would be faster.

## What is known (2026-12-10)

- `cache:` works on every engine (https://tangled.org/docs/spindles/workflows/), nixery included, but saving needs
  `zstd` in the image, and entries are scoped per engine: switching costs one cold run.
- nixery gives each step a fresh container; only the workspace persists. rheo already keeps its toolchain in the
  workspace (`.ci/rustup`, `.ci/cargo`), so that part carries over.
- The dominant cost is compiling rheo, which the cache already covers either way. The saving is microvm startup
  per workflow.
- Risks on nixery: rustup's downloaded toolchain must run in the container (nixpkgs' rustup patches it on NixOS;
  in a nixery image that is unverified), and `pkg-config`/`openssl` discovery for `openssl-sys` may need
  `openssl.dev` and `PKG_CONFIG_PATH` set by hand.
- A cheaper win, whatever the engine: `compat.yml` is its own workflow, so every push boots a second VM, restores a
  second cache, and compiles the `tests/` workspace again just to run `cargo test --test compat`. Folding it into
  `ci.yml` as a last step (with `RUN_COMPAT_TESTS=1` set on that step only) drops a whole VM per push.

## Decide

- **Fold compat into ci:** yes / no (recommended: yes; no engine risk).
- **Engine:** stay on microvm / trial nixery on `compat.yml` first (smaller), compare its wall time with microvm
  over a few runs, then decide for `ci.yml` (recommended: only if the fold is not enough).

## Method

Write the decisions here. A fold is an ordinary agent bird once decided: offer to file it. A nixery trial is
best done by hand on a branch with a pull request into `main`, since only the hosted spindle shows the timing.

**Done when.** The decisions are written into this bird, and any follow-up is filed.