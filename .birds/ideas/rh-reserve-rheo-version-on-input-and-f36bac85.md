---
id: rh-reserve-rheo-version-on-input-and-f36bac85
short-id: f3
title: Reserve rheo-version on --input and record it, plus rheo lsp, for 0.7.0
created-at: 2026-12-10T19:14:53+01:00
priority: 2
labels:
- release-0-7-0
deps: []
closed: true
closed-at: 2026-12-10T19:24:55+01:00
---
Touches: crates/cli/src/lib.rs, docs/contract.md, changelog.md

Repo: rheo (this repo). Part of the 0.7.0 release. Found while teaching the rheo-author skill 0.7.0
(2026-12-10); the skill already documents the CURRENT behaviour, so update `skills/rheo-author/SKILL.md`
too if step 1 changes it (`rg -n 'is not\s*$|ignored from .--input' skills/rheo-author/SKILL.md`).

## Goal

rheo treats its four reserved `sys.inputs` keys the same way everywhere, the contract lists all four, and the
0.7.0 changelog mentions `rheo lsp`.

## Facts (current tree)

- Reserved keys are constants in `crates/core/src/config/mod.rs`: `RESERVED_INPUT_KEY` (`rheo-context`),
  `RESERVED_LIGAMENTS_INPUT_KEY` (`rheo-ligaments`), `RESERVED_SPINE_INPUT_KEY` (`rheo-spine`),
  `RESERVED_VERSION_INPUT_KEY` (`rheo-version`, line ~38). `[inputs]` rejects all four (`rg -n 'contains_key\(RESERVED' crates/core/src/config/mod.rs`).
- `--input` (`parse_inputs` in `crates/cli/src/lib.rs`, `rg -n 'RESERVED_' crates/cli/src/lib.rs`) rejects only
  three: `--input rheo-version=x` is accepted and then silently dropped by `build_inputs` in
  `crates/core/src/world.rs`.
- `docs/contract.md`'s inputs table (`rg -n 'Reserved keys' docs/contract.md`) names three keys and says
  "Rejected by both sources".
- `changelog.md`'s `# Unreleased` section has no entry for `rheo lsp` (`rg -n -i lsp changelog.md` prints nothing),
  although `rheo lsp` and `rheo watch --lsp` ship in 0.7.0 (`rg -n 'running rheo lsp' crates/cli/src/lib.rs`;
  `editors/nvim/README.md`).

## Steps

1. Make `parse_inputs` reject `rheo-version` like the other three, with a matching error message, and add a test
   beside `test_parse_inputs_rejects_reserved_ligaments_key`.
2. Add `rheo-version` to the contract's reserved-keys row.
3. Add a `##` entry for `rheo lsp` / `watch --lsp` to `# Unreleased`, in the section's existing register.
4. If step 1 landed, change the two SKILL.md sentences that say `rheo-version` is ignored from `--input` to say it is rejected.

## Verify

- `cargo test -p rheo-cli parse_inputs` (or the crate's actual name: see `crates/cli/Cargo.toml`) passes.
- `rg -n 'rheo-version' docs/contract.md` hits the reserved-keys row; `rg -n -i 'rheo lsp' changelog.md` hits.