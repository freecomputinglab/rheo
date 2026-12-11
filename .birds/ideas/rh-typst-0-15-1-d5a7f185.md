---
id: rh-typst-0-15-1-d5a7f185
short-id: d5
title: typst 0.15.1
created-at: 2026-12-10T20:32:03+01:00
priority: 3
labels:
- feat-lsp-vendor-tinymist
deps: []
closed: true
closed-at: 2026-12-11T11:41:56+01:00
---
# Builds rheo against typst 0.15.1

Goal: every `typst*` crate rheo depends on resolves to 0.15.1 from crates.io instead of 0.15.0, with
the whole test suite still green. This is the first step towards linking tinymist (the Typst language
server) into the `rheo` binary, so that `rheo lsp` no longer needs a separate `tinymist` on PATH;
tinymist's own releases target typst 0.15.1. The bump stands on its own merits too.

Touches: Cargo.toml, Cargo.lock, changelog.md

## Facts (verified at filing, in /home/lox/code/_tangled/rheo)

- The workspace pins ten typst crates under `[workspace.dependencies]`, all as caret `"0.15.0"`, with no
  `=` pins anywhere. Every crate's own Cargo.toml uses `{ workspace = true }`, so the root Cargo.toml is
  the only manifest to edit. Anchor: `rg -nF 'typst = "0.15.0"' /home/lox/code/_tangled/rheo/Cargo.toml`
  gives one hit (~line 42). The other nine sit on the lines right after it, ~42-51:
  `typst-library`, `typst-pdf`, `typst-html`, `typst-kit` (a table:
  `typst-kit = { version = "0.15.0", features = [...] }`), `typst-syntax`, `typst-utils`, `typst-layout`,
  `typst-bundle` and `typst-timing`.
- `cargo info <crate>@0.15.1` confirms that 0.15.1 exists on crates.io for all ten.
- Cargo.toml ~lines 120-126 hold commented-out `[patch]` lines for git typst. Leave them alone.
- `docs/lsp/spikes/keystroke-latency/bench/Cargo.toml` also says `typst = "0.15.0"`. It is a separate,
  throwaway crate with its own `[workspace]`, not a member. Leave it alone.
- `changelog.md` opens with `# Unreleased — user-visible changes`
  (`rg -nF '# Unreleased' /home/lox/code/_tangled/rheo/changelog.md`, one hit, line 1).

## Steps

1. In `/home/lox/code/_tangled/rheo/Cargo.toml`, change `"0.15.0"` to `"0.15.1"` on each of the ten
   typst lines in `[workspace.dependencies]`, `typst-kit`'s `version` included. Change nothing else on
   those lines.
2. Run `cargo update -p typst -p typst-library -p typst-pdf -p typst-html -p typst-kit -p typst-syntax -p typst-utils -p typst-layout -p typst-bundle -p typst-timing`
   so Cargo.lock moves to 0.15.1. If cargo complains about one of these names, run plain `cargo build`
   instead, which updates the lock for the changed requirements. Do not run a bare `cargo update`, which
   would move every other dependency too.
3. Build and run the tests (see VERIFY). If 0.15.1 changed an API rheo uses and the build fails, make
   the smallest fix at the failing call site. If a test's expected output changed, look at why before
   updating it: a cosmetic difference in typst's own output may be updated, but a lost feature must be
   reported in the landing message and not hidden.
4. In `changelog.md`, under the `# Unreleased — user-visible changes` heading, add a short `##` entry
   saying rheo now builds documents with Typst 0.15.1. Match the voice of the entries already there:
   present tense, one or two sentences.

## Non-goals

- Do not add tinymist or any `[patch]` section. Linking tinymist is a separate, later spike.
- Do not edit the docs that mention 0.15.0 (`docs/lsp/architecture.md`, `docs/spikes/*.md`,
  `docs/link-rule.md`, `packages/*`). They record what was true when they were written; the later
  tinymist spike updates `architecture.md`.
- Do not change `packages/feeds/0.1.1/typst.toml`'s `compiler = "0.15.0"`. That is the minimum compiler
  that package needs, not rheo's own version.
- Do not touch `flake.nix`.

## VERIFY

1. `rg -c '"0.15.1"' /home/lox/code/_tangled/rheo/Cargo.toml` prints at least 10.
2. `rg -A1 '^name = "typst"$' /home/lox/code/_tangled/rheo/Cargo.lock` shows `version = "0.15.1"`.
3. `just lint` exits 0 (it runs `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`).
4. `just test` exits 0.
5. `(cd tests && cargo test --test harness)` exits 0. That is the integration harness; see `TESTING.md`.