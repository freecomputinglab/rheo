> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Spike: inlining `rheo-context` as a literal

**Verdict: YES, the substitution holds — `rheo-context()`'s
`..sys.inputs.rheo-context` spread can be replaced by a literal dict spliced
directly into the prefix, and Typst evaluates it identically (confirmed by
compiling a hand-inlined page under plain `typst` and reading the result back
out of the compiled PDF). But `rheo-context()` is not the only `sys.inputs`
reader: `crates/core/src/typ/rheo.typ` and `crates/core/src/typ/metadata.typ`
between them read `sys.inputs` directly six more times, and the `target()`
polyfill (`crates/core/src/synth/source_injector.rs`) is a seventh, separate
site. All seven would need the same treatment — inlining only the
`rheo-context()` binding and leaving these untouched reintroduces the exact
"stock tinymist can't reproduce this" problem one level down, since none of
them is reachable through `--input` either. This confirms `docs/spike.md`'s
open question 5 rather than closing it: the inlined-literal trick is sound,
but its surface is the whole of `typ/`, not one function.**

Paths below are repo-relative, rheo 0.6.4. This bird's own work lives under `spikes/inline-context/` in this
flight; nothing in rheo itself was edited — only read and compiled via
`cargo run`.

## 1. Every `sys.inputs` reader under `crates/core/src/typ/`

```
rg -n 'sys\.inputs' crates/core/src/typ/
```

Seven direct reads, in two files:

`crates/core/src/typ/rheo.typ` (injected **once**, into the bundle main only
— see `SourceInjector::main`, `source_injector.rs:66-82` — never per
vertebra):

- `_rheo-handles()` (line 32) — `sys.inputs.at("rheo-context", …).spine-flat`,
  the membership set for cross-vertebra link validity.
- `rheo-link-rule(handle)` (line 56) — `sys.inputs.at("rheo-context", …).ext`,
  read per `#link` to build the per-format href.
- `rheo-page-init(handle)` (lines 87-88) — `sys.inputs.rheo-context.ext` and
  `.reset-footnotes`, read once per page to decide the footnote-counter reset.
- `rheo-index-at(handle)` (line 132) — `sys.inputs.rheo-context.spine` (the
  full tree, not `spine-flat`) and `.ext`, for the default directory-index
  renderer.

`crates/core/src/typ/metadata.typ`:

- `rheo-title-override(handle)` (line 21) —
  `sys.inputs.at("rheo-context", …).title-overrides`.
- `rheo-metadata-all()` (line 60) — `sys.inputs.rheo-context.spine-flat`.

An eighth site sits just outside `typ/` but matters just as much:
`TARGET_POLYFILL` in `crates/core/src/synth/source_injector.rs:26-27` — the
`target()` polyfill injected per file (gated by `polyfill_target`) — reads
`sys.inputs.rheo-context.target` directly, independent of the
`rheo-context()` binding entirely (a page can call `target()` without ever
calling `rheo-context()`).

`rheo-context()` itself (`TypstStmt::ContextBinding`,
`crates/core/src/synth/typst_source.rs:207-211`, emitted per vertebra via
`VirtualSpine::vertebra_injections`, `spine.rs:558-589`) is the ninth and
only per-vertebra site:

```
#let rheo-context() = (handle: "intro", metadata-of: rheo-metadata, ..sys.inputs.rheo-context)
```

So the honest count is: one per-vertebra spread (`rheo-context()`), one
per-file polyfill (`target()`), and six reads scattered through the
once-injected `rheo.typ`/`metadata.typ` that only the bundle-main compile
ever sees today. `docs/spike.md`'s own design section (`Inline the context
instead of configuring it`) already anticipated the `target()` half of this
("rewrites the `target()` polyfill the same way") but did not name the other
six — this spike's main addition is that list.

## 2. Does the inlined form compile identically under plain `typst`?

**Yes, for the part tested.** `typst` 0.14.2 is on `PATH`; rheo pins Typst
`0.15.0` (`Cargo.toml:35`) — a real mismatch, and it bites twice:

- `typst compile` on 0.14.2 has no HTML export unless built with
  `--features html` ("html export is only available when `--features html`
  is passed"), so the HTML-target smoke test below was compiled to PDF
  instead — the page kind doesn't affect whether `rheo-context()` evaluates.
- Typst 0.14.2 has no global `target()` function at all
  (`error: unknown variable: target`) — it is a Typst-0.15 addition, so the
  `target()` polyfill's `else { std.target() }` fallback branch cannot even
  be parsed against 0.14's `std` module ("module `global` does not contain
  `target`"). This is a second, independent reason the polyfill needs its own
  inlined rewrite for an LSP that only has 0.14-class tooling available, on
  top of the `sys.inputs` problem in section 1.

With the `target()` call removed, the rest compiles clean. The hand-inlined
page, compiled with plain `typst compile` (no rheo, no `--input`):

```typst
#let rheo-metadata(handle) = (:)
#let rheo-context() = (handle: "intro", metadata-of: rheo-metadata, ..(
  spine: (
    (title: "Intro", handle: "intro", path: "content/intro.typ", synthesized: false, children: ()),
    (title: "Chapters", handle: none, path: none, synthesized: false, children: (
      (title: "One", handle: "chapters:one", path: "content/chapters/one.typ", synthesized: false, children: ()),
    )),
  ),
  spine-flat: (
    (handle: "intro", path: "content/intro.typ", title: "Intro", synthesized: false),
    (handle: "chapters:one", path: "content/chapters/one.typ", title: "One", synthesized: false),
  ),
  rheo-version: "0.6.4",
  target: "html",
  ext: "html",
  reset-footnotes: true,
  title-overrides: (),
))

#set document(title: "Intro")

= Intro

This is #rheo-context().handle of #rheo-context().spine-flat.len() pages.
```

compiled (`typst compile intro-inlined-notarget.typ intro-inlined-notarget.pdf`,
exit 0) and, read back with `pdftotext`, rendered:

```
Intro
This is intro of 2 pages.
```

— exactly what a real rheo build's `rheo-context()` would produce for that
page. The dict-spread, `.at(handle: …)` construction, and `.spine-flat.len()`
call all behave identically whether the dict comes from `sys.inputs` or from
a literal spliced inline. See
`spikes/inline-context/manual-compile/intro-inlined.typ` (the full version,
with the `target()` call, which fails as described above) and
`intro-inlined-notarget.typ` (the isolated success case) in this flight.

## 3. The real injected prefix, from a real rheo build

Built a two-page project at `spikes/inline-context/` (`content/intro.typ`,
`content/chapters/one.typ`) and compiled it for real:

```
cargo run -- compile <path>/spikes/inline-context --html --emit-bundle-source
```

`--emit-bundle-source` (confirmed via `cargo run -- compile --help`) writes
`<build_dir>/html/.rheo-bundle.typ` — but this is `moulded.main`
(`build.rs:789`), the bundle **body** (the `#document(...)` blocks assembled
by `BundleSource::render`), taken *before* `SourceInjector::main` wraps it
with the polyfill/`rheo.typ`/metadata-helper prefix. That prefix itself is
never written to disk by any CLI flag — it's assembled in memory per compile
(`source_injector.rs:66-82`). The emitted body for the two-page project:

```typst
#document("chapters/one.html", format: "html", title: [One])[
  #rheo-page-init("chapters:one")
  #show link: rheo-link-rule("chapters:one")
  #figure([#rheo-handle-title("chapters:one", [One])], kind: "rheo-handle", supplement: none) <chapters:one>
  #figure([#rheo-handle-title("chapters:one", [One])], kind: "rheo-handle", supplement: none) <chapters:one.typ>
  #include "content/chapters/one.typ"
]

#document("chapters.html", format: "html", title: [Chapters])[
  ...
]

#document("intro.html", format: "html", title: [Intro])[
  #rheo-page-init("intro")
  #show link: rheo-link-rule("intro")
  #figure([#rheo-handle-title("intro", [Intro])], kind: "rheo-handle", supplement: none) <intro>
  #figure([#rheo-handle-title("intro", [Intro])], kind: "rheo-handle", supplement: none) <intro.typ>
  #include "content/intro.typ"
]
```

The actual per-vertebra prefix that `RheoWorld` synthesizes around
`content/intro.typ` when that `#include` is resolved (per
`SourceInjector::vertebra`, `source_injector.rs:88-130`, and
`VirtualSpine::vertebra_injections`, `spine.rs:558-589`, reconstructed
statement-for-statement from their `Display` impls in `typst_source.rs`,
since no CLI flag writes it out):

```typst
// Polyfill target() to return rheo's output format from sys.inputs
#let target() = if "rheo-context" in sys.inputs and "target" in sys.inputs.rheo-context { sys.inputs.rheo-context.target } else { std.target() }

#import "/typ/metadata.typ": rheo-metadata-impl
#let rheo-metadata(handle) = rheo-metadata-impl(handle)

#let rheo-context() = (handle: "intro", metadata-of: rheo-metadata, ..sys.inputs.rheo-context)

#import "/typ/rheo.typ": rheo-index-at

#let rheo-index() = rheo-index-at(rheo-context().handle)

<content/intro.typ's own body>
<metadata beacon epilogue — TypstStmt::MetadataBeacon>
```

(no `[spine] prelude` in this project, so `project_splice` is empty; the
epilogue is the metadata beacon since the layout is `OnePerVertebra`.) Only
one line of this (`rheo-context()`'s spread) is what the bird asks about;
`target()`'s `#let` above it is the other line this spike found needs the
identical treatment.

## 4. Size of the serialized literal for a 50-page spine

Built a real 50-page synthetic project
(`spikes/inline-context/fifty-pages/`, `content/page-01.typ` … `page-50.typ`)
and compiled it for real — `cargo run -- compile … --html`, "found 50 Typst
files … wrote HTML output written=50" — to confirm the handle/path/title
shape (`page-01`, `content/page-01.typ`, path-derived title) matches what
`VirtualSpine::global_context`/`node_literal`/`spine_flat`
(`crates/core/src/reticulate/spine/serialize.rs`) actually produce, since no
CLI flag surfaces the literal itself for direct measurement (it's built as a
`Value::Dict` at `world.rs:58` and only ever handed to the Typst compiler in
memory, not written to disk).

With the shape confirmed, reproduced `TypstLiteral::serialize()`
(`crates/core/src/synth/typst_literal.rs:38-58`) and
`global_context`/`spine_tree`/`spine_flat`
(`serialize.rs:42-138`) exactly in a standalone script (not part of rheo or
rheo-analyzer — `spikes/inline-context/manual-compile/../` — see
`measure_literal.py` referenced below) to get a real byte count for a flat
50-page spine, one target/ext pair, no title-overrides:

| pages | serialized bytes |
|---|---|
| 50 | 9,621 |
| 100 | 19,127 |
| 500 | 97,527 |

~192 bytes/page, linear as expected (`spine` and `spine-flat` both carry one
dict per page — the tree happens to be flat here, so `spine` and
`spine-flat` are the same size; a project with directory nesting would add a
constant per group node on top). At editor scale (a handful of open buffers)
this duplication is exactly the "untroubling" cost `docs/spike.md` already
called out for `[spine] prelude`; it would become worth debouncing/caching
only if an LSP proxy re-synthesized and re-sent every open file's full text
on every keystroke rather than only the edited one.

## Closing note for rheo itself

Nothing here asks rheo to change — the substitution is sound as literal
Typst, not something rheo's own `TypstLiteral`/`Display` machinery would need
to grow a new shape for. If `rheo-analyzer` goes ahead with the inlining design,
the concrete follow-on work belongs to `rheo-analyzer`, not `rheo`: an LSP-mode
prefix generator has to inline **all nine** sites above (the per-vertebra
`rheo-context()` spread, the per-file `target()` polyfill, and the six reads
in `rheo.typ`/`metadata.typ` that today only ever run inside the once-injected
bundle main), not just the one this bird was filed to check. Whether that
generator lives in `rheo-core` behind a narrower public surface (as
`docs/spike.md`'s question 6 already proposes for `SourceMap`) or is
duplicated by hand in `rheo-analyzer` is a design question for that later bird, not
this one.
