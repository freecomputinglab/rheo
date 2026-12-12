---
id: rh-rheo-probe-for-vs-code-tinymist-f41c2952
short-id: f4
title: rheo probe for VS Code tinymist
created-at: 2026-12-12T12:56:48+01:00
priority: 3
labels:
- docs-lsp-howto
deps: []
closed: true
closed-at: 2026-12-12T12:59:09+01:00
---
## Problem

VS Code users run Typst through the tinymist extension, which has a `tinymist.serverPath` setting. Pointing that setting at the `rheo` binary would make VS Code start `rheo lsp` in place of tinymist, because the extension launches the server as `<serverPath> lsp` (confirmed in tinymist's `editors/vscode/src/lsp.system.ts`: `args: ["lsp", ...mirrorFlag]`, where `mirrorFlag` is empty in production builds).

But before launching, the extension checks the binary by running `<serverPath> probe` and accepts it only if the exit status is `0` (confirmed in `editors/vscode/src/lsp.ts`: `spawnSync(path, ["probe"], ...)` then `if (result.status === 0)`; stdout is never read). `rheo probe` is currently an unknown subcommand, so clap exits non-zero and the extension refuses `rheo`.

## Solution

Add a hidden top-level `probe` subcommand to the rheo CLI that does nothing and exits `0`. It must not appear in `rheo --help`.

## Steps

1. In `crates/cli/src/lib.rs`, find where subcommands are registered on the root command:
   `rg -n 'subcommand\(build_lsp_command\(\)\)' crates` — one hit, `crates/cli/src/lib.rs:108` at filing.
   Right after that line, register a new subcommand:
   `.subcommand(Command::new("probe").hide(true).about("Exit successfully; lets tinymist's VS Code extension accept rheo as its server"))`
   (`hide(true)` keeps it out of `--help`.) Keep it inline; do not add a `build_probe_command` function.
2. In the same file, find the dispatch match:
   `rg -n 'Some\(\("lsp", sub\)\)' crates` — one hit, `crates/cli/src/lib.rs:716` at filing, inside the `match matches.subcommand()` in the function that calls `cli.get_matches()`.
   Add an arm next to it: `Some(("probe", _)) => Ok(()),`
3. Check whether logging initialisation (`init_logging`, called before the match) prints anything to stdout or stderr on a normal run. If it does, that's fine (tinymist ignores output); do not special-case it.
4. Add one line to `skills/rheo-author/SKILL.md` only if it lists CLI subcommands exhaustively. As of filing it does not (it mentions `rheo lsp` in a bullet starting `` - `rheo lsp` — a language server``), so most likely no change is needed there.
5. Run `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do NOT change `rheo lsp`'s behaviour, flags, or the `rheo lsp root` subcommand.
- Do NOT accept or handle tinymist's `--mirror` flag. It is only passed by development builds of the extension.
- Do NOT document VS Code setup on the site. A separate bird (the LSP page rewrite, which depends on this one) does that.
- Do NOT add a `probe` mention to `site/pages/cli.typ`. The command is hidden on purpose.

## Verify

```bash
cargo run -q -- probe; echo "exit=$?"        # prints exit=0
cargo run -q -- --help | rg -c probe          # prints nothing (no match), i.e. probe is hidden
cargo test
cargo fmt --check && cargo clippy -- -D warnings
```

Touches: crates/cli/src/lib.rs