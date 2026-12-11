---
id: rh-rheo-ohrg-org-document-rheo-lsp-314ffa11
short-id: '31'
title: 'rheo.ohrg.org: document rheo lsp'
created-at: 2026-12-11T11:28:17+01:00
priority: 4
labels:
- docs-0-7-0-lsp
deps: []
closed: true
closed-at: 2026-12-11T11:41:22+01:00
---
## Operator decisions

- 2026-12-11: rheo 0.7.0 ships with the CURRENT hand-written site in `site/` updated for it. The bower book
  ("Rebuild rheo.ohrg.org as a bower book") comes after the release and ports whatever `site/` says then.
  This reverses the 2026-12-10 "do not update the old site" decision.
- Load the `lachlanify` skill before writing any prose a reader of the site will see, and write in its
  documentation register. Match the voice of the page you are editing.
- Facts must hold for rheo 0.7.0, which is `main` as it stands (check against the working tree, not the
  0.6.4 tag). `changelog.md`'s `# Unreleased` section is what 0.7.0 adds.
- Build the site with the rheo from this repo, from `site/`:
  `cargo run -q --manifest-path ../Cargo.toml -- compile .` must build clean (see `site/CLAUDE.md`; never
  run `site/build.sh`).

# Documents `rheo lsp` on rheo.ohrg.org

Touches: site/pages/lsp.typ, site/pages/index.typ, site/pages/getting-started.typ

## Goal

rheo 0.7.0 adds a language server, `rheo lsp`, and `rheo watch --lsp`. The site says nothing about either
(`rg -n -i 'lsp|tinymist' site/` finds nothing). After this bird, a reader can learn from the site what
`rheo lsp` is, what they need installed, and how to attach it in Neovim and in another editor.

## Facts (verified 2026-12-11 on main)

- `rheo lsp --help`: "Run the rheo language server (proxies tinymist) on stdio"; subcommand
  `rheo lsp root <path>` prints the rheo project root containing a path. Flags: `-q`, `-v`.
- In 0.7.0, `rheo lsp` starts `tinymist lsp` as a child process, so **`tinymist` must be on `PATH`**
  (bird "tinymist in-process" removes that requirement later; it is not in 0.7.0, so do not promise it).
  The editor attaches `rheo lsp` *instead of* tinymist; attaching both to the same buffers is wrong.
- The editor-side process is a router: it starts one child `rheo lsp` per project. A project is found by
  looking upward for a `rheo.toml` (an empty one is enough).
- `rheo watch --lsp` also writes check results for a running `rheo lsp` to follow (CLAUDE.md: "feed a running
  `rheo lsp` (check results + heartbeat)"). Read `crates/cli/src/lsp/` and `crates/cli/src/lib.rs`
  (`rg -n 'lsp' crates/cli/src/lib.rs`) to state precisely what the reader gains by running both.
- Neovim: `editors/nvim/README.md` (Neovim 0.11+; load by `runtimepath:append` or a plugin-manager `dir =`
  spec). Link it on Tangled: `https://tangled.org/fcl.ohrg.org/rheo/tree/main/editors/nvim`.
- What rheo adds over plain tinymist: read `docs/lsp/rheo-native-features.md` and `docs/lsp/architecture.md`
  and describe only what ships on main (e.g. cross-page labels/definition, rheo's own diagnostics,
  `sys.inputs.rheo-version`). Several `lsp ...` birds in the tracker are parked and NOT shipped: do not
  describe their features. When unsure whether a feature ships, check for its code, not the doc.
- `sys.inputs.rheo-version`: every world, `rheo lsp`'s included, carries it; detect a rheo build with
  `"rheo-version" in sys.inputs`, not `"rheo-context"` (changelog `# Unreleased`, first entry). The
  `rheo-context` page's own treatment of this belongs to the sibling bird "rheo.ohrg.org: 0.7.0 facts";
  here, mention it only where an LSP user needs it, and link `#link(<rheo-context>)`.

## Steps

1. Create `site/pages/lsp.typ` with the two-line header from `site/CLAUDE.md` (`current: "lsp"`), a
   `= Editor support` (or similar) heading, then sections: what it is and what it needs installed; Neovim;
   other editors (the generic recipe: run `rheo lsp` over stdio for Typst files in place of tinymist, root
   from `rheo lsp root`); `rheo watch --lsp`.
2. Add `(id: "lsp", title: "Editor support", url: "./lsp.html")` to `site-nav` in `site/pages/index.typ`,
   in the "Basics" group after "Initializing a project".
3. In `site/pages/getting-started.typ`, add one sentence pointing to the new page where it fits (near
   installation or watching).

## Not this bird

- No changes to the LSP code, `editors/`, or the rheo-author skill.
- No CLI reference page (separate bird "Add a CLI reference page").

## VERIFY

1. Site builds clean (see above); `site/build/html/lsp.html` exists and is linked from the sidebar.
2. `rg -n 'tinymist' site/pages/lsp.typ` shows the PATH requirement stated.