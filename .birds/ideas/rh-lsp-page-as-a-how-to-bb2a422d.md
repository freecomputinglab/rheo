---
id: rh-lsp-page-as-a-how-to-bb2a422d
short-id: bb2
title: LSP page as a how-to
created-at: 2026-12-12T12:57:38+01:00
priority: 3
labels:
- docs-lsp-howto
deps:
- blocked-by:rh-rheo-probe-for-vs-code-tinymist-f41c2952
closed: true
closed-at: 2026-12-12T13:00:04+01:00
---
## Problem

The documentation site's LSP page, `site/pages/lsp.typ`, reads as an explanation of how `rheo lsp` works, with a list of features and shortcomings, and the editor setup is buried at the bottom. It only covers Neovim. The operator wants it rewritten as a **how-to**: start with the command, then give one section per editor.

## Solution

Replace the whole body of `site/pages/lsp.typ` (everything after its first two lines) with the text below, which has been drafted and researched already. Keep the first two lines exactly as they are:

```
#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "lsp")
```

Locate the file: `rg -n 'sidebar-site.with\(current: "lsp"\)' site` (one hit, `site/pages/lsp.typ`).

### Researched facts behind the editor sections (do not re-research; do not change the snippets)

- `rheo lsp` sends a Typst file outside any rheo project to plain tinymist. So every editor can simply replace tinymist with `rheo lsp` everywhere, and every section below does exactly that.
- **VS Code**: the Tinymist extension launches `<tinymist.serverPath> lsp`, and first checks the binary by running `<serverPath> probe`, which must exit 0. Bird `rh-rheo-probe-for-vs-code-tinymist-f41c2952` adds a hidden `rheo probe` command for this, and this bird depends on it. Before writing the VS Code section, confirm it landed: `cargo run -q -- probe; echo $?` must print `0`. If it does not, leave the VS Code section out and say so in your report.
- **Zed**: settings can override any language server's binary as `lsp.<server>.binary.{path, arguments}`. The Typst extension's server is named `tinymist`. Zed does not reliably resolve a bare command name, so the snippet uses an absolute path.
- **Helix**: `languages.toml` declares a server under `[language-server.<name>]` and assigns it with `language-servers = [...]` in a `[[language]]` table named `typst`.
- **Emacs**: Eglot reads `eglot-server-programs`, an alist of `(MODES . (PROGRAM ARGS...))`.
- **Neovim**: the repo ships `editors/nvim`. The plugin does not detach tinymist (true as of filing; see `editors/nvim/README.md`).

### New page body (write it verbatim after the two kept lines, then a blank line)

````typst
= LSP

`rheo lsp` is a language server for Typst files in a Rheo project.
It reads each page the way a build does, so your editor knows about #link(<rheo-context>)[`rheo-context()`], the names a #link(<spines>)[`[spine] prelude`] defines, and the #link(<relative-linking>)[handles] cross-page links point to, all of which tinymist on its own reports as errors.

```bash
rheo lsp
```

It talks over stdio and runs tinymist underneath, so `tinymist` has to be on your `PATH` alongside `rheo`.
It finds a project by looking upward from a file for a `rheo.toml` (an empty one will do), and hands a Typst file outside any project to plain tinymist, so you can use it in place of tinymist everywhere.
Attach it _instead of_ tinymist, not as well: with both attached you get two sets of answers, one of them wrong.

== Neovim

Rheo ships a small #link("https://tangled.org/fcl.ohrg.org/rheo/tree/main/editors/nvim")[Neovim plugin] (Neovim 0.11 or later) that starts `rheo lsp` for Typst buffers in a Rheo project.
Load it from a checkout of the Rheo repository:

```lua
vim.opt.runtimepath:append('/path/to/rheo/editors/nvim')
```

or give your plugin manager a `dir = '/path/to/rheo/editors/nvim'` spec.
The plugin doesn't detach tinymist, so keep tinymist off Typst buffers wherever your configuration attaches it.

== VS Code

Install the Tinymist extension and point it at `rheo` in your `settings.json`:

```json
{
  "tinymist.serverPath": "/absolute/path/to/rheo"
}
```

The extension then starts `rheo lsp` where it would have started tinymist. Use the path `which rheo` prints.

== Zed

With the Typst extension installed, replace its tinymist in your `settings.json`:

```json
{
  "lsp": {
    "tinymist": {
      "binary": {
        "path": "/absolute/path/to/rheo",
        "arguments": ["lsp"]
      }
    }
  }
}
```

== Helix

In `languages.toml`:

```toml
[language-server.rheo]
command = "rheo"
args = ["lsp"]

[[language]]
name = "typst"
language-servers = ["rheo"]
```

== Emacs

With Eglot:

```lisp
(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs
               '((typst-ts-mode typst-mode) . ("rheo" "lsp"))))
```

== Other editors

Any editor that runs a language server over stdio can run `rheo lsp`: register a server whose command is `rheo lsp` for Typst files, in place of tinymist.
Use `rheo.toml` as the root marker, or, where the editor wants a command, `rheo lsp root <file>`, which prints the project root a file belongs to and exits with an error if it has none.

== With `rheo watch`

If `rheo watch` is running too, every save compiles the project twice.
Pass `--lsp` to the watch and the language server takes its checks from the watch instead of running its own:

```bash
rheo watch my_project --lsp
```

Rheo's diagnostics then follow saved files, while tinymist's still follow the buffer you are typing in.
When the watch stops, `rheo lsp` goes back to checking on its own.

== Limitations

Every page is checked as HTML, so `target()` returns `"html"` in the editor and an `if target() == "epub"` branch gets no live diagnostics.

Cross-page labels and Rheo's own diagnostics come from the last project compile that succeeded, so there are none until the project has compiled once in the session.

`sys.inputs.rheo-context` is absent in the editor. Code that detects a Rheo build should test for `"rheo-version" in sys.inputs`, which is present everywhere (see #link(<rheo-context>)[`rheo-context`]).
````

(The outer four-backtick fence above is only this bird's quoting. The file gets the content between the fences, with its inner three-backtick raw blocks.)

## Steps

1. Confirm the probe dependency as described under VS Code above.
2. Overwrite `site/pages/lsp.typ` with the two kept lines, a blank line, and the new body. If the probe check failed, omit the `== VS Code` section and its snippet.
3. Check that the labels the page links to exist. Each of these must print at least one hit (they are page labels the site already uses):
   `rg -n 'link\(<rheo-context>\)|link\(<spines>\)|link\(<relative-linking>\)' site/pages`
   They are used by the old page too, so they should resolve. If the build (VERIFY) reports an unknown label, report it rather than inventing a new one.
4. Leave `site/pages/cli.typ` alone. Its `rheo lsp` section already says "See LSP for setting one up", which stays true.

## Non-goals

- Do NOT edit `editors/nvim/` or any Rust code.
- Do NOT add a section for any editor not listed above.
- Do NOT reintroduce a "What Rheo adds" feature list, or a description of the proxy, router or per-project child processes. Leaving those out is the point of the rewrite.
- Do NOT change the snippets' contents. They were checked against each editor's documentation and tinymist's source.
- Do NOT touch `site/rheo.toml` or the sidebar entry in `site/pages/index.typ`. The page keeps its id `lsp` and its title "LSP".

## Verify

```bash
cargo run -q -- compile site --html          # succeeds, with no error mentioning lsp.typ
rg -c '^== ' site/pages/lsp.typ               # 8 headings (7 if VS Code was omitted)
rg -n 'tinymist.serverPath|language-servers = \["rheo"\]|eglot-server-programs|"arguments": \["lsp"\]' site/pages/lsp.typ   # one hit each (no serverPath hit if VS Code was omitted)
rg -n 'What Rheo adds|Where it falls short' site/pages/lsp.typ   # no output
```

Then open `site/build/html/lsp.html` (or wherever the compile reports writing it) in `chromium` and check that the code blocks render and the three internal links go to real pages.

Touches: site/pages/lsp.typ