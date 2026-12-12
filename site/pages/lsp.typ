#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "lsp")

= LSP

`rheo lsp` is a language server for Typst files in a Rheo project.
It reads each page the way a build does, so your editor knows about #link(<rheo-context>)[`rheo-context()`], the names a #link(<spines>)[`[spine] prelude`] defines, and the #link(<relative-linking>)[handles] cross-page links point to, all of which #link("https://github.com/Myriad-Dreamin/tinymist")[tinymist] on its own reports as errors.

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

- Every page is checked as HTML, so `target()` returns `"html"` in the editor and an `if target() == "epub"` branch gets no live diagnostics.
- Cross-page labels and Rheo's own diagnostics come from the last project compile that succeeded, so there are none until the project has compiled once in the session.
- `sys.inputs.rheo-context` is absent in the editor. Code that detects a Rheo build should test for `"rheo-version" in sys.inputs`, which is present everywhere (see #link(<rheo-context>)[`rheo-context`]).
