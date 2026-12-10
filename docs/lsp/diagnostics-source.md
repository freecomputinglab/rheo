> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Design: where rheo-analyzer's diagnostics come from

**Verdict: Hybrid.** Diagnostics are taken from a per-file compile of whichever
vertebra the author has open; cross-page facts (label links, `metadata-of`,
directory-index rendering) are answered from a separately-maintained bundle-root
compile. This costs two compiles instead of one, but it is the only design of
the three that does not hand the author a worse experience than the status quo
on some axis they will hit on day one — see "Why not the other two" below.

## Q1: Is the first-error truncation Typst's or tinymist's? Is there a setting?

**Typst's own compiler.** Read from `typst/typst`, not from tinymist:

- `ast::ModuleInclude::eval` (`crates/typst-eval/src/import.rs:195-220`) evaluates
  `#include "b.typ"` by calling `import_file`, which calls `eval(...)` on `b.typ`
  and returns its `SourceResult<Module>` straight through with `.trace(...)?` —
  the `?` propagates a `Err` immediately.
- The caller of that `#include` statement is `eval_markup`
  (`crates/typst-eval/src/markup.rs:26-87`), which evaluates a file's top-level
  items in a `while let Some(expr) = exprs.next()` loop and calls
  `expr.eval(vm)?` (line 52) — again a bare `?`. The first `Err` returned by any
  top-level expression, including a failed `#include`, unwinds `eval_markup`
  immediately; every subsequent top-level item (the second `#include`) is never
  reached.

This is exactly what `docs/lsp/spikes/tinymist-overlay-main.md` observed
empirically: swapping `#include` order changed which file's error appeared,
and it was always exactly one. That symptom is a direct, unavoidable
consequence of `SourceResult`'s `?`-propagation design in `typst-eval` — there
is no flag, sink, or "continue on error" mode in this code path. `vm.engine.sink`
(used elsewhere in `markup.rs` for warnings) is never consulted for *errors*;
errors always short-circuit via the `Result` type itself. tinymist does not
introduce or amplify this — it just surfaces whatever Typst gives it. **No
setting changes it**, because it isn't configuration, it's control flow: fixing
it would mean changing how `typst-eval` evaluates markup, which is out of scope
for an LSP client sitting on top of tinymist's protocol.

## Q2: Can one tinymist process hold two entrypoints, or does a hybrid need two processes?

**In principle yes, in practice the exposed mechanism is per-server, not
per-document — a genuine hybrid needs either a second process or an unexercised
code path.** From `crates/tinymist/src/project.rs`:

- `ProjectState.compiler` is an `LspProjectCompiler` holding one `primary`
  instance plus a `dedicates: Vec<...>` — so the *type* supports more than one
  concurrent compile instance in one process, and `restart_dedicate(group,
  entry: EntryState)` shows each dedicate carries its own `EntryState` (its own
  main file), keyed by a `group` string.
- But the simple, exercised mechanism — `tinymist.pinMain` → `pin_main_file` →
  `change_main_file` (`crates/tinymist/src/input.rs:175-204`) — mutates only
  `self.project.primary_id()`. The doc comment directly above it in that file
  reads: *"Main file mutations on the primary project (which is used for the
  language queries.)"* Pinning is per-server (there is one primary), not
  per-document.
- Reaching the `dedicates` mechanism at all means going through the
  lock-file/project-route system (`crates/tinymist/src/route.rs`:
  `ProjectRouteState::resolve`, `calculate_routes`, which map a file path to a
  `Id` chosen from `tinymist.lock`'s `ProjectInput` entries by priority) —
  exactly the "lockfile route" that `docs/lsp/spikes/tinymist-overlay-main.md`
  built tooling for (`drive.py --lockfile`) but explicitly did not exercise.

So: a hybrid that wants one process to run both a per-file compile and a bundle
compile concurrently would have to drive the lock-route/dedicate path, which
is unvalidated territory, rather than reusing `pinMain` twice. Until that path
gets its own spike, the safe design is **two `pinMain`-style tinymist
subprocesses side by side** (one pinned to the open vertebra, one pinned to
the bundle root) — more resource cost, but built entirely on the mechanism
both existing spikes already validated. This is a fact for the rewriting birds
to design around, not a blocker to the verdict: the hybrid works either way,
just at different infrastructure cost.

## Q3: What does `tinymist-include-scope.md` already settle about "which compile answers hover"?

**It answers most of it already, which resolves the hybrid's open question
from the bird.** That spike found that `tinymist-query`'s completion, hover,
and goto-definition all resolve against the cursor's real binding site — the
file that actually defines or imports the symbol — never against the
entrypoint, and identically regardless of `#include` order or which files are
open (four runs, byte-identical results). Concretely: hover on `own_symbol`
(bound in `page.typ` itself) and on `sibling_symbol` (reached via `page.typ`'s
own `#import "other.typ": sibling_symbol`) both resolved correctly and
identically whether `main.typ` included `page.typ` first or second.

That means for *ordinary* symbols — anything a vertebra's own `SourceInjector`
splice or `[spine] prelude` import brings into scope — hover/completion/
goto-definition give the **same answer under a per-file compile as under the
bundle compile**, because neither depends on the entrypoint at all. The
hybrid does not need to pick a side for those: route them to the per-file
compile, since it is already running for diagnostics and needs no second
round-trip.

The one case that genuinely needs the bundle compile is the case that spike
explicitly could not create with `#include` alone: a **canonical cross-page
label**, like `<chapters:intro>` in `#link(<chapters:intro>)`. That label only
exists because `BundleSource::render` injects it into the synthesized bundle
root (`docs/spike.md`, "Pin the bundle as main") — it is not defined in any
single vertebra's own source, so a per-file compile has nothing to resolve it
against and would report "unknown label." Hover/goto-definition on *that*
specific reference has to be routed to the bundle compile instead. So the
hybrid's routing rule is symbol-shaped, not compile-instance-shaped: default to
per-file, fall back to the bundle compile only for a reference to a
cross-page handle.

## Q4: What does a per-file compile actually lose?

Concretely, using `docs/spike.md` and rheo's `CLAUDE.md`:

- **Cross-page label links.** `#link(<chapters:intro>)` and any other
  canonical (`<handle>`) or escape-form (`<handle.typ>`) reference to another
  vertebra. The anchors these resolve against are injected only into
  `BundleSource::render`'s synthesized bundle root, never into an individual
  vertebra's own compiled text — a per-file compile reports "unknown label"
  for every one of them.
- **`rheo-context().metadata-of(handle)`.** This reads *another* vertebra's
  resolved `#set document(...)` values live off that vertebra's own compiled
  "metadata beacon," via `query(...)` against the whole compiled bundle. A
  vertebra compiled alone never produces any other vertebra's beacon, so
  every `metadata-of` call for a handle other than the current file's own
  returns `(:)` (its documented "no beacon" fallback) instead of the real
  metadata — indistinguishable, from the author's seat, from that page simply
  never having set a title.
- **`rheo-index()` directory-index pages.** These render as a plain list of
  links to their directory's children using `spine`/`spine-flat` (which *are*
  available per-file, since they're inlined literals per the LSP design's
  "inline the context" mechanism) — but every rendered link is a cross-page
  label link, so it inherits the first bullet's failure. The page's own text
  compiles; every link on it shows as broken.
- **Marrow-authored derived artifacts.** `.marrow.typ`/`.marrow.prologue.typ`/
  `.marrow.epilogue.typ` splice at the bundle root, outside any vertebra's own
  `#document(...)`, and `@rheo/feeds`'s feed/sitemap generation and
  `rheo-metadata-all()` run only there. A per-file compile never runs marrow
  at all — there is no degraded version of this to fall back on; it is simply
  absent from what a per-vertebra editor session can ever show.

Everything else a vertebra uses — `rheo-context().handle`, `target()`/`ext`,
`[spine] prelude` bindings and its root-absolute `#import`s, the
`rheo-context()`-based per-file facts a project derives via its own prelude —
is either per-file information the LSP-mode injector already inlines as a
literal, or an ordinary same-file/imported binding that Q3 above already
covers. None of that is lost under per-file compilation.

## Why not the other two

**Bundle only** is worse than what an author has today, and the bird's own
framing of the finding says so directly: Typst's fail-fast evaluation means one
compile of the whole synthesized project surfaces exactly one error at a time,
picked by include order, while `rheo compile` reports every page's diagnostics
together. An author fixing a typo on page 3 would get told nothing about page
40 until page 3 is clean — worse than the wall of noise they get without
rheo-analyzer at all, because at least that noise is complete.

**Per-file only** is close, and much cheaper to build, but it puts a permanent
false error under every cross-page link in a book that uses them — which,
per `CLAUDE.md`'s "Cross-file references" section, is the primary way rheo
projects navigate between vertebrae at all (`#link(<chapters:intro>)`,
`rheo-index()`-generated pages, `metadata-of` for cross-page bylines/dates).
An author writing a book with a table of contents would see red squiggles on
every entry in it, permanently, which is exactly the "worst of both worlds"
`docs/spike.md` opens with — diagnostics you want buried under ones that are
wrong, just relocated from "everything" to "every cross-reference."

An author would rather occasionally pay for two compiles under the hood (a
performance question, not a correctness one, and one `docs/spike.md`'s open
question 4 already flags for its own follow-up spike) than either lose all
but one error in their whole project, or have every cross-page link in their
book look broken. That is the hybrid, chosen on what an author would rather
live with day to day, not on architectural elegance.

## What this means for the rewriting birds

> **2026-12-09:** the bundle-compiling tinymist child is retired; `rheo lsp` runs the page child only. tinymist 0.15 reports every bundle-target compile as `compileError` and answers label queries only from its last good compile, so in bundle mode definition returns `null` and completion `[]` (reproduced with a hand-written bundle, no rheo involved), and it cost too much per compile (see `spikes/keystroke-latency.md`). Cross-page labels and project-wide diagnostics come from rheo's own `Build::check` and its `LabelIndex`. The analysis below is kept as written.

1. **Run two tinymist children, not one.** Until the lock-route/dedicate path
   (Q2) gets its own spike, do not try to multiplex one tinymist process
   across two entrypoints. Spawn one `tinymist` subprocess pinned (via
   `pinMain`) to the currently-open vertebra, and a second pinned to the
   synthesized bundle root — both built on the exact mechanism
   `docs/lsp/spikes/tinymist-overlay-main.md` already validated.
2. **Diagnostics come from the per-file child, always.** Forward
   `publishDiagnostics` from the per-file compile untranslated (module the
   usual line-delta position translation from `docs/spike.md`). Never surface
   diagnostics from the bundle child to the author — they are truncated to
   one project-wide error at a time (Q1) and are not what the author is
   editing.
3. **Route queries by symbol shape, not by a global "which child answers"
   switch.** For hover/completion/goto-definition on an ordinary binding
   (same-file, or reached via `[spine] prelude`'s root-absolute `#import`),
   ask the per-file child — Q3 shows it gives the identical answer the bundle
   child would, so there's no reason to pay for the second round-trip. Only
   when the reference under the cursor is a canonical or escape-form
   cross-page label (`<handle>` / `<handle.typ>`) does the proxy need to ask
   the bundle child instead, since that's the only place those anchors exist.
   Detecting "is this a cross-page label reference" is a lexical check the
   proxy can make from the label syntax itself, before deciding which child
   to query.
4. **`metadata-of` and `rheo-index()` rendering need the bundle child's
   result surfaced through a synthetic response, not forwarded.** Neither is
   a raw LSP query tinymist answers directly (they're Typst-level function
   calls, not editor requests) — but if the rewriting birds ever want to
   preview what `metadata-of` or a directory index would show, that data has
   to come from the bundle child's compiled document, not the per-file one,
   for the reasons in Q4.
5. **Budget for two compiles per keystroke, and treat the overlay busy-loop
   as a shared cost.** `docs/lsp/spikes/tinymist-overlay-main.md`'s ~20 Hz
   recompile loop on an overlay-only main applies to *both* children (the
   per-file one is also an overlay), so the hybrid does not introduce a new
   operational risk here, but it does mean paying that cost twice over. This,
   plus general per-keystroke latency at project scale, remains
   `docs/spike.md`'s open question 4 and is not resolved by this bird — it's
   the next thing to spike before committing engineering time to the two-child
   design above.
