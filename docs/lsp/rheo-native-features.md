# Design: what `rheo lsp` answers itself

**Verdict: the rheo-native layer is smaller than it looked, and its most important
member was missing from every list. The page child reports `label <x> does not
exist in the document` under every cross-page link and every `@handle` reference,
because a page compiled alone never contains the bundle root's handle anchors, and
nothing filed yet removes those errors. Dropping them, using the label index rheo
already builds for go-to-definition, comes first. After that come
documentation on rheo's injected bindings, which needs no proxy code (tinymist
already shows `///` comments on hover), and giving the `[spine] prelude` file
rheo's context, so that editing it, or jumping into it from a page, stops landing
in the wrong place. Handle completion and label definition/hover are already
filed. Everything else is either free (tinymist answers it once the page text is
synthesized) or needs a public view of the spine that `Build` does not offer, and
is named here rather than filed.**

Paths are repository-relative; line numbers are hints as of this writing.

## Three kinds of feature

- **Routable.** tinymist answers it, because the answer is in Typst text one of
  the two children holds (the page child compiles the open vertebra's synthesized
  text; the bundle child compiles `rheo_spine.typ`). The proxy's only job is to
  send the request to the right child and translate positions back. Cheap.
- **Proxy post-processed.** A child answers, and the proxy filters, ranks or
  rewrites the answer before forwarding it. Cheap, if the data it filters by is
  available.
- **Proxy-answered.** No child can answer, because the facts live only in rheo's
  spine or in rheo's own compile. The proxy builds the response from rheo-core.
  Real work, and usually a rheo-core surface.

## Candidates

| # | Feature | Kind | What it needs | rheo-core change? | Status |
|---|---|---|---|---|---|
| 1 | Complete a handle or any label after `@` / inside `#link(<` | Post-processed | The bundle child's completion list (`docs/lsp/spikes/tinymist-label-completion.md`: every label shape arrives, unfiltered) | No | Filed: `rh-rank-label-completions-from-the-bundle-0e0c1f6f` |
| 2 | Go to definition / hover on a handle or any label | Proxy-answered | `LabelIndex` from `Build::check` | Yes, in flight: `rh-lsp-compiled-labels-2c3af759` | Filed: `rheo-answer-label-definition-and-hover-9f4c2b8d` |
| 3 | No false `label does not exist` errors under cross-page links and `@handle` refs | Post-processed | The same `LabelIndex`, to tell a cross-page label from a typo | No (rides on #2's) | **To file** |
| 4 | Hover on `rheo-context()`, `rheo-metadata`, `rheo-index()`, `target()` explains it | Routable (page child) | `///` doc comments in the text rheo injects in LSP mode | Yes: the text `SourceInjector` emits (crate-private `synth`, but a content change, not a visibility one) | **To file** |
| 5 | Complete `rheo-context().` fields; hover a field and see its value | Routable (page child) | Nothing: the inlined literal is in the page text | No | Free once pages are served through `synthesize_for_lsp` |
| 6 | Complete and hover `[spine] prelude` bindings in a page | Routable (page child) | The prelude spliced into the page text | No | Free once pages are served through `synthesize_for_lsp` (`rh-rewrite-open-documents-through-synthesis-7ac6fb7d`) |
| 7 | Definition/hover/diagnostic positions that land in the spliced prelude go to the prelude file | Routable, with cross-file translation | `LspPage::resolve` (public) | No | **To file** (with #8) |
| 8 | Open the prelude file itself and get rheo's context, not a wall of `unknown variable: rheo-context` | Routable, through a host page | `LspPage::line_delta(prelude path)`, and `synthesize_for_lsp` reading unsaved buffers | Yes: `Build::synthesize_for_lsp` takes no `&Buffers` | **To file** (core, then proxy) |
| 9 | Open a `.marrow.typ` file and get the bundle root's context (`rheo-metadata-all()` etc.) | Routable, through the bundle child | Same as #8, against `rheo_spine.typ` | Same as #8 | Named, not filed |
| 10 | Errors on other pages, in the prelude and in marrow | Proxy-answered | `Build::check` | Landed | Filed: `rh-lsp-diagnostics-fec62aaf` |
| 11 | Complete handle *strings*, e.g. `(rheo-context().metadata-of)("` | Proxy-answered | The spine's handle list | Yes: `Build` exposes no spine | Named, not filed |
| 12 | `workspace/symbol`: jump to a page by handle or title | Proxy-answered | The spine's vertebrae (handle, path, title) | Yes: same as #11 | Named, not filed |
| 13 | Hover a `metadata-of(...)` call or a `rheo-index()` call and preview what it renders | Proxy-answered | Values off the bundle compile (beacons) | Yes, and large | Named, not filed |
| 14 | `textDocument/documentLink` from `#link(<handle>)` to the page's file | Proxy-answered | Handle → path | Same as #11 | Not worth it: #2 already jumps there |

### Notes on the classifications

**#3 is the one nobody listed.** `docs/lsp/diagnostics-source.md` rejects
"per-file only" because it "puts a permanent false error under every cross-page
link", and then takes diagnostics from the per-file child anyway. Nothing in the
hybrid removes the false errors. Confirmed directly:

```
$ printf '#link(<chapters:intro>)[x]\n\nSee @chapters:intro.\n' > l.typ && typst compile l.typ
error: label `<chapters:intro>` does not exist in the document
error: label `<chapters:intro>` does not exist in the document
```

The message comes from typst-library's introspector
(`bail!("label `{}` does not exist in the document", ...)`, two sites in
`src/introspection/introspector.rs`), so it is a stable string to match. The
page child cannot be fixed by routing: the anchor exists only in the bundle
root. What the proxy can do is drop the error when the label is one the project
compiles. The data to decide that is the `LabelIndex` that bird #2 already keeps
from each `Build::check`, which holds handles, literal labels and runtime-minted
labels alike, so the rule is package-agnostic for free. Before the first check
completes, all such errors are dropped (rheo's own check reports a genuinely
missing label, on open and save). A typo'd label, absent from the index, still
gets its live error.

**#4 is routable because tinymist already does the hard part.** A probe against
`tinymist` (scratch file, not retained): with

```typst
/// This file's rheo context. Fields: `handle`, `spine`.
///
/// -> dictionary
#let rheo-context() = (handle: "chapters:intro", ext: "html", ..(spine-flat: (...)))
```

hover on `rheo-context` returned `let rheo-context() = dictionary;` followed by
the doc text; hover on `.handle` returned "Sampled Values: `"chapters:intro"`";
and completion after `#y.` (where `y = rheo-context()`) offered `handle`, `ext`
and `spine-flat`, keys from the spread included. So #5 is free, and #4 needs
only the comments. Putting them in the LSP-mode text only (through
`InlineContext::inline`, which already rewrites the injected text in that mode)
keeps a real build's synthesized source unchanged: the comments would otherwise
cost a kilobyte per vertebra, the same page-count arithmetic `[spine] prelude`
warns about. Go-to-definition on these names lands in injected text and is
dropped by position translation, which is correct; the hover is the
documentation.

**#6 depends on a trap in today's `RheoProject`.** `RheoProject::open`
(`crates/cli/src/lsp/synth.rs`) builds its own spine with
`SpineScan::run(&content, &[], true)`: it hardcodes `content/`, and ignores
`rheo.toml` entirely, including `content_dir`, `[spine] exclude`/`include`/
`section` and `[spine] prelude` (it never calls `with_vertebra_prelude`). Any
project with a prelude sees the prelude's bindings as unknown. `Build::synthesize_for_lsp`
goes through the real config, so the fix is `7ac6fb7d` moving `RheoProject` onto
it, which that bird already intends "as far as [the core entry point] makes
possible". It cannot go all the way today, because `synthesize_for_lsp` serves
the file from disk (`Buffers::default()`), not from the editor's buffer. The
core bird filed below (#8) removes that limit, so it serves `7ac6fb7d` as well.

**#7 is not a fallback the translator forbids.** `rh-wire-position-translation-into-the-proxy-5bfcb5c8`
drops any position landing in injected or spliced text and forbids relocating it
"to line 0 or anywhere else". That rule is about guessing. A position in the
spliced prelude has an exact authored home, the prelude file, which
`LspPage::resolve` names. Today the translator (`PositionTranslator` in
`crates/cli/src/lsp/proxy/positions.rs`) is line-only and per-document, so it
cannot change a position's URI; that is the work.

**#8 and #9 share a mechanism, and only #8 is filed.** The prelude's text appears
in every vertebra's synthesized page at `LspPage::line_delta(<prelude path>)`, so
the prelude can be served to the page child through a *host* vertebra (the first
page of the spine) and every position translated with that delta. Marrow is the
same idea against the bundle root, but the bundle child's diagnostics are
deliberately never shown (`diagnostics-source.md`, "What this means for the
rewriting birds", item 2), marrow's errors already arrive through `Build::check`,
and marrow is edited far less than the prelude. Do marrow once the prelude path
has been lived with.

**#11, #12 and #14 need the spine, and `Build` does not expose it.** `Build`'s
public methods (`project`, `plugins`, `output_config`, `synthesize_for_lsp`,
`check`, ...) include nothing spine-shaped; the spine is built inside the private
`PreparedSpine` / `plugin_world` path. The public `reticulate` types
(`SpineScan::handles`, `VirtualSpine::vertebrae`) are reachable, but building a
spine from them by hand is exactly what `RheoProject` does today, and it gets the
config wrong (above). The right shape is one rheo-core accessor returning the
vertebrae of a format's spine as a build resolves it. That is cheap, but none of
the three features it unlocks is worth an author's attention yet, so it is named
and not filed.

**#13 is large.** A preview needs values from the bundle compile surfaced per
call site, which neither `Build::check` nor `LabelIndex` returns. Not filed.

## Ranked recommendation

Ranked by what an author notices, not by cost.

1. **#3, false missing-label errors.** Every cross-page link and every `@handle`
   in the open page shows red, permanently. On a book with a table of contents
   that is most of a page. This is the "wall of red squiggles" order of problem
   the whole language server exists to remove, and it is cheap once #2's index
   exists.
2. **#8 + #7, the prelude.** A project with a `[spine] prelude` (the recommended
   way to derive per-page facts, per `CLAUDE.md`) shows a wall of
   `unknown variable` errors in the prelude file, and definition on a name the
   prelude defines goes nowhere. Less often seen than #3, because the prelude is
   edited less than pages, but just as wrong when it is.
3. **#1 and #2**, already filed. Completion matters more day to day than
   definition, but both are in the queue.
4. **#4, hover docs.** Discoverability rather than correctness: it tells an author
   what `rheo-context()` holds without leaving the editor. Cheap.
5. **#9, marrow**, after the prelude path has been lived with.
6. **#11, #12, #13**, only if authors ask. `metadata-of` and `rheo-index()` are
   called mostly from templates and preludes, not from prose.

## Traps

- **The page child sees one format.** Every page is synthesized for `html`, so
  `target()` returns `"html"` and an `if target() == "epub" { ... }` branch is
  never evaluated by the page child: an error inside it gets no live
  diagnostic. `Build::check` compiles one format too (HTML when selected). Worth
  knowing; not worth a feature.
- **`metadata-of` in the page child returns `(:)`** for any handle other than the
  page's own, because the page child compiles no other page's beacon. Hover on a
  `metadata-of` call therefore samples `(:)`. Harmless, but #13 is the only fix.
- **`rheo-context` detection under the page child.** Code that tests
  `"rheo-context" in sys.inputs` sees nothing in LSP mode
  (`docs/lsp/sys-inputs-free-injection.md`, "As built"). A separate design
  change (a top-level `sys.inputs.rheo-version` string, passable to tinymist via
  `--input`) is being filed on its own and is out of scope here.
- **Every rheo-native answer depends on a good compile.** Label completion,
  definition and #3's index all come from the last successful compile. A
  project that has never compiled in this session gets none of them. #3's
  "drop all until the first check" rule is chosen so that the failure mode is
  missing errors rather than false ones.

## What to file

1. `rheo-drop-false-missing-label-errors-33ae689f`, *Drop false missing-label errors* (proxy, #3). Blocked by
   `rheo-answer-label-definition-and-hover-9f4c2b8d`, which keeps the
   `LabelIndex`, and by `rh-lsp-diagnostics-fec62aaf`, which owns the
   diagnostics merge.
2. `rheo-document-injected-bindings-for-hover-dd590d4c`, *Document injected bindings for hover* (rheo-core, #4). Independent of
   the proxy chain.
3. `rheo-let-synthesize-for-lsp-read-buffers-5724139b`, *Let synthesize_for_lsp read buffers* (rheo-core, #8's core half;
   also what `7ac6fb7d` needs to serve an edited page through the real config).
4. `rheo-give-the-prelude-file-rheo-context-9a45bcf5`, *Give the prelude file rheo context* (proxy, #7 and #8). Blocked by
   3, and by 1 because both edit `crates/cli/src/lsp/proxy.rs`.

Named and not filed: marrow through the bundle child (#9); a rheo-core accessor
for a format's resolved spine, and the handle-string completion and workspace
symbols it would unlock (#11, #12); call-site previews (#13).

**Where add-ons would plug in.** `docs/lsp/addon-architecture.md` proposes
declarative `[tool.rheo.lsp]` manifests in a package's `typst.toml`; the operator
has not accepted it, and nothing above assumes it. If accepted, its completions
would sit beside #1 as another post-processing step on the bundle child's
completion response, and its `#metadata`-backed facts would ride on the same
last-good bundle compile that #2 and #3 already depend on. Nothing filed here
would need to change.

## Out of scope: package-specific

- Showing a rookery note's title alongside its `idea:` label in completion (the
  parked `rh-reach-rookery-note-titles-for-completion-4a459a71`).
- Hiding package-internal bookkeeping labels such as rookery's `rookery-rec` and
  `rookery-edge` from completion. The spike suggested it; generically it would
  need a rule about which labels are "internal", which only the package knows.
  It is the natural first use of an add-on manifest, if one is accepted.
- Completing a package's own function arguments (e.g. a todo package's
  `priority:` values).
