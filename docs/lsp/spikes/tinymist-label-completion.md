# Spike: does tinymist's completion offer cross-file labels?

**Verdict: YES, with one hard precondition and one caveat. On a project that compiles, tinymist's `@` and `#link(<` completions list labels from other files, including a hidden `figure` labelled like rheo's handle anchor and a label minted at runtime by `#label(id)`; definition on a reference resolves to the same sites. The precondition is a successful compile: the labels come from the last good compiled document, so a compile that has failed since the session began yields zero items and null definitions. The caveat is that tinymist does not filter by what was typed, and that the real rheo/rookery half (a 1800-page bundle) could not be run here, because it needs rheo's inlined context; the rookery behaviour is established instead by compiling the real rookery core package outside rheo.**

Tool: `tinymist --version` reports a tinymist build with Typst 0.15.1 (`tinymist/v0.15.1`; the binary on PATH, the bird's "0.15.8" is stale). The driver is `label-completion/drive.py`, adapted from `dedicates/drive.py` (same Content-Length framing). It sends `initialize`, opens the file from disk, pins the main with `tinymist.pinMain`, waits for diagnostics, then requests `textDocument/completion` and `textDocument/definition`. Raw logs are beside it in `label-completion/`.

## Method, and a trap worth knowing

Per `tinymist-recompile-loop.md`, the main is a real file on disk, so no recompile loop occurs. The first runs (not retained as logs), which put the incomplete text (`See @`) on disk in `b.typ`, returned **0 items**. That was not a missing feature: the incomplete text made the pinned compile fail, and tinymist builds label completion from the compiled document. The probes therefore start from a `b.typ` that compiles and use `didChange` to append the half-typed text before each request. That is also what an editor session looks like: the author types into a document that compiled a moment ago. Compile state is Q1's precondition and is recorded under it.

Fixture (`label-completion/`):

- `main.typ` includes `a.typ` and `b.typ`.
- `a.typ`: `= Intro <intro>`; a hidden `#figure([...], kind: "rheo-handle", supplement: none) <chapters:intro>` (the shape rheo's `HandleAnchor` emits, see `crates/core/src/synth/typst_source.rs`); and `#let mint(id) = [#figure([], kind: "x", supplement: none)#label(id)]` called as `#mint("idea:beads")`.
- `b.typ`: valid references to all three plus a local `<local-sec>` heading. Probes are appended to it by `didChange`.

Logs: `fixture.log` (pinned, probes and definitions), `fixture-nopin.log`, `fixture-broken-compile.log` (with `main-broken.typ`/`b-broken.typ`, which cite a missing label), `rookery-page-pin.log` (real project), `rookery-fixture.log` (real rookery package).

## The six questions

### 1. Labels from a different file? Yes

After `See @` in `b.typ`, `fixture.log` lists `intro` (heading in `a.typ`), `chapters:intro`, `idea:beads` (all in `a.typ`) and `local-sec` (own file). With no pin, `b.typ` is its own entrypoint: `fixture-nopin.log` shows 0 items and `label <intro> does not exist`. So the cross-file answer depends on the pinned main covering `a.typ`.

Precondition: with a compile that fails and never succeeded, nothing is offered (`fixture-broken-compile.log`: `label <nope> does not exist`, `0 items`, definition `[]`). When the compile succeeded first and the probe text then breaks it, the answers keep coming (`fixture.log`: the probed document does not compile, yet 4 items), so tinymist serves the last good document.

### 2. The hidden `chapters:intro` figure? Yes

```
{"label": "chapters:intro", "labelDetails": {"description": "figure(..)"}, "detail": "Chapter intro", "filterText": "chapters:intro", ...}
```

The label does not need to be written as plain `<name>` heading syntax, nor visible. In rheo's real bundle the anchor appears only in the synthesized root, never in a page's source; tinymist sees it because it reads the compiled document, which is why the pinned main must be the bundle root.

### 3. The runtime-minted `idea:beads`? Yes

```
{"label": "idea:beads", "labelDetails": {"description": "figure(..)"}, "detail": "", "filterText": "idea:beads", ...}
```

`detail` is empty for a figure with an empty body; headings carry the title.

### 4. Item shape and filtering

Every label item has `kind: 18` (Reference), `label`, `labelDetails.description` (the element kind: `figure(..)`, `metadata(..)`, or the heading's text), `detail` (the element's text, possibly empty), `filterText` equal to the label, and a `textEdit`. After `@`, `newText` is the bare label and the range runs from just after the `@` to the cursor, so it replaces what has been typed. In the `<` form, `newText` has a closing `>` appended (`chapters:intro>`) and carries `sortText` `001`...

**tinymist does no filtering of its own.** After `@`, `@ch` and `@idea:b`, the same four items come back every time; only the `textEdit` range grows with the typed prefix. Filtering and ranking is left to the client through `filterText`. That is what the proxy wants: it receives the full set and ranks it itself. `isIncomplete` is `false`.

### 5. `@` versus `<`

Same label set, different packaging. `@`: four label items, `kind: 18`, no `sortText`. `#link(<`: the same four labels with the `>` suffix and ordered `sortText`, plus two non-label items (`()` dictionary, `str` snippet from the `dest` parameter) that need dropping. Probes were `#link(<` and `#link(<ch` with the cursor at the end of the text, the `<` unclosed. A bare `<` outside a call argument was not tested.

Typed `<` or `@` also works as an explicit `triggerKind: 2` trigger (`--trigger`, same result).

### 6. Waterline/rookery

Partly answered, in two parts.

**Real project, unmodified: unanswered.** `rookery-page-pin.log` pins `nest/papers/lack-vi/index.typ` (cites `@idea:lack-vi-26-27`). It does not compile standalone: `unknown variable: idea`, because the prelude and `rheo-context()` are injected by rheo at synthesis, and a raw page has neither. Result: `0 items`, definition `[]`. This matches the precondition in Q1. The real answer needs a synthesized bundle root with the inlined context (`Build::synthesize_for_lsp`, as built per `sys-inputs-free-injection.md`); that is Rust-only, no CLI entry point exists (`rheo lsp` is not in the installed 0.6.4 binary), and this bird must not write Rust. The 33 s bundle compile was therefore never reached.

**Real rookery package outside rheo: yes.** `rookery-fixture/` copies rookery core 0.1.1 into a throwaway `@local/core:0.1.1` package (outside both rookery trees; read-only copy), then calls `#idea("beads", ...)` and `#idea(label("computed-slug"), ...)` in `notes.typ`, referenced from `refs.typ`. In `rookery-fixture.log`, after `@idea:` the list includes `idea:beads` and `idea:computed-slug` (`figure(..)`), so `#label(id)` with an id built from a string, and one passed as a label, both appear. Definition on `@idea:beads` and `@idea:computed-slug` both resolve to `idea.typ` line 530 (zero-based 529), the package's anchor-figure `#label(id)` site, not the `#idea` call site. That is the answer to "where": the package, never the author's file.

This tests rookery's `#idea` mechanism, which is the same `#label(id)` shape as waterline's prelude and weeknote template (`idea(label(p.slug), ...)`, `week-idea(label(id), ...)`), but it did not run waterline's own files. State that as inferred, not observed.

Two noise items appear: `rookery-rec` and `rookery-edge` (`metadata(..)` labels the package emits for its own bookkeeping) are offered after `@` alongside the ideas.

## What this means for label completion

**The proxy can filter and rank tinymist's answer; it does not need to build the label list itself, provided the child compiles.** Take the full unfiltered label set from the bundle child's `textDocument/completion` (kind 18, `filterText` = the label), rank it by the typed text itself, and drop non-label items on the `<` form and any package-internal labels that are not rheo handles or ideas. Hidden-figure handle anchors and runtime-minted `#label(id)` labels both arrive, and definition resolves them too.

The risk is the precondition, not the labels. While the bundle child's compile is failing and has never succeeded, which is a plausible state for an in-progress project (and certain for a raw page, per Q6), completion and definition return nothing at all. Everything rests on the inlined-context path (`rh-core-lsp-mode-9af3f402`) producing a root that compiles, and on a last-good document being retained after later breakage; a fresh session on a broken project gets nothing.

Recommendation on the parked birds:

- `rh-lsp-compiled-labels-2c3af759` (index of every compiled label): **do not unpark for completion.** tinymist already carries the compiled labels, runtime-minted ones included. Keep it for go-to-definition on its own merits, where it resolves labels to authored sites rather than to the package's anchor figure (Q6: definition lands in `idea.typ`).
- `rh-lsp-syntax-labels-e022ed99` (syntax scan of source): **unpark only as a narrow fallback**, to supply completions when the bundle child has no good document. It cannot see handle anchors or runtime labels, so it covers only literal `<name>` labels and is an inferior substitute otherwise; the honest first move is making the compile succeed, not unparking it.

Follow-ups worth filing: (1) an in-repo way to drive `synthesize_for_lsp` for a real project so the waterline half (1800 pages, 33 s cold) can be run end to end; (2) a proxy rule for the cold-start/failed-compile case (what the user sees when there is no good document); (3) filter `rookery-rec`/`rookery-edge` and other non-author labels from completion lists.
