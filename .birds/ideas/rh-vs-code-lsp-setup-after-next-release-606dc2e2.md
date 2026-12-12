---
id: rh-vs-code-lsp-setup-after-next-release-606dc2e2
short-id: '60'
title: VS Code LSP setup after next release
created-at: 2026-12-12T13:09:35+01:00
priority: 3
labels:
- docs-lsp-howto
- parked
deps:
- blocked-by:rh-docs-rheo-lsp-needs-no-tinymist-2fc820ee
closed: false
---
## Parked until a release ships `rheo probe`

This bird is parked on purpose. **Unpark it (`bd idea unpark <this id>`) only when rheo.ohrg.org has moved to a rheo release newer than v0.7.0.** That move is the post-release step in `docs/new-releases.md` that bumps `RHEO_VERSION` in `site/build.sh`, `version` in `site/rheo.toml` and `#let rheo-version` in `site/pages/index.typ`. If you are a worker and `rg -n 'RHEO_VERSION="v0.7.0"' site/build.sh` still prints a hit, stop and report that the bird is not ready yet. Do not edit anything.

## Lands with bundled tinymist

The next release is also planned to bundle tinymist with rheo (birds "bundled tinymist", "release zips bundle tinymist", and "docs: rheo lsp needs no tinymist", id `rh-docs-rheo-lsp-needs-no-tinymist-2fc820ee`). This bird depends on that docs bird, because both edit `site/pages/lsp.typ` and the docs bird rewrites the page's opening paragraph about what `rheo lsp` needs installed. The VS Code section below says nothing about tinymist being on `PATH`, so it holds either way. With bundled tinymist, VS Code users need nothing beyond the Tinymist extension and a release build of rheo. Do not add a sentence about that to this section; the page's opening covers it.

## Problem

The LSP page, `site/pages/lsp.typ`, has a setup section for each editor, but none for VS Code. VS Code's Tinymist extension can run rheo as its server through its `tinymist.serverPath` setting. Before starting a server, though, the extension checks the binary by running `<serverPath> probe` and accepts it only if that exits 0. rheo answers that with a hidden `rheo probe` subcommand, which landed after v0.7.0 was tagged. A VS Code section published while the site still documents v0.7.0 would tell people to do something that fails with "Could not find a valid tinymist binary". So the section was written and then held back.

## Solution

Put the VS Code section back between the Neovim and Zed sections of `site/pages/lsp.typ`, exactly as written below.

## Steps

1. Do the precondition check at the top of this bird. Before continuing, also confirm the released binary has the command: `rg -n '"probe"' crates/cli/src/lib.rs` must print at least one hit.
2. Find the insertion point: `rg -n '^== Zed' site` gives one hit, in `site/pages/lsp.typ`. The `== Neovim` section sits right above it.
3. Insert this text immediately before the `== Zed` line, so that a blank line separates it from the Neovim section above and from `== Zed` below:

````typst
== VS Code

Install the Tinymist extension and point it at `rheo` in your `settings.json`:

```json
{
  "tinymist.serverPath": "/absolute/path/to/rheo"
}
```

The extension then starts `rheo lsp` where it would have started tinymist. Use the path `which rheo` prints.
````

(The outer four-backtick fence is only this bird's quoting. Insert the content between the fences, including its inner three-backtick `json` block.)

## Non-goals

- Do NOT change any other section of the page.
- Do NOT edit Rust code. `rheo probe` already exists.
- Do NOT bump versions in `site/build.sh`, `site/rheo.toml` or `site/pages/index.typ`. That is the release step this bird waits for, not part of it.

## Verify

```bash
rg -n 'tinymist.serverPath' site/pages/lsp.typ     # one hit
rg -n '^== (Neovim|VS Code|Zed)' site/pages/lsp.typ # in that order
cargo run -q -- compile site --html                 # succeeds
```

Touches: site/pages/lsp.typ