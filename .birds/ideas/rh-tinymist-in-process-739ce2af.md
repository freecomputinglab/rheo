---
id: rh-tinymist-in-process-739ce2af
short-id: '73'
title: tinymist in-process
created-at: 2026-12-10T20:32:08+01:00
priority: 3
labels:
- feat-lsp-vendor-tinymist
- human
deps:
- blocked-by:rh-in-process-tinymist-spike-8dc884a2
closed: false
---
# Runs tinymist inside `rheo lsp`

`rheo lsp` starts `tinymist lsp` as a subprocess, so it only works when a separate `tinymist` binary is on
PATH, and fails with "`tinymist` was not found on PATH; `rheo lsp` proxies it" when it is not. rheo
should be one standalone binary. Other tools, bower's language server among them, will spawn `rheo lsp`
and should need only `rheo` installed. Today every editor setup and every downstream tool also has to get
a compatible tinymist from somewhere.

## Solution

`rheo lsp` runs tinymist's language server inside its own process, linked as a library, with no external
`tinymist` needed. The proxy keeps its design: it still speaks LSP to tinymist, rewrites pages and maps
positions. Only the far end of the pipe changes, from a child process to an in-process server on its own
thread. Docs, the Neovim README, the rheo-author skill and the CLI help stop saying tinymist must be
installed.

## Method

**Depends on the spike.** Bird `rh-in-process-tinymist-spike-8dc884a2` ("Spike: can rheo link tinymist and run it in-process?") writes
`docs/lsp/spikes/in-process-tinymist.md` and a working probe under
`docs/lsp/spikes/in-process-tinymist/probe/`. Its verdict decides the shape of this work: link with no
patch, link with tinymist's typst fork patch, or fall back to embedding a prebuilt binary. Read it first;
the probe's `main.rs` is the wiring to lift.

**Where**:
- `crates/cli/src/lsp/proxy.rs`: `struct TinymistChild` (~line 853) holds concrete `Child`, `ChildStdin`,
  `ChildStdout` and `ChildStderr`. `TinymistChild::spawn` (~line 861) is `Command::new("tinymist").arg("lsp")`
  with all three piped, and its only caller is `page: TinymistChild::spawn()?,` (~line 69).
  `fn start` (~line 889) spawns a stdout pump (`Framing::read_frame(&mut stdout)` on the raw
  `ChildStdout`) and a stderr drain. `RunningChild::finish` waits on the process and joins the threads.
  `ChildInput` wraps `Arc<Mutex<ChildStdin>>`. The seam to generalise is: a `Read` for the server's
  output, a `Write + Send` for its input, an optional log stream, and a lifecycle handle (join the
  thread instead of `wait` on a process). Shutdown today relies on EOF on the child's stdin; an
  in-process server must also stop on EOF, or be told to.
- `crates/cli/Cargo.toml` / the root `Cargo.toml`: the `tinymist` dependency (and any patch the spike
  found necessary).
- Tests that assume a subprocess:
  - `crates/cli/tests/lsp_router.rs` counts descendant processes by `stat.contains("(tinymist)")`
    (~lines 117 and 228, "one tinymist per child").
  - `crates/cli/tests/lsp_session.rs` has `tinymist_children()` (~line 104) and asserts
    `tinymist_children(), 1` (~line 222).
  - `proxy.rs`'s test assert "tinymist {pid} was not waited on" (~line 1125) checks for a process.
  - The `tinymist_on_path()` skips (proxy.rs ~line 1074; also `lsp_passthrough.rs` ~24, `lsp_router.rs`
    ~176 and `lsp_session.rs` ~199/365/456) become unnecessary, so these tests should always run.
- User-facing text to update: `editors/nvim/README.md` line 4 ("`rheo` and `tinymist` must both be on
  `PATH`"), `skills/rheo-author/SKILL.md` ~line 27 ("proxies `tinymist` (which must be on `PATH`)"), the
  clap help `.about("Run the rheo language server (proxies tinymist) on stdio")` in
  `crates/cli/src/lib.rs` ~line 398, and the Unreleased `rheo lsp` entry in `changelog.md` ("It runs
  tinymist itself…"). `rg -n 'tinymist' README.md editors skills crates/cli/src/lib.rs changelog.md` finds
  them all. `CLAUDE.md` says the rheo-author skill must change in the same commit as the behaviour it
  documents.
- `flake.nix`: `tinymist` is in the devShell (~line 74) only for this. `packages.default` has no wrapper,
  so the shipped package never had tinymist on PATH; that is the bug this fixes for nix users too.

**Context**: Each rheo project child (`rheo lsp` re-executed with `RHEO_LSP_CHILD=1`, see
`router.rs` `spawn_child`) owns one tinymist today. With tinymist in-process, each child keeps owning
one, so there is still one per project, just no longer a separate process. tinymist is Apache-2.0 and
rheo is MIT/Apache dual-licensed, so linking it is compatible.

**Open decisions**:
- Whether to keep a `RHEO_TINYMIST=<path>` (or similar) escape hatch that still spawns an external
  tinymist, for debugging against a newer tinymist.
- Whether in-process tinymist sits behind a cargo feature (default on) to keep a slim build possible.
- How to treat the binary-size and build-time costs the spike measured.

**Not in scope**: changing what the proxy rewrites or answers itself.

**Done when**: `just lint` and `just test` pass with no `tinymist` on PATH (for example
`env PATH=$(dirname $(which cargo)):/usr/bin just test` inside the devShell after removing tinymist
from it). `rheo lsp` serves a hover in Neovim with tinymist uninstalled. `rg -n 'tinymist.*PATH'
README.md editors skills crates/cli/src` finds nothing.