#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "cli")

= Command line

Every flag below beats the matching key in #link(<rheotoml>)[`rheo.toml`], which in turn beats Rheo's defaults.
Where a flag has a page of its own, the table links to it rather than repeating it.

== `rheo compile`

`rheo compile <path>` builds a project.
`<path>` is either a project directory or a single `.typ` file.
For a single file, Rheo writes `build/html/one.html`, `build/pdf/one.pdf` and `build/epub/one.epub` beside it (for a file called `one.typ`).

#table(
  columns: (auto, 1fr),
  align: (left, left),
  table.header[*Flag*][*Description*],
  [`--html`, `--pdf`, `--epub`],
  [Build only these formats. They combine, so `--html --epub` builds both and skips PDF.],
  [`--config <PATH>`],
  [Read a `rheo.toml` from somewhere other than the project root.],
  [`--build-dir <DIR>`],
  [Override `build_dir`, resolved against the current directory. See #link(<build-dir>)[Build directory].],
  [`--font-dir <DIR>`],
  [An extra font directory, appended to `font_dirs` or the `fonts/` autoscan. Repeatable.],
  [`--input <KEY=VALUE>`],
  [Set a `sys.inputs` key. Repeatable, and values are always strings. See #link(<inputs>)[Inputs].],
  [`--emit-bundle-source`],
  [Write the Typst source Rheo synthesizes for each format to `<build_dir>/<format>/.rheo-bundle.typ`. A debugging aid: you read it, Rheo never does.],
  [`--metadata-two-pass`],
  [Compile a second time, only when needed, so that a `#set document(title: ...)` inside a bounded code block is visible to other pages' `metadata-of` reads and `@handle` references. Slower.],
  [`--timings <OUTPUT_JSON>`],
  [Write Typst's own compilation timings to a JSON trace file. Experimental; the trace is large and the compile slows.],
  [`--iterations`],
  [Turn on Typst's instrumentation. The compile slows and gains overhead proportional to project size, so do not use it when timing builds.],
)

== `rheo watch`

`rheo watch <path>` takes everything `compile` does, and rebuilds when a file changes.
It serves HTML at `http://localhost:3000` with live reload.

#table(
  columns: (auto, 1fr),
  align: (left, left),
  table.header[*Flag*][*Description*],
  [`--open`],
  [Open the output once built. HTML opens in the browser.],
  [`--lsp`],
  [Also write check results for a running `rheo lsp` to follow. See #link(<lsp>)[LSP].],
  [`--events <FILE>`],
  [Append one JSON line to `FILE` per watch event: the server becoming ready, and each finished build.],
  [`--trigger <MODE>`],
  [What starts a rebuild: `fs` (the default) for filesystem changes, or `stdin` for `rebuild` lines written to standard input. The latter lets a script decide when to build.],
  [`--timings <OUTPUT_DIR>`],
  [As for `compile`, but takes a directory and writes one JSON trace per rebuild.],
)

The remaining flags (`--html`, `--pdf`, `--epub`, `--config`, `--build-dir`, `--font-dir`, `--input`, `--emit-bundle-source`, `--metadata-two-pass`, `--iterations`) behave as they do for `compile`.

== `rheo clean`

`rheo clean [path]` deletes the build directory.
`path` defaults to `.`.

#table(
  columns: (auto, 1fr),
  align: (left, left),
  table.header[*Flag*][*Description*],
  [`--config <PATH>`],
  [Read a `rheo.toml` from somewhere other than the project root.],
  [`--build-dir <DIR>`],
  [Clean this directory rather than the configured `build_dir`.],
  [`--packages`],
  [Also delete the cached repository checkouts for the project's `[packages]` namespaces. Do not run it during a build. See #link(<package-namespaces>)[Namespaces].],
)

== `rheo init`

`rheo init <path>` scaffolds a new project in `<path>`.
It takes no flags of its own; see #link(<init>)[Initializing a project].

== `rheo migrate`

`rheo migrate <path>` brings an older project up to the current version, and is marked experimental in `--help`.
It is a dry run that writes nothing until you pass `--apply`.
See #link(<migrate>)[Migrating projects].

== `rheo lsp`

`rheo lsp` runs Rheo's language server on stdio, proxying tinymist, which release builds carry; you point an editor at it rather than run it by hand.
See #link(<lsp>)[LSP] for setting one up.

`rheo lsp root [path]` prints the Rheo project root containing `path`, which defaults to `.`.
Neither form has flags beyond the global ones.

== Global flags

These work on every command.

#table(
  columns: (auto, 1fr),
  align: (left, left),
  table.header[*Flag*][*Description*],
  [`-q`, `--quiet`], [Print errors only.],
  [`-v`, `--verbose`], [Print debug output.],
  [`-h`, `--help`], [Print help for the command.],
  [`-V`, `--version`], [Print Rheo's version. Only on `rheo` itself.],
)
