> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Spike: query scoping in included files

**Verdict: tinymist's `completion`, `hover`, and `definition` queries follow the
cursor's real binding, not the compile entrypoint.** A symbol bound inside the
cursor's own file resolves there; a symbol only reachable via that file's own
`#import` resolves to the file that actually defines it (not to the pinned
main, and not to whichever file happened to trigger the compile). This holds
identically whether the entrypoint is a genuine on-disk file or, as here, an
unsaved overlay pinned via `tinymist.pinMain`, and identically whether the
included files are open documents or read straight off disk. **Design B is
what tinymist gives you**: queries answer about the position in the include
chain the cursor is actually at, which is what `rheo-analyzer`'s proxy design in
`docs/spike.md` was hoping for.

That said, the bird's original premise for how to test this was itself wrong,
and correcting it is most of this spike's finding — see the next section.

## The premise had to be corrected first

The bird asked for `main.typ` containing `#let shared = 1` followed by
`#include "page.typ"`, then to check whether a query inside `page.typ` sees
`shared`. Before touching tinymist at all, a plain `typst compile` (typst
0.14.2, no LSP involved) on exactly that shape produced:

```
$ typst compile main.typ out.pdf
error: unknown variable: shared
  ┌─ page.typ:1:14
  │
1 │ Uses shared: #shared
  │               ^^^^^^

help: error occurred while importing this module
  ┌─ main.typ:2:9
  │
2 │ #include "page.typ"
  │          ^^^^^^^^^^
```

`#include` in Typst splices in an included file's *rendered content* only —
it does not share `#let` bindings in either direction between includer and
included file. That is standard Typst behavior, confirmed independently of
tinymist, and it means the bird's question as literally posed can't be asked:
there is no tinymist-specific "does it scope to the cursor" behavior to
observe here, because vanilla Typst already refuses the reference before any
language-server logic gets involved.

This is also good news for `rheo-analyzer`'s actual design: `SourceInjector`
doesn't rely on `#include` to share bindings across files at all — it splices
each vertebra's own `rheo-context()` binding and `[spine] prelude` **into
that vertebra's own source text**, and cross-file library bindings travel
via an explicit root-absolute `#import` (see `[spine] prelude` in
`CLAUDE.md`), never via `#include`. So the fixture was rebuilt to mirror
what rheo actually does instead of the impossible original:

- `page.typ` defines `own_symbol` with its own `#let` (standing in for a
  vertebra's per-file `rheo-context()` splice) and separately
  `#import "other.typ": sibling_symbol` (standing in for `[spine] prelude`'s
  cross-file import), then uses both.
- `other.typ` defines `sibling_symbol`.
- `main.typ` (overlay-only, never written to disk, exactly as the sibling
  spike established works) just `#include`s `page.typ` and `other.typ`, to
  combine them into one document the way `rheo_spine.typ` combines
  vertebrae — it supplies no bindings itself.

This compiles cleanly under both plain `typst compile` and tinymist (0
diagnostics in every run below), so nothing here is confounded by a stray
error truncating the include chain.

## Setup

- `spikes/include-scope/other.typ`: `#let sibling_symbol = 99`
- `spikes/include-scope/page.typ`:
  ```typst
  #let own_symbol = 1
  #import "other.typ": sibling_symbol

  = Page

  Uses own: #own_symbol

  Uses sibling (imported): #sibling_symbol
  ```
- `spikes/include-scope/main.typ`: **never written to disk**, sent only via
  `textDocument/didOpen`, exactly as the overlay-main spike's `main.typ` was.
  Two orderings tested: `#include "page.typ"\n#include "other.typ"\n` and
  the reverse.
- Driver: `spikes/include-scope/drive_scope.py`, a copy of
  `spikes/overlay-main/drive.py` extended with `textDocument/completion`,
  `textDocument/hover`, and `textDocument/definition` requests at four
  cursor positions inside `page.typ` (right after `#`, simulating a
  completion trigger, and mid-identifier, for both `own_symbol` and
  `sibling_symbol`), with positions computed from the real file text rather
  than hand-counted. `spikes/overlay-main/drive.py` itself was not modified.
- Four full runs: `{page-then-other, other-then-page} × {disk-only,
  --with-opens}`. All four produced **byte-identical** completion/hover/
  definition responses (only the randomized `executeCommandProvider` command
  list order and timestamps differed) and **zero** `publishDiagnostics`
  errors in every run.

## Q1: Does completion inside `page.typ` offer the entrypoint's binding?

Unanswerable as literally posed (`shared` in `main.typ` reachable via
`#include` doesn't exist under vanilla Typst — see above). Answerable
question actually tested: does completion inside `page.typ` offer bindings
that genuinely are in scope there? **Yes.** A completion request positioned
right after `#` on the `Uses own: #` line returned 234 candidates including
Typst's whole standard-library surface, with `own_symbol` and
`sibling_symbol` both present in the list:

```json
{
  "jsonrpc": "2.0",
  "id": 9,
  "result": {
    "isIncomplete": false,
    "items": [
      { "label": "align", "kind": 3, "detail": "(alignment, content) => align", "...": "..." },
      { "label": "alignment", "kind": 7, "detail": "type", "...": "..." }
    ]
  }
}
```
(full label list, 234 entries, includes `"own_symbol"` and `"sibling_symbol"`
alongside `align`, `alignment`, `angle`, ... `yellow` — every stdlib name
tinymist knows about, plus both project-local bindings, at the exact same
position in every one of the four runs.)

## Q2: Does hover on a use of the binding resolve?

**Yes**, for both the per-file binding and the imported one. Hover on
`own_symbol` (mid-identifier, inside `page.typ`, entrypoint is `main.typ`):

```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "result": {
    "contents": "```typc\nlet own_symbol = int;\n```\n\n---\n\n### Sampled Values\n```typc\n1\n```",
    "range": { "start": { "line": 5, "character": 11 }, "end": { "line": 5, "character": 21 } }
  }
}
```

Hover on `sibling_symbol` (imported from `other.typ`):

```json
{
  "jsonrpc": "2.0",
  "id": 13,
  "result": {
    "contents": "```typc\nlet sibling_symbol = int;\n```\n\n---\n\n### Sampled Values\n```typc\n99\n```",
    "range": { "start": { "line": 7, "character": 26 }, "end": { "line": 7, "character": 40 } }
  }
}
```

Both show the correct sampled runtime value (`1`, `99`), confirming tinymist
actually evaluated the bundle compile through the pinned overlay main, not
some cached per-file guess.

## Q3: Does definition jump to the entrypoint?

**No — it jumps to wherever the symbol is really bound**, which for a
same-file binding is the cursor's own file, and for an imported one is the
file that defines it, never `main.typ` (which defines nothing here). Goto
on `own_symbol` resolves inside `page.typ` itself:

```json
{
  "result": [{
    "targetUri": ".../spikes/include-scope/page.typ",
    "targetRange": { "start": { "line": 0, "character": 5 }, "end": { "line": 0, "character": 15 } }
  }]
}
```

Goto on `sibling_symbol` resolves to `other.typ`, not `page.typ` and not
`main.typ`:

```json
{
  "result": [{
    "targetUri": ".../spikes/include-scope/other.typ",
    "targetRange": { "start": { "line": 0, "character": 5 }, "end": { "line": 0, "character": 19 } }
  }]
}
```

## Q4: Does any of this change depending on whether `page.typ` is an open document?

**No.** All four runs (`{page-then-other, other-then-page} ×
{disk-only, --with-opens}`) produced byte-for-byte identical completion,
hover, and definition responses at every position. This matches the sibling
overlay-main spike's finding that open-vs-disk made no observable difference
for diagnostics, and extends it to the three query types tested here.

## Q5: What happens for a symbol only defined in a sibling included file?

**It resolves correctly to that sibling file**, provided the cursor's own
file actually brings it into scope (here, via `#import "other.typ":
sibling_symbol` — the real mechanism rheo's `[spine] prelude` uses, not bare
`#include`, which per the premise correction above shares no bindings at
all). Completion offers `sibling_symbol` at the cursor in `page.typ`; hover
shows its real value (`99`); goto-definition's `targetUri` is `other.typ`,
distinct from both `page.typ` (the cursor's file) and `main.typ` (the
entrypoint). Answered identically regardless of `#include` order between
`page.typ` and `other.typ` in `main.typ`, since `#import` resolution doesn't
depend on include-evaluation order the way a literal shared-scope `#include`
would have.

## What this means for rheo-analyzer

The proxy design in `docs/spike.md` hoped that pinning the bundle root as
main would let tinymist analyze a vertebra correctly even though the author's
cursor sits in an `#include`d file, not the entrypoint. This spike confirms
that hope for the three query types that matter most for an editor
experience (completion, hover, goto-definition): tinymist resolves them
against the real binding site, not the entrypoint, with no penalty for the
entrypoint being an unsaved overlay and no difference whether the included
file is itself open. Combined with the overlay-main spike's diagnostic
finding, the proxy's four mechanisms (serve the whole spine as open
documents, inline the context, pin the bundle as main, translate positions
on the way back) look sound for queries specifically — the remaining risk
flagged by both spikes is operational, not architectural: the busy-loop found
with an overlay-only main, and the first-error-only limit on diagnostics
across an include chain, both still apply here and still need their own
follow-up before the design in `docs/spike.md` is finalized.

One correction worth carrying forward into that design work: rheo's own
mental model for "does an included file see the includer's bindings" was
wrong going in (this bird's original premise), and it's worth re-checking
that no other part of the design assumes `#include` shares scope --- it
does not, in either direction. Everywhere rheo needs a binding to cross a
file boundary it already goes through `#import` or through per-file text
injection (`SourceInjector`), both of which this spike shows tinymist
handles correctly for LSP queries.
