> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Spike: a language server for rheo, on top of tinymist

**Verdict: YES, as an LSP proxy in front of tinymist — not as a tinymist
extension, because tinymist has no extension point that could carry this and its
maintainer has explicitly declined to add one. The proxy is far cheaper than it
sounds: rheo's per-vertebra injection is a whole-line prefix, so mapping
tinymist's positions back to the author's buffer is a single integer line delta
per file, not a general source map. The two real blockers are that
`sys.inputs.rheo-context` is a Typst `Value::Dict` that no LSP-level
configuration can reproduce, and that rheo pins typst 0.15.0 from crates.io while
tinymist pins a patched 0.15.1 fork. Both are solvable, and neither requires
depending on a tinymist crate. This is a design study — no proof of concept was
built, and the open questions in the last section want a real spike before any
code is written.**

Paths of the form `crates/…` below are repo-relative; line numbers are as of rheo 0.6.4 and are hints rather
than addresses.

## What the language server is actually for

What rheo adds to a `.typ` file, from an editor's point of view, is context that
the file does not contain. A vertebra under `content/` can call `rheo-context()`,
can use whatever `#let` bindings `[spine] prelude` puts in scope, can link to
`<chapters:intro>` in a file it never imports, and can call `target()` and get
`"html"`. None of that is in the file, so tinymist --- reading the file off disk
as its own entrypoint, which is what tinymist does by default --- reports every
one of them as an error. The editor experience in a rheo project today is a wall
of unknown-variable diagnostics over code that compiles perfectly well, which is
the worst of both worlds: the diagnostics you want are buried under the ones that
are wrong.

So the job is narrow and well-defined. Make the editor see the file the way
`RheoWorld` sees it, and make every position that comes back land where the
author is actually typing.

## What rheo already has

Almost all of it, as it turns out, which is the finding that makes this
tractable.

`SourceInjector::vertebra` (`crates/core/src/synth/source_injector.rs:88`)
composes a vertebra's compiled text as
`head + generated + SEPARATOR + project_splice + body + epilogue`, where `head`
is the `target()` polyfill, `generated` is the `rheo-context()` binding and the
index helpers, `project_splice` is `[spine] prelude`, and `epilogue` is the
metadata beacon. Every one of those prefix segments is newline-terminated ---
`SEPARATOR` is a literal `"\n\n"` (`source_injector.rs:112`) --- which means the
author's own text starts at a line boundary and every character in it keeps its
original column. **The transformation an editor has to undo is a constant line
offset.** That is a much weaker requirement than the general case, and it is why
the proxy design below is a few hundred lines rather than a subsystem.

rheo also already tracks the strong version. `SourceMap`
(`crates/core/src/synth/source_map.rs`) records each byte range of the
synthesized text as `Injected` or `Authored { file, start }`, and
`SourceMap::resolve` translates a synthesized range back to an authored one,
returning `None` rather than guessing when the range starts in injected text or
straddles a boundary. `RheoWorld` keeps one per `FileId`
(`crates/core/src/world.rs:301`), and `DiagnosticReport::resolve`
(`crates/core/src/diagnostics/report.rs:141`) runs the whole remap eagerly at the
end of each compile, marking anything unmappable as `generated: true` so it can
be reported honestly instead of being smeared onto an innocent line of the
author's file. The `--emit-bundle-source` hint that lands on those diagnostics is
the CLI's version of exactly the problem an LSP has to solve, and it is already
solved.

The reason this matters beyond convenience is that the line-delta shortcut breaks
for the prelude and for marrow, both of which are authored files whose text is
spliced into a *different* file's compiled source. A diagnostic in the prelude
must be reported against the prelude's own URI, not against whichever vertebra
happened to trigger it, and no line delta on the vertebra can express that.
`SourceMap` can. So the proxy should use the line delta for the common path and
`SourceMap` for attribution, which means `SourceMap` needs to stop being
`pub(crate)` --- today `crates/core/src/lib.rs:13` declares `synth` as
`pub(crate)`, so `RheoWorld::source_map` returns a type an external crate cannot
name.

## What tinymist offers, and what it does not

tinymist is a workspace of separately published crates: `tinymist-query` for the
analysis (hover, completion, goto-definition), `tinymist-world` for the `World`,
`tinymist-vfs` for the file system, `tinymist-package` for package resolution,
`tinymist-project` for the `tinymist.lock` project model. The seam intended for
embedders is the `CompilerFeat` trait, which lets you supply your own
`AccessModel`, `PackageRegistry` and `FontResolver` and get a `World` that
`tinymist-query` will happily analyse. `OverlayAccessModel` is a ready-made
memory-shadows-disk layer. On paper this is a good fit: rheo would supply
synthesized bytes through an `AccessModel` and its `[packages]` resolution
through a `PackageRegistry`.

In practice there are three problems with going in through the Rust seam, and one
of them is fatal on its own.

The fatal one is versioning. tinymist's `Cargo.toml` pins `typst = "0.15.1"` and
then patches every `typst*` crate to `git = "https://github.com/Myriad-Dreamin/typst.git", tag = "tinymist/v0.15.1"`
--- a maintainer fork that exports private internals for analysis. rheo pins
`0.15.0` from crates.io (`Cargo.toml:35-42`). Two different `typst` crate
instances in one binary are two different `FileId` types, two different `Source`
types, two different everything; `RheoWorld` could not be handed to
`tinymist-query` at all. Closing that gap means rheo adopting the same
`[patch.crates-io]` block, which is to say rheo's entire build --- CLI, plugins,
release pipeline --- coming to depend on one person's Typst fork, and moving
whenever it moves. For a publishing tool whose whole proposition is that Typst is
a stable foundation, that is not a trade I would make.

The same objection applies to linking the published `tinymist` crate to run
the whole server in-process, which would make `rheo` standalone.
`docs/lsp/spikes/in-process-tinymist.md` tested that. Its published manifest
asks for plain crates.io Typst, but the code does not build against it: it
calls fork-only API. With tinymist's own patches copied in, it builds with one
`typst` shared with `rheo-core` and answers a hover in-process. Because the
patch applies to the whole graph, though, rheo itself then compiles against
the fork and can no longer publish to crates.io. The versioning objection
still holds. That spike recommends embedding a prebuilt tinymist binary behind
the existing subprocess seam.

The second is that there is no preprocessing hook, and this is not an oversight
waiting to be filled in. tinymist's only scripting hooks are `tinymist.onPaste`,
`tinymist.onWatch` and `tinymist.onCodeAction`, all editor-UX affordances that
never touch source text, and the last two are still marked unimplemented. Issue
[#1846](https://github.com/Myriad-Dreamin/tinymist/issues/1846) is precisely our
case --- someone with a working `.typmax` preprocessor asking for integration ---
and the maintainer's answer was that they do not want new file extensions and
that such support "will probably not get distributed with tinymist extension,
because it is not likely needed by most users, and we need a new extension like
tinymist-html". The issue is closed with no code path added. The stance is
reasonable and it is also clear: a derived dialect is somebody else's binary.

The third is that tinymist has no notion of a source map, so even the Rust-seam
route would leave the position translation entirely to us. Every position
tinymist emits --- diagnostic ranges, hover ranges, goto targets, semantic tokens
--- is in the coordinate space of whatever `Source` text it compiled. Substituting
content is supported; accounting for the substitution is not.

Which means the work is ours wherever we stand, and the only question left is
whether we do it inside a binary that has swallowed a Typst fork, or outside one
that has not.

## The design: a proxy that speaks LSP on both sides

> **2026-12-09:** the bundle-compiling tinymist child is retired; `rheo lsp` runs the page child only. tinymist 0.15 reports every bundle-target compile as `compileError` and answers label queries only from its last good compile, so in bundle mode definition returns `null` and completion `[]` (reproduced with a hand-written bundle, no rheo involved), and it cost too much per compile (see `spikes/keystroke-latency.md`). Cross-page labels and project-wide diagnostics come from rheo's own `Build::check` and its `LabelIndex`. The analysis below is kept as written.

`rheo lsp` is a language server to the editor and a language client to a
`tinymist` subprocess it spawns. Editors point at `rheo lsp` instead of
`tinymist`; in Neovim that is one line of `lspconfig`, in VS Code a setting or a
thin extension that shells out, in Emacs an `eglot-server-programs` entry. This
is the answer to "can it just be an extension" --- it cannot, but the
installation cost is about the same as one, and it is identical across all three
editors because it lives in the protocol rather than in any editor's plugin API.

> **2026-12-10:** the process the editor starts is a router, so one server
> covers every rheo project under the workspace, not only the one at or above
> it. Zed and its kind start one server per workspace folder, and a folder
> holding several projects used to get none. The router starts one child
> `rheo lsp` per project, the first time a document in it opens, and forwards
> each message to the child its document's project belongs to; the child is
> the single-project proxy described here, unchanged, with the project as its
> workspace. The child started for the editor's own `initialize` answers it
> and gets everything outside any project. `workspace/symbol` and `shutdown`
> go to every child and their answers are merged; ids and progress tokens the
> children originate are made unique per child on the way to the editor.

Four mechanisms carry it.

**Serve the whole spine as open documents.** tinymist reads unopened files from
disk, so substituting content only for the buffer the author has focused would
leave every other vertebra un-injected and every cross-file query wrong. A proxy
is a client on its downstream side, so it can send `textDocument/didOpen` for
files the user never opened: on initialisation it resolves the project's spine
and opens every vertebra with its synthesized text. tinymist's VFS overlay then
holds rheo's view of the project entire, and disk is never consulted for a `.typ`
under `content_dir`. Incoming edits are applied to the proxy's own copy of the
author's text, re-synthesized, and forwarded downstream as full-text changes.

**Inline the context instead of configuring it.** `build_inputs`
(`crates/core/src/world.rs:46`) inserts `rheo-context` as `ctx.to_value()` --- a
real `Value::Dict` --- which rheo can do only because it builds the `Library`
itself. tinymist can be given `sys.inputs` through `--input` in
`typstExtraArgs`, but `--input` carries strings and nothing else, so there is no
configuration of stock tinymist that reproduces the dict. The way out is that
rheo already has the dict in serialized-Typst form: `global_context` returns a
`TypstLiteral` (`crates/core/src/reticulate/spine/serialize.rs:42`), and
`TypstLiteral` exists to be written out as source. An LSP-mode injector emits the
literal inline in the prefix --- `#let rheo-context() = (handle: "…", …, ..(<the
dict>))` --- and rewrites the `target()` polyfill the same way, instead of
reaching for `sys.inputs` at all. The cost is the spine literal duplicated per
open file, which is the same arithmetic `[spine] prelude` already warns about and
is untroubling at editor scale.

**Pin the bundle as main.** A vertebra compiled alone cannot resolve
`#link(<chapters:intro>)`, because the handle anchors are emitted into the
synthesized bundle root by `BundleSource::render`
(`crates/core/src/reticulate/bundle_source.rs:76`), not into any vertebra. Serving
`rheo_spine.typ` into the overlay and pinning it as tinymist's entrypoint gets
cross-file links resolving for free and, better, makes tinymist's view of the
project the same shape as a real build --- one compile over the whole bundle,
diagnostics arriving tagged with the `FileId` of the vertebra that caused them.
Whether tinymist will accept a pinned main that exists only as an unsaved overlay
is the first thing a spike should check.

**Translate on the way back.** Every position in every response gets the inverse
of the transformation applied to the request: subtract the file's line delta,
suppress or relocate anything landing in injected text, and attribute anything
resolving to the prelude or a marrow file to that file's own URI. The common case
is arithmetic. The uncommon case is a `SourceMap` lookup, which is why `synth`
needs a narrow public surface.

## What this buys, and what it does not

It buys the whole of tinymist's analysis --- completion over Typst's standard
library and over `@rheo` packages, hover, goto-definition, formatting, semantic
tokens --- on files that currently light up red, plus diagnostics that are
rheo's own rather than a per-file compiler's guesses about a file it was never
meant to see alone. It does not buy anything rheo-specific for free:
autocompleting a handle in `#link(<…>)`, jumping from a handle to the vertebra it
names, or a hover on `rheo-context()` that explains the field are all things the
proxy is well placed to serve itself, by answering those requests rather than
forwarding them, but they are additional work and should be scoped separately
from the base.

It also inherits a version coupling of its own, just a much weaker one: the proxy
depends on tinymist's *protocol* behaviour rather than its types, so a tinymist
upgrade is a compatibility question rather than a compile error. rheo keeps its
own typst 0.15.0, tinymist keeps its fork, and the two only ever exchange JSON.

## Open questions for a real spike

1. Will tinymist accept a pinned main file that exists only as an unsaved
   overlay, with no disk backing? Everything above rests on this.
2. Does pinning the bundle root give diagnostics tagged per included vertebra, or
   does everything collapse onto the main file's `FileId`? If the latter, the
   proxy has to reconstruct attribution from the bundle's own `SourceMap`, which
   is possible but noticeably more work.
3. How does completion behave inside an `#include`d file when the entrypoint is
   the bundle root --- does `tinymist-query` scope completions to the file under
   the cursor, or to the entry?
4. What is the re-synthesis and re-compile latency on a keystroke for a project
   the size of `rookery`? The cold-compile profile in
   rheo's own `docs/spikes/rookery-compile-profile.md` is the baseline to beat, and if a
   full bundle compile per keystroke is too slow the answer is probably
   debouncing plus a cheaper per-file mode, not a different architecture.
5. Does the inlined-literal trick actually typecheck against `typ/rheo.typ`'s
   expectations, or does something in the template read `sys.inputs` directly and
   need the same treatment?
6. Minimum public surface in `rheo-core`: `SourceMap` and `AuthoredFile` at
   least, probably a dedicated LSP-mode entry point that returns synthesized text
   plus map plus line delta for a given path, so the proxy never reassembles the
   injection itself and the two cannot drift.
