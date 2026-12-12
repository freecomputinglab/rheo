> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Deciding how rheo-analyzer injects without `sys.inputs`

**Verdict: approach 2 — teach `rheo-core` an LSP mode that inlines the
`rheo-context` dict as a Typst literal, behind one new indirection point in
`typ/rheo.typ`/`typ/metadata.typ`, rather than duplicating those two files'
logic inside rheo-analyzer (approach 1). Approach 1 is not merely more expensive; it
is unsafe in a way that has no error to catch it — two copies of the same nine
`sys.inputs` reads, one owned by rheo and one hand-maintained in rheo-analyzer,
silently diverge the moment rheo ships a `typ/rheo.typ`/`typ/metadata.typ`
edit, and nothing short of a human diff notices. Approach 2 keeps one
codebase owning both spellings, at the cost of one narrow, well-scoped
`rheo-core` change that this project cannot land itself.**

This is the answer to `docs/spike.md`'s open question 5 and the follow-on that
`docs/lsp/spikes/inline-rheo-context.md` left for "a later bird": whether the
nine-site inlining generator lives in `rheo-core` or is duplicated by hand in
`rheo-analyzer`.

## As built

Approach 2 landed. `Build::synthesize_for_lsp(format, path) -> LspPage` runs the
same scan, marrow and mould a build does and serves one file from a world in
inline mode (`WorldSpec.inline_context`), where `sys.inputs` carries neither
`rheo-context` nor `rheo-spine`. `LspPage` exposes the text plus `line_delta`
and `resolve` over the source map. Title overrides are always empty. The table
of sites below is historical; the templates now read rheo's state through two
bindings, `#let _rheo-ctx = ...` and `#let _rheo-spine(key) = ...`, and inline
mode swaps exactly those lines for literals (a unit test asserts each template
holds exactly one copy of each).

A vertebra does not restate those literals: it `#import`s `_rheo-ctx` and
`_rheo-spine` from `/.rheo/lsp/typ/rheo.typ`. A spine literal on every page made
each page one very long line, and tinymist's semantic-token and folding-range
requests slow down sharply with line length (10+ s per request on a ~870-page
project).

**`rheo-spine` gets the same treatment as `rheo-context`; `rheo-ligaments`
stays on `sys.inputs`.** Every vertebra's `rheo-context()` spreads
`spine`/`spine-flat` off `rheo-spine`, as do `_rheo-handles()` (the link
rule), `rheo-index-at()` and `rheo-metadata-all()`, so leaving it on
`sys.inputs` would break every page under the language server. Because
`rheo-spine` is an opaque store read with `.get(key)`, which a Typst dictionary
cannot answer, the substitution point is a one-line function binding rather
than a value. `rheo-ligaments` is left alone: `rheo-ligament-get` already
reads it with `default: none`, and `none` means "no ligaments this compile,
fall back to the live query" — exactly the language server's case, since a
single full compile never carries a previous harvest. The store is also an
opaque native value with no Typst literal form.

Two gaps remain. Authored marrow or package code that reads
`sys.inputs.rheo-context` directly is not rewritten, so under the language
server it sees nothing — including the documented `"rheo-context" in
sys.inputs` detection a package uses to refuse a native-Typst compile. And
`synthesize_for_lsp` re-runs package resolution and the spine scan per call.

## The nine sites, verified against rheo 0.6.4 today

`docs/lsp/spikes/inline-rheo-context.md` already enumerated these against a
sibling checkout; re-run against `/home/lox/code/_fcl/rheo` (`rg -n
'sys\.inputs' crates/core/src/`) confirms every path and line number is
unchanged.

| # | Site (file:line) | Enclosing function | Injected into | Mechanical or needs thought |
|---|---|---|---|---|
| 1 | `typ/rheo.typ:32` | `_rheo-handles()` | bundle main only | Mechanical — substitute the known `spine-flat` literal |
| 2 | `typ/rheo.typ:56` | `rheo-link-rule(handle)` | bundle main only | Mechanical — substitute the known `ext` |
| 3 | `typ/rheo.typ:87` | `rheo-page-init(handle)` | bundle main only | Mechanical — substitute the known `ext` |
| 4 | `typ/rheo.typ:88` | `rheo-page-init(handle)` | bundle main only | Mechanical — substitute the known `reset-footnotes` |
| 5 | `typ/rheo.typ:132` | `rheo-index-at(handle)` | bundle main only | Mechanical — substitute the known `spine` tree + `ext` |
| 6 | `typ/metadata.typ:21` | `rheo-title-override(handle)` | bundle main only | Mechanical, but the value is compile-derived, not synthesis-time: real builds populate `title-overrides` only on a gated second pass (`Build::compile_bundle_once`) reading back real `DocumentInfo`. LSP mode is single-pass like the ordinary case, so it always inlines `()` — the same value the ordinary single pass already sees. No thought needed, just don't expect this array to ever be non-empty under LSP mode. |
| 7 | `typ/metadata.typ:60` | `rheo-metadata-all()` | bundle main only | Mechanical — substitute the known `spine-flat` |
| 8 | `synth/source_injector.rs:26-27` (`TARGET_POLYFILL`) | the `target()` polyfill | every file (per-file, gated by `polyfill_target`) | Mechanical — substitute the known `target` |
| 9 | `synth/typst_source.rs:207-211` | the `rheo-context()` binding (`TypstStmt::ContextBinding`) | every vertebra (per-vertebra) | Mechanical — proven by compile in the earlier spike |

All nine are mechanical in the sense that every value is known before the
Typst compile even starts (LSP mode has already resolved the whole
`VirtualSpine` to serve any file at all). None reads something only knowable
mid-compile. The one wrinkle (row 6) is not a hard case, just a fact to state
plainly: LSP mode's `title-overrides` is always empty, matching the ordinary
single-pass build rather than the gated second pass.

## How stable are these sites

Two different kinds of thing are living at "reads `sys.inputs`", and they
carry very different risk:

- **Rows 8 and 9** (`target()` polyfill, `rheo-context()` binding) are Rust
  string constants/format strings that `SourceInjector`/`TypstStmt` themselves
  own and render. They are the officially documented author-facing surface —
  `rheo.typ`'s own header comment says outright "There is no `rheo-target()`
  helper — use `target()` directly", and `rheo-context()` is the binding every
  vertebra gets for free. This is settled API: central to rheo's design, and
  the two sites the earlier spike already proved compile identically when
  inlined.
- **Rows 1-7** are Typst source text living inside `typ/rheo.typ` and
  `typ/metadata.typ` — files rheo ships and can rewrite freely between
  releases, `include_str!`'d or `#import`'d wholesale rather than
  Rust-generated per call. Four of the six named functions carrying them
  (`_rheo-handles`, plus the internal `_rheo-index-find`/`_rheo-href`
  helpers they lean on) are underscore-prefixed — marked internal to the
  template, never called by an author directly. These are incidental
  plumbing behind the settled API (`rheo-index()`, `rheo-metadata()`, the
  link `#show` rule), not API themselves, and they are exactly the surface a
  rheo release is free to edit without anyone calling it a breaking change to
  `rheo-context()`.

That asymmetry is the whole argument against approach 1: rows 8-9 are cheap
and safe for rheo-analyzer to duplicate on its own, because they are a narrow,
versioned Rust contract already proven stable by compilation. Rows 1-7 are
not — duplicating them means rheo-analyzer vendoring the literal text of two
template files it doesn't own, version-pinned, with no compiler or test
anywhere that fails when rheo edits them.

## What approach 1 (post-process in rheo-analyzer) actually costs

Not "needs no cooperation from another repo" for free. It requires rheo-analyzer to
carry a hand-maintained copy of the substitution logic for `typ/rheo.typ` and
`typ/metadata.typ`'s six sites, pinned to whatever rheo version the project
depends on. Every rheo release that touches either file — even an unrelated
docstring edit near one of these functions, let alone an actual template
change — is a silent-drift hazard: nothing fails to compile, nothing warns,
the LSP just quietly starts inlining a value that no longer matches what a
real build would compute, or fails to notice a seventh read the next rheo
release added. Detecting drift would require rheo-analyzer to diff `typ/rheo.typ`
against its last-known copy on every rheo version bump — machinery this
project would have to build and maintain forever, for a problem approach 2
makes structurally impossible.

## The rheo-core change (approach 2), precise enough to file

The six template-file sites (rows 1-7) do not need to move to Rust — they need
one shared local binding instead of six inline reads, so the LSP-mode
injector has exactly one substitution point per template file instead of six
scattered ones:

1. In `crates/core/src/typ/rheo.typ`, add one line near the top:
   `#let _rheo-ctx = sys.inputs.at("rheo-context", default: (:))`. Rewrite the
   five reads in `_rheo-handles()`, `rheo-link-rule(handle)`,
   `rheo-page-init(handle)` (both), and `rheo-index-at(handle)` to read off
   `_rheo-ctx` instead of `sys.inputs.at("rheo-context", ...)` /
   `sys.inputs.rheo-context`. Behavior for a real build is unchanged — `_rheo-ctx`
   *is* `sys.inputs.rheo-context`, just named once.
2. In `crates/core/src/typ/metadata.typ`, same pattern: add its own
   `#let _rheo-ctx = sys.inputs.at("rheo-context", default: (:))` (it's a
   separately-imported module, so it needs its own copy of the line — that's
   fine, it's one line), and rewrite `rheo-title-override(handle)` and
   `rheo-metadata-all()` to read off it.
3. Give `SourceInjector` an LSP mode: a new constructor field (e.g.
   `inline_context: Option<TypstLiteral>`) that, when set, makes `main()`
   (and, for the `target()`/`rheo-context()` sites, `vertebra()`) emit one
   extra statement — `#let _rheo-ctx = (<serialized literal>)` — spliced ahead
   of the `rheo.typ`/`metadata.typ`/context-binding/polyfill text, instead of
   leaving those reads pointed at `sys.inputs`. Feed it from the *same*
   `VirtualSpine::global_context(...)` call rheo already makes for the real
   `sys.inputs` path (`world.rs`'s `build_inputs`), so the two paths share one
   `TypstLiteral` construction and cannot diverge by construction. Rows 8-9
   need no template-side change at all — the injector already renders them as
   `format!` strings and can substitute the literal directly at the same call
   site.
4. Widen `synth`'s visibility from `pub(crate)` (`crates/core/src/lib.rs:13`)
   to a narrow public surface — `TypstLiteral`, `SourceMap`, `AuthoredFile`,
   and the new LSP-mode entry point on `SourceInjector` — so rheo-analyzer can reach
   it without depending on rheo internals wholesale. This is `docs/spike.md`'s
   own open question 6, already on record as needed regardless of this
   decision.

This is small and self-contained: eight one-line substitutions in two Typst
files rheo already owns, one new constructor parameter and one new statement
in an injector rheo already assembles per compile, and one visibility change
already anticipated. It needs no new data flow — every value it needs is
already computed for the real `sys.inputs` path.

## A fourth approach

None found. "Seed the values some third way" (a generated module the prefix
imports, or a tinymist facility) was the candidate this bird was asked to look
for; nothing in `docs/spike.md`'s tinymist survey (`--input` strings only, no
preprocessing hook, no source-map notion) or in this bird's own reading of
`rheo-core` suggests a channel narrower than "control the text the compiler
sees," which is what both approach 1 and approach 2 already do. There isn't a
third mechanism, only the question of who owns the substitution.

## What this means for the rewriting bird

- Assume the target design is: rheo's LSP synthesis calls into `rheo-core`'s
  new LSP-mode entry point (once it lands) and receives back text that
  already has all nine sites inlined, plus the `SourceMap`/line-delta it
  already needs for position translation. The rewriting bird should not plan
  to parse or template `typ/rheo.typ`/`typ/metadata.typ` text itself.
- This decision has a real dependency: the rheo-core change above should be
  filed as its own bird in rheo's tracker before — or in parallel with — the
  rewriting bird, since the rewriting bird's happy path assumes the LSP-mode
  entry point exists.
- Do not fall back to approach 1 as an interim measure without saying so
  explicitly and treating the vendored copy as tracked debt: if the rewriting
  bird ships before the rheo-core change lands, inlining rows 8-9 alone (the
  cheap, Rust-owned sites) is safe on its own, but inlining rows 1-7 by
  hand-copying `typ/rheo.typ`/`metadata.typ` text is exactly the fragile,
  undetectable-drift path this document argues against — if that path is
  taken anyway for schedule reasons, pin it to an exact rheo version and add
  a re-sync step to every rheo upgrade, rather than letting it drift silently.
- The `title-overrides` value (row 6) is always `()` under LSP mode — the
  rewriting bird does not need to reconstruct the gated second-pass behavior.
