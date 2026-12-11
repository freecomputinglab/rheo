---
id: rh-in-process-tinymist-spike-8dc884a2
short-id: 8d
title: in-process tinymist spike
created-at: 2026-12-10T20:32:08+01:00
priority: 3
labels:
- feat-lsp-vendor-tinymist
deps:
- blocked-by:rh-typst-0-15-1-d5a7f185
closed: true
closed-at: 2026-12-11T12:48:42+01:00
---
# Spike: can rheo link tinymist and run it in-process?

Goal: answer, with a working probe and a short written verdict, whether rheo can link the `tinymist`
library crate and run tinymist's language server inside the `rheo` process. Today `rheo lsp` starts
`tinymist lsp` as a subprocess and fails when tinymist is not on PATH. The aim is a standalone `rheo`
binary. This bird lands a probe and a document, and changes no shipped code.

Touches: docs/lsp/spikes/in-process-tinymist.md, docs/lsp/spikes/in-process-tinymist/probe/Cargo.toml, docs/lsp/spikes/in-process-tinymist/probe/Cargo.lock, docs/lsp/spikes/in-process-tinymist/probe/src/main.rs, docs/lsp/architecture.md

## Background (verified at filing)

- rheo builds against typst 0.15.1 from crates.io. Bird `rh-typst-0-15-1-d5a7f185` ("Builds rheo against typst 0.15.1")
  does that and lands before this one; check with
  `rg -nF 'typst = "0.15.1"' /home/lox/code/_tangled/rheo/Cargo.toml` (one hit). If it prints nothing,
  stop and report that the bump has not landed.
- `docs/lsp/architecture.md`, section "What tinymist offers, and what it does not"
  (`rg -nF 'What tinymist offers' /home/lox/code/_tangled/rheo/docs/lsp/architecture.md`, one hit,
  ~line 80), argues against linking tinymist. Its reasoning is that tinymist's *workspace* patches every
  `typst*` crate to a fork (`git = "https://github.com/Myriad-Dreamin/typst.git", tag = "tinymist/v0.15.1"`).
  Read that section first.
- New fact not in that document: tinymist's *published* crate does not carry that patch.
  `cargo info tinymist@0.15.2` shows a library target (`[lib] name = "tinymist"`,
  `crate-type = ["cdylib","rlib"]`), license Apache-2.0, rust-version 1.92, and
  `[dependencies.typst] version = "0.15.0"`, a caret requirement that crates.io 0.15.1 satisfies.
  So a plain crates.io dependency on `tinymist` might build against rheo's own typst with no fork. That
  is the hypothesis this spike tests.
- The `tinymist lsp` binary entry lives in a crate called `tinymist-cli`, which is **not** published.
  The library exposes the server: `tinymist::ServerState::main(client, config, start)` and
  `ServerState::install_lsp(LspBuilder<T>)`, with initializers `tinymist::RegularInit` / `SuperInit`
  (from `lsp::init`). The `sync-ls` crate (0.15.14) provides
  `sync_ls::transport::io_transport(kind, inp, out)` over any `BufRead`/`Write`, plus
  `LspClientRoot::new` and `LspBuilder::build()`. How tinymist-cli wires these together is
  **unconfirmed**. Read the registry source (`~/.cargo/registry/src/*/tinymist-0.15.2/src/`, which
  `cargo info` has already downloaded, and `sync-ls-*`) or tinymist's GitHub repository
  (`crates/tinymist-cli/src`) to find it.
- Precedent for a throwaway probe: `docs/lsp/spikes/keystroke-latency/bench/Cargo.toml` is a standalone
  crate with its own empty `[workspace]` table, not a member of rheo's workspace, depending on
  `rheo-core = { path = "../../../../../crates/core" }`. Spike write-ups sit beside it as
  `docs/lsp/spikes/<name>.md`, opening with a bold one-paragraph verdict (see
  `docs/lsp/spikes/tinymist-overlay-main.md`).

## Steps

1. Create `docs/lsp/spikes/in-process-tinymist/probe/` as a standalone crate on that precedent: an empty
   `[workspace]` table, `publish = false`, edition 2024, and dependencies
   `rheo-core = { path = "../../../../../crates/core" }` (which puts rheo's typst 0.15.1 in the same
   graph), `tinymist` (try the newest 0.15.x that `cargo info` lists, and record which), `sync-ls`, and
   whatever else the wiring needs. No `[patch]` section at first.
2. `cargo build --release` in the probe and record what happens:
   - Does it resolve to exactly one `typst` (check `cargo tree -i typst`)?
   - If it fails to compile, record the first errors, then try once more with tinymist's fork patch
     (`[patch.crates-io]` for each `typst*` crate, pointing at the git tag above) and record that result
     too.
3. If it builds, make `src/main.rs` run a real session in-process:
   - Start tinymist's server on one thread through `sync-ls`'s `io_transport`, over in-memory pipes
     (for example `std::io::pipe()` or `os_pipe`). Do not spawn a process.
   - Drive it from the main thread: send `initialize`, then `initialized`, then `textDocument/didOpen`
     for an in-memory `file:///tmp/probe/a.typ` holding `#let x = 1\n#x`, then a `textDocument/hover`
     on the `x` of line 1, then `shutdown` and `exit`.
   - Print each response.
4. Measure and record:
   - the size of the probe's release binary, and of `rheo` built with `cargo build --release` at the
     repository root, for comparison;
   - the probe's clean release build time;
   - whether tinymist needs `typst-kit` features or system fonts that rheo lacks;
   - anything it writes to disk or stdout outside the protocol.
5. Write `docs/lsp/spikes/in-process-tinymist.md`: the bold verdict paragraph first, then setup (exact
   versions), results for steps 2-4 including the response JSON from step 3 trimmed to what matters,
   and a recommendation. The recommendation is one of: link in-process with no patch, link only with
   the fork patch (state the cost), or embed a prebuilt tinymist binary instead. Include the concrete
   seam rheo's proxy would need. Today `TinymistChild` (`rg -nF 'struct TinymistChild'
   /home/lox/code/_tangled/rheo/crates/cli/src/lsp/proxy.rs`, one hit, ~line 853) holds concrete
   `Child`/`ChildStdin`/`ChildStdout`/`ChildStderr`, and its stdout pump runs
   `Framing::read_frame(&mut stdout)` on a thread.
6. In `docs/lsp/architecture.md`, under "What tinymist offers, and what it does not", add one paragraph
   pointing to the new spike and stating its verdict. If the spike found the versioning objection no
   longer holds, say so there plainly instead of leaving the old argument standing unqualified.

## Non-goals

- Do not change any crate under `crates/`, the root `Cargo.toml`, or `flake.nix`. The probe is
  standalone, and wiring tinymist into `rheo lsp` is a separate bird.
- Do not add the probe to the workspace `members`.
- Do not leave a build product (`target/`) inside `docs/`. Check that the probe's `target/` is ignored
  (`rg -n target /home/lox/code/_tangled/rheo/.gitignore`), and if it is not, add a `.gitignore`
  holding `target/` next to the probe's Cargo.toml.

## VERIFY

1. `(cd /home/lox/code/_tangled/rheo/docs/lsp/spikes/in-process-tinymist/probe && cargo build --release)`
   exits 0, *or* the spike document's verdict says it does not build and quotes the error.
2. If it builds, `docs/lsp/spikes/in-process-tinymist/probe/target/release/<probe-name>` prints an
   `initialize` result and a hover response.
3. `rg -n 'in-process-tinymist' /home/lox/code/_tangled/rheo/docs/lsp/architecture.md` finds the new
   paragraph.
4. `just lint` still exits 0 at the repository root (nothing shipped changed).