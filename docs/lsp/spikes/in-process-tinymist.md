# Spike: linking tinymist into rheo and running it in-process

**Verdict: YES, it runs, but NOT without the fork. The published `tinymist`
0.15.2 crate does not build against crates.io Typst. It calls fork-only API
(`FuncInner`, `Func::inner`, `Frame::content_hint`, `PdfDocument::data`,
`typst_svg::pdf_to_svg`), so the hypothesis that a plain crates.io dependency
sidesteps the fork is false. With tinymist's own `[patch.crates-io]` copied
into the probe (the Typst fork at `tinymist/v0.15.1`, a `typst.ts` revision for
`reflexo`, and three git-only formatter crates), plus exact pins on six sibling
crates, the probe builds with exactly one `typst` in the graph, shared with
`rheo-core`. It then runs a real session with no subprocess and no pipes to the
outside: `initialize` answered in 96 ms, a `hover` on `x` in `#let x = 1\n#x`
answered `let x = int;` with sampled value `1` in 5 ms, and `shutdown`/`exit`
ended the server thread cleanly. The price is that rheo's whole build, its
release binaries and its published crates would have to compile against one
maintainer's Typst fork. The recommendation is to embed a prebuilt tinymist
binary instead and keep the subprocess seam.**

## Setup

- rheo: this flight's workspace, version 0.7.0, building against
  `typst = "0.15.1"` from crates.io.
- Rust 1.92.0, `nproc` = 12.
- Probe: `docs/lsp/spikes/in-process-tinymist/probe/`, a standalone crate with
  an empty `[workspace]` table (not a workspace member), its own `target/`
  (ignored by the `.gitignore` beside its `Cargo.toml`) and a committed
  `Cargo.lock`. It depends on `rheo-core` by path, so rheo's Typst is in the
  same graph.
- `tinymist = { version = "=0.15.2", default-features = false, features = ["system"] }`.
  0.15.2 is the newest `tinymist` on crates.io, even though the rest of the
  workspace has published up to 0.15.14 and the `tinymist` on this machine's
  `PATH` is 0.15.12. The default features are `web` (wasm-bindgen) and
  `no-content-hint`; `system` is what `tinymist lsp` uses (tokio
  multi-thread, the editor actor on a spawned task, the system access model).

Versions that ended up in the probe's lockfile:

| crate | version |
|---|---|
| `tinymist`, `sync-ls`, `tinymist-query`, `tinymist-analysis`, `tinymist-lint`, `tinymist-render`, `typlite`, `tinymist-assets` | 0.15.2 (crates.io) |
| `tinymist-world`, `-project`, `-std`, `-vfs`, `-task`, `-package`, `-l10n`, `-derive` | 0.15.0 (crates.io; nothing newer is published) |
| `typst` and every `typst-*` it patches | 0.15.1, `git = Myriad-Dreamin/typst`, tag `tinymist/v0.15.1` (`59b5999d`) |
| `reflexo`, `reflexo-typst`, `reflexo-vec2svg`, `reflexo-typst2vec` | 0.7.0, `git = Myriad-Dreamin/typst.ts`, rev `5904247a` |
| `typstfmt` | 0.13.1, `git = Myriad-Dreamin/typstfmt`, tag `v0.13.1` |
| `typst-ansi-hl` | 0.5.0, `git`, rev `3867cb72` |
| `typstyle-core` | 0.14.4, `git`, rev `992f3611` |

## Building: four attempts

### 1. No patch: does not build

`cargo tree -i typst` already shows the problem before anything compiles: two
Typsts, `0.15.1` and `0.14.2`. `tinymist` 0.15.2 declares
`reflexo = "0.7.0"`, and the published `reflexo` 0.7.0 requires `typst
0.14.2`; its own workspace patched `reflexo` to a git revision that tracks
Typst 0.15. A second copy of the `reflexo` stack, 0.8.0-rc3, arrives through
`tinymist-render`/`tinymist-project`.

`cargo build --release` then fails after 4 min 13 s in two crates:

```
error[E0432]: unresolved import `typst_svg::pdf_to_svg`
  --> reflexo-typst2vec-0.8.0-rc3/src/convert.rs:17:5
error[E0599]: no method named `data` found for reference `&visualize::image::pdf::PdfDocument`
error[E0599]: no method named `content_hint` found for reference `&typst::layout::Frame`
error: could not compile `reflexo-typst2vec` (lib) due to 3 previous errors
error[E0432]: unresolved import `typst::foundations::FuncInner`   (5 times)
error[E0599]: no method named `inner` found for reference `&typst::foundations::Func`   (8 times)
error: could not compile `tinymist-analysis` (lib) due to 14 previous errors
```

Every one of these is a symbol the fork adds. Comparing `typst/typst` at
`v0.15.1` with the fork's `tinymist/v0.15.1` tag gives 8 commits over 18 files
("Expose function details", "record label position", "make `typst_html::{tag,
charset}` public", "add extra data function to PdfDocument", "make
`pdf_to_svg` public", "Add extra content hint", and two small fixes). Most are
visibility changes, but some touch behaviour: `typst-layout`'s
`inline/linebreak.rs` (+28/−15), `flow/collect.rs` (+16) and
`library/layout/frame.rs` (+15). The fork is not only an export shim.

`cargo info tinymist@0.15.2` shows `typst = "0.15.0"` because publishing turns
`typst = { version, git }` into a bare version requirement. Crates.io 0.15.1
does satisfy that requirement, but the code was written against the fork.

### 2. Typst fork patch only: still fails

Adding tinymist's `[patch.crates-io]` block for the 14 `typst*` crates (tag
`tinymist/v0.15.1`; tinymist's own v0.15.2 workspace used `tinymist/v0.15.0`,
but that tag's crates are version 0.15.0 and cannot satisfy rheo's
`typst = "0.15.1"`) fixes `tinymist-analysis`. `reflexo-typst2vec` 0.7.0 from
crates.io still fails, because it now meets crates.io `typst` 0.14.2:

```
error: could not compile `reflexo-typst2vec` (lib) due to 3 previous errors
```

### 3. Plus `reflexo` patch: a version skew inside tinymist

Patching `reflexo`/`reflexo-typst`/`reflexo-vec2svg` to the `typst.ts`
revision tinymist's v0.15.2 workspace uses (`5904247a`, version 0.7.0, Typst
0.15) leaves exactly one `typst`. The build then fails in `typlite`:

```
error[E0308]: mismatched types
   --> typlite-0.15.14/src/parser/media.rs:269:42
    |     .select_in_workspace(MEMORY_MAIN_ENTRY.vpath().get_with_slash()),
    |                          expected `&Path`, found `&str`
```

`tinymist` 0.15.2's caret requirements resolve `tinymist-query`, `typlite`,
`tinymist-analysis`, `tinymist-lint`, `tinymist-render` and `sync-ls` to
0.15.14, which were built against a newer `tinymist-world` that has never been
published (the newest on crates.io is 0.15.0). Pinning all six to `=0.15.2` in
the probe fixes this and drops the `reflexo` 0.8.0-rc3 stack.

### 4. Plus the git-only formatter crates: builds

The last failure was in `tinymist` itself:

```
error[E0422]: cannot find struct, variant or union type `Config` in crate `typstfmt`
error[E0308]: mismatched types  ... expected `typst_ansi_hl::ext::typst_syntax::Source`,
                                    found `typst::typst_syntax::Source`
```

The workspace has `typstfmt = { version = "0", git = ".../typstfmt", tag =
"v0.13.1" }`. Published as `typstfmt = "0"`, it resolves to an unrelated
crates.io `typstfmt` 0.1.0. `typst-ansi-hl` and `typstyle-core` are also
patched to git in the workspace. With those three patched as well, the build
succeeds.

**`cargo tree -i typst`: one `typst`**, `v0.15.1
(https://github.com/Myriad-Dreamin/typst.git?tag=tinymist%2Fv0.15.1#59b5999d)`,
which both `rheo-core` and `tinymist` depend on. `cargo tree -d` still lists
`typst-syntax`, `typst-utils` and `typst-timing` 0.13.1, pulled in only by
`typstfmt`, which formats source text and never exchanges types with the rest
of the graph.

Because the patch is graph-wide, **`rheo-core` itself compiled against the
fork**, and so did crates.io `typst-kit` 0.15.1. That is the whole cost of
this route in one line: it is not possible to link tinymist and keep rheo on
upstream Typst.

## The in-process session

`src/main.rs` starts tinymist on a thread and drives it from `main` over two
`std::io::pipe()` pairs. No process is spawned. The server side wires tinymist
up the way `tinymist-cli`'s `lsp` command does, with `io_transport` replacing
`with_stdio_transport`:

```rust
let (lsp_tx, lsp_rx, io_threads) =
    io_transport(MessageKind::Lsp, || BufReader::new(server_in), || server_out);
let mut conn = Connection::<Message>::channel();
conn.sender.lsp = lsp_tx;
conn.receiver.lsp = lsp_rx;
let conn: Connection<LspMessage> = conn.into();

let client = LspClientRoot::new(runtime.handle().clone(), conn.sender);
ServerState::install_lsp(LspBuilder::new(
    RegularInit { client: client.weak().to_typed(), font_opts: CompileFontArgs::default(), exec_cmds: Vec::new() },
    client.weak(),
))
.build()
.start(conn.receiver, false)?;
```

One wrinkle: `sync-ls` has no public constructor for a `Connection` over
channels the caller already owns. `TConnectionTx`/`TConnectionRx` carry a
`pub(crate)` marker field, so they can't be built with a struct literal. The
probe takes `Connection::channel()`, which supplies the event-loop pair, and
swaps its public `lsp` fields for the transport's. This works but relies on
field visibility rather than an API.

The client sent `initialize`, `initialized`, `textDocument/didOpen` for
`file:///tmp/probe/a.typ` (an overlay only; nothing exists on disk) holding
`#let x = 1\n#x`, `textDocument/hover` at line 1, character 1, then
`shutdown` and `exit`. Trimmed responses:

```json
initialize (96 ms): {"id": 1, "result": {
  "capabilities": {"hoverProvider": true, "positionEncoding": "utf-16",
    "textDocumentSync": {"change": 2, "openClose": true, "save": true},
    "executeCommandProvider": {"commands": ["tinymist.pinMain", "tinymist.exportPdf", ... 21 in all]},
    ...},
  "serverInfo": {"name": "tinymist", "version": "0.15.2"}}}

hover (5 ms): {"id": 2, "result": {
  "contents": "```typc\nlet x = int;\n```\n\n---\n\n### Sampled Values\n```typc\n1\n```",
  "range": {"start": {"line": 1, "character": 1}, "end": {"line": 1, "character": 2}}}}

shutdown: {"id": 3, "result": null}
server thread exited: Ok(())
total session: 108 ms
```

"Sampled Values: 1" means tinymist really compiled the overlay, not just
parsed it. The server made no server-to-client requests and sent no
notifications before these responses.

## Measurements

| | size | clean `--release` build (wall / user CPU) | peak RSS |
|---|---|---|---|
| probe (`tinymist` + `rheo-core`'s graph; default release profile) | 80.4 MB (65.3 MB stripped) | 4 min 23 s / 1849 s | 1.5 GB |
| `rheo` at the repository root (`lto = true`, `codegen-units = 1`) | 57.9 MB (52.9 MB stripped) | 6 min 01 s / 1041 s | 3.2 GB |
| `tinymist` 0.15.12 on `PATH` (nixpkgs), for reference | 78.0 MB | — | — |

The probe references only one `rheo-core` type, so the linker drops almost all
of rheo's own code: the probe's 80 MB is mostly tinymist plus Typst. A `rheo`
that links tinymist would therefore land somewhere near the sum of the two
minus the shared Typst, on the order of 100 MB, and under rheo's LTO profile
its release build would take longer than either build above. That estimate
was not built.

- **Fonts and `typst-kit`.** tinymist needs no `typst-kit` features. `typst-kit`
  in the graph comes from `rheo-core` alone. tinymist does its own font
  discovery (`CompileFontArgs::default()`, system fonts on). Under `strace`
  the session opened every font under the fontconfig directories in
  `/nix/store`, the same scan `tinymist lsp` does as a subprocess.
- **Disk and stdout outside the protocol.** None. `strace` shows no file
  opened for writing and no directory created during the session, and the
  working directory stayed empty. On stdout, tinymist writes only to the
  transport it is given. Its log (`env_logger`, via `tinymist::init_log`) goes
  to stderr. The one line it logged was
  `WARN sync_ls::server::lsp_srv: server is shutting down, while received notification exit`.
  `init_log` installs a process-global logger, which would collide with rheo's
  `tracing` subscriber; an embedder would skip it and bridge `log` into
  `tracing` instead.

## Recommendation: embed a prebuilt tinymist binary

Of the three options, linking in-process with no patch is not available: the
published crates do not build without the fork. Linking with the fork patch
works, as above, but it costs:

- **rheo's own Typst becomes the fork.** The patch is graph-wide, so the
  compiler, the plugins and the release binaries would compile
  every document through `Myriad-Dreamin/typst` rather than `typst/typst`, and
  that fork changes line-breaking and flow collection, not just visibility.
  The objection in `docs/lsp/architecture.md` stands as written.
- **rheo could no longer publish to crates.io.** A `[patch]` section only
  applies to the workspace that declares it. `cargo publish` strips it, and
  `rheo-core` would then depend on crates.io Typst while having been tested
  against the fork. Release step 1 (`cargo publish --workspace --dry-run`)
  would have to go, or be made meaningless.
- **Twenty `[patch]` entries and six exact pins, re-derived on every tinymist bump.**
  The published tinymist set is not self-consistent on its own (the 0.15.14
  siblings against an unpublished `tinymist-world`, `typstfmt = "0"` naming a
  different crate). Every upgrade means reading tinymist's workspace
  `Cargo.toml` at the matching tag and repeating this spike's steps 1–4, with
  rheo's Typst version gated on when the fork gets a matching tag.
- **The rest is manageable.** The build is about four minutes, and the
  binary grows by roughly the size of a tinymist. The `Connection` wiring is a
  workaround rather than an API.

Embedding a prebuilt binary keeps rheo on upstream Typst and keeps the
existing seam unchanged. rheo would carry the `tinymist` release binary for its
target (the same artifact the editor extensions ship), write it once to a
cache directory keyed by version, and spawn that path where it spawns
`"tinymist"` from `PATH` today. Version skew between rheo's Typst and
tinymist's is then the same as it is now, a protocol concern and not a type
concern.

### The seam either way

Both routes come down to one change in `crates/cli/src/lsp/proxy.rs`: what
`TinymistChild::spawn` constructs. Today `TinymistChild` holds a concrete
`Child`/`ChildStdin`/`ChildStdout`/`ChildStderr`, `start` runs
`Framing::read_frame(&mut stdout)` on a pump thread, and `RunningChild::finish`
calls `process.wait()`.

- **Embedded binary:** only the `Command::new("tinymist")` argument changes,
  from a `PATH` lookup to the extracted path. Nothing else in the proxy moves.
- **In-process (if it were ever chosen):** `TinymistChild` would hold
  `Box<dyn Write + Send>` for stdin, `Box<dyn Read + Send>` for stdout and
  stderr, and a "how to finish" handle that is either a `Child` or the server
  thread's `JoinHandle<anyhow::Result<()>>` plus `IoThreads`. The two
  `std::io::pipe()` pairs above give the `Read`/`Write` ends with exactly the
  framing `Framing::read_frame` already speaks, so the stdout pump, the stdin
  `ChildInput` and the stderr drain would not change. Stderr would become a
  `log`→`tracing` bridge rather than a pipe. The router's per-project children
  (`router.rs`'s `spawn_child`) re-run `rheo lsp` as a subprocess and would
  stay subprocesses, each hosting its own in-process tinymist, which also
  avoids running two `ServerState`s in one process.
