---
id: rh-lsp-spine-import-45b0d781
short-id: '45'
title: lsp spine import
created-at: 2026-12-12T09:54:17+01:00
priority: 5
labels:
- feat-rheo-lsp
deps: []
closed: true
closed-at: 2026-12-12T09:57:18+01:00
---
# Imports the spine into each language-server page instead of restating it

Goal: every page `rheo lsp` hands tinymist stops carrying the project's whole spine as a literal. Today each
synthesized vertebra begins with `#let _rheo-ctx = (...)` and `#let _rheo-spine(key) = (...)` written out in
full. On a large project (waterline's `rookery`, ~870 files), that spine literal is one ~280 KB line on every page.
tinymist's `textDocument/semanticTokens/full` takes 10–14 s on such a page, and `foldingRange` takes 0.6 s.
The same text with the literal split across lines takes 0.07 s and 0.005 s. The editor re-requests both on
every keystroke, so requests pile up and tinymist pins every core while its memory grows without bound.
The fix replaces the two literal lines with one import of those two names from the support module that
already defines them with the same values.

Touches: crates/core/src/synth/source_injector.rs, crates/cli/src/lsp/synth.rs, docs/lsp/sys-inputs-free-injection.md

## Background (already researched — do not re-derive)

- `InlineContext` (in `crates/core/src/synth/source_injector.rs`) holds two strings: `context`
  (`#let _rheo-ctx = <literal>`) and `spine` (`#let _rheo-spine(key) = <literal>.at(key, default: none)`).
  `InlineContext::inline` substitutes those same two lines into rheo's template modules `typ/rheo.typ`
  and `typ/metadata.typ`. The language server serves those modules from `.rheo/lsp/typ/rheo.typ` and
  `.rheo/lsp/typ/metadata.typ`, both in rheo's own world (`SourceInjector::template_at`) and on disk for
  tinymist (`RheoProject::write_support_files` in `crates/cli/src/lsp/synth.rs`). Both copies already hold
  the inlined literals: on disk, `.rheo/lsp/typ/rheo.typ` reads `#let _rheo-ctx = (rheo-version: ...`.
- `crates/core/src/typ/rheo.typ` defines `_rheo-ctx` and `_rheo-spine` as top-level `#let`s, so they can be
  imported by name. A prior spike (`docs/lsp/spikes/keystroke-latency.md`) already used
  `#import "/typ/rheo.typ": _rheo-spine as _lsp-spine` successfully.
- `InlineContext::bindings` returns `format!("{}\n{}\n", self.context, self.spine)`. Its only caller is
  `SourceInjector::vertebra`, which prepends it to each vertebra's inlined generated text. That text then
  defines `rheo-context()` by reading `_rheo-ctx` and `_rheo-spine`, so the two names must be in scope
  before it, which is the position the import keeps.
- Each vertebra's generated text already imports from the relocated module (the index helper emits
  `#import "/.rheo/lsp/typ/rheo.typ": rheo-index-at` in inline mode), so one more root-absolute import
  from that same path is an established pattern.
- The path is `InlineContext::module_path(RHEO_TEMPLATE_MODULE_PATH)`, which is `.rheo/lsp/typ/rheo.typ`
  (`RHEO_TEMPLATE_MODULE_PATH = "typ/rheo.typ"`, `LSP_SUPPORT_DIR = ".rheo/lsp"`). Both constants are
  already used in `source_injector.rs`. The import needs a leading `/` (root-absolute), since vertebrae
  sit at every depth.

## Steps

1. Find `bindings`:
   `rg -n 'fn bindings\(&self\) -> String' crates/core/src` (one hit, `impl InlineContext`, near line 157).
   Change its body to return the single import line, ending in a newline:

   ```rust
   format!(
       "#import \"/{}\": _rheo-ctx, _rheo-spine\n",
       Self::module_path(RHEO_TEMPLATE_MODULE_PATH)
   )
   ```

   Rewrite its doc comment to say it is the import that brings the template module's inlined
   `_rheo-ctx` and `_rheo-spine` into a vertebra's scope, so the spine literal lives once, in that
   module, rather than in every page. Keep it to one or two lines. `bindings` no longer reads
   `self.context` or `self.spine`. Leave both fields, because `inline` still uses them. If clippy reports
   `&self` as unused, make `bindings` an associated function (`fn bindings() -> String`) and update its
   one caller.
2. Leave the caller alone:
   `rg -n 'inline.bindings\(\) \+ &inline.inline' crates/core/src` (one hit, `SourceInjector::vertebra`).
   Change it only if step 1 made `bindings` an associated function.
3. Update the test that pins the old literals. Find it with
   `rg -n 'fn inlined_context_leaves_no_context_or_spine_read_on_sys_inputs' crates/core/src`
   (one hit, in `source_injector.rs`'s tests, near line 470). It asserts that the vertebra text contains
   `#let _rheo-ctx = (target: "html")` and a `#let _rheo-spine(key) = (spine-flat: ()).at(` line.
   Replace those two assertions on the **vertebra** text with:
   - the vertebra text contains `#import "/.rheo/lsp/typ/rheo.typ": _rheo-ctx, _rheo-spine`;
   - the vertebra text does **not** contain `#let _rheo-spine` or `#let _rheo-ctx`.
   Leave the loop over `texts` above them unchanged.
4. In `crates/cli/src/lsp/synth.rs`'s tests, add one assertion to the test found by
   `rg -n 'fn synthesized_text_carries_rheo_context' crates/cli/src` (one hit, near line 403): the page text
   does not contain `#let _rheo-spine`. This pins the regression at the layer tinymist sees.
5. Docs. In `docs/lsp/sys-inputs-free-injection.md`, find
   `rg -n '#let _rheo-spine\(key\) = \.\.\.`, and inline' docs/lsp` (one hit, near line 29). That passage
   describes the two binding lines that inline mode swaps for literals. Right after the paragraph containing
   it, add one or two sentences: a vertebra does not restate the literals, but `#import`s `_rheo-ctx` and
   `_rheo-spine` from `/.rheo/lsp/typ/rheo.typ`. A spine literal on every page made each page one very long
   line, and tinymist's semantic-token and folding-range requests slow down sharply with line length (10+ s
   per request on a ~870-page project). Do not rewrite the surrounding text, the numbered plan further down
   that file, or anything under `docs/lsp/spikes/` (spike records are history).
6. Run `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do not change `InlineContext::inline`, `relocate`, `template_at`, `TEMPLATE_MODULES`, or the template
  `.typ` files. The modules must keep their inlined literals; they are what the import reads.
- Do not change how the spine literal is serialized (no pretty-printing or line-splitting). The import
  removes it from pages entirely.
- Do not touch `crates/cli/src/lsp/proxy.rs` or request handling (no throttling of semantic tokens).
- Do not change the non-inline (build) path: with no inline context, `vertebra` must produce exactly what
  it does now.
- Do not edit anything under `docs/lsp/spikes/`.

## VERIFY

1. `cargo test --lib -p rheo-core synth::source_injector` passes, including the updated
   `inlined_context_leaves_no_context_or_spine_read_on_sys_inputs`.
2. `cargo test --lib -p rheo-core world` passes. `lsp_page_reports_the_line_its_authored_text_starts_on`
   and the `context_world` tests compile vertebrae that read `_rheo-ctx`, which proves the import resolves
   in rheo's own world.
3. `cargo test --lib -p rheo lsp` passes, including `synthesized_text_carries_rheo_context`,
   `support_files_outlive_the_session`, and the line-delta tests.
4. `cargo test` (whole workspace, unit) passes, and `cargo fmt --check && cargo clippy -- -D warnings` is clean.

## Human follow-up (not for the worker)

End-to-end check on waterline `rookery`: drive `rheo lsp` built from this change, send `semanticTokens/full`
on an open page, and confirm tinymist stays near idle CPU. rookery's `rheo.toml` pins `version = "0.6.4"`,
and this tree is 0.7.0, so that check needs a copy of rookery with its version line edited, or a release.
It cannot run inside the flight.