---
id: rh-docs-rheo-lsp-needs-no-tinymist-2fc820ee
short-id: 2f
title: 'docs: rheo lsp needs no tinymist'
created-at: 2026-12-11T13:07:38+01:00
priority: 3
labels:
- feat-lsp-bundled-tinymist
deps:
- blocked-by:rh-tinymist-in-process-739ce2af
- blocked-by:rh-release-zips-bundle-tinymist-2889eea4
- blocked-by:rh-lsp-page-as-a-how-to-bb2a422d
closed: true
closed-at: 2026-12-26T16:23:11+01:00
---
# Docs stop saying `rheo lsp` needs tinymist installed

Touches: crates/cli/src/lib.rs, editors/nvim/README.md, skills/rheo-author/SKILL.md, site/pages/lsp.typ, site/pages/cli.typ, changelog.md, docs/new-releases.md

## Goal

Once rheo's release builds bundle tinymist (birds "bundled tinymist" and "release zips bundle tinymist"),
every user-facing sentence that says tinymist must be on PATH says instead: the release binaries (and
`cargo binstall rheo`) carry their own tinymist; a `cargo install` build and the nix devShell use tinymist
from PATH; `RHEO_TINYMIST=<path>` picks another one. Load the `lachlanify` skill before writing any of this
prose, and match each file's own voice.

## Facts

- Find every site: `rg -n 'tinymist' crates/cli/src/lib.rs editors skills site/pages changelog.md README.md`.
  Known at filing: the clap `.about("Run the rheo language server (proxies tinymist) on stdio")` in
  `crates/cli/src/lib.rs`; `editors/nvim/README.md` line 4 ("`rheo` and `tinymist` must both be on `PATH`");
  `skills/rheo-author/SKILL.md` (~line 27, "which must be on `PATH`"); `site/pages/lsp.typ` (rewritten as a how-to since filing; the "has to be on your `PATH`"
  sentence is near line 13); `site/pages/cli.typ`'s `rheo lsp` paragraph.
- The resolution order (read it in the landed `crates/cli/src/lsp/tinymist.rs`): `RHEO_TINYMIST`, then the
  bundled copy, then PATH. Bundled beats an editor's own tinymist on PATH.
- `CLAUDE.md`: the rheo-author skill changes in the same commit as the behaviour it documents; this bird
  lands right after the behaviour birds, before the next release.
- The site documents the RELEASED rheo. Change `site/` only if the next release will include the bundle (it
  will if this bird is flown before that release is tagged); otherwise stop and report.

## Also (added 2026-12-26)

`docs/new-releases.md`, section "After the release": add a manual check. On a non-NixOS host with no tinymist on PATH, unzip one release zip and confirm `rheo lsp` starts and serves completions. The release workflow now bundles tinymist via `.github/scripts/tinymist.sh` with `--features rheo/bundled-tinymist`.

## Steps

1. Update each site above. Keep the clap `about` to one line.
2. `changelog.md` (has no Unreleased heading as of 2026-12-26): under a `# Unreleased — user-visible changes` heading at the top (create it if the top
   heading is a released version), add a `##` entry: release builds of rheo now carry tinymist, so `rheo lsp`
   needs nothing else installed; `RHEO_TINYMIST` selects another.
3. Build the site (`cargo run -q --manifest-path ../Cargo.toml -- compile .` from `site/`) clean.

## VERIFY

1. `rg -n 'tinymist.*PATH|PATH.*tinymist' editors skills site/pages crates/cli/src/lib.rs` shows only
   sentences describing the `cargo install`/devShell fallback.
2. `cargo clippy -- -D warnings` passes; site builds clean.

## Also (found while landing 739)

- Document the `RHEO_TINYMIST` override (a path to another tinymist, for debugging) where the resolution order is described, and use the landed not-found wording from `crates/cli/src/lsp/tinymist.rs` (`rg -n 'fn not_found' crates/cli/src/lsp/tinymist.rs`) wherever a page quotes the old "not found on PATH" error.
