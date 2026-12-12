#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "lsp")

= LSP

#link("https://github.com/Myriad-Dreamin/tinymist")[tinymist], Typst's usual language server, reads each file as its own document.
Open a Rheo vertebra with it and you get a page of errors over code that compiles perfectly well, because tinymist has never heard of the #link(<rheo-context>)[`rheo-context()`] binding Rheo prepends, the names a #link(<spines>)[`[spine] prelude`] puts in scope, or the #link(<relative-linking>)[handles] that cross-page links point to.
`rheo lsp` is a language server that reads each page the way a Rheo build does.

It does this by running `tinymist lsp` as a child process and sitting between it and your editor.
tinymist is handed each open page with Rheo's context written in, and every position it answers with is moved back onto the lines you actually typed.
`tinymist` therefore has to be on your `PATH` alongside `rheo`, and your editor should attach `rheo lsp` to Typst files in place of tinymist: with both attached you get two sets of answers, one of them wrong.

`rheo lsp` finds a project by looking upward from a file for a `rheo.toml` (an empty one will do).
The process your editor starts serves every project in its workspace, starting a server for each project the first time one of its files is opened; a Typst file outside any project gets plain tinymist.
`rheo lsp root <file>` prints the root a file belongs to, or exits with an error if it has none.

== What Rheo adds

When you open or save a file, `rheo lsp` checks the whole project as a build would, and an error on another page, in the prelude, or in #link(<marrow>)[marrow] shows up against the file it is in.
A cross-page `#link(<chapters:intro>)` or `@chapters:intro` loses tinymist's "label does not exist" error, since the label exists in the project even if not in the page tinymist compiled; a label that exists nowhere keeps it.
Completion after `@` or inside `#link(<` offers every label in the project, handles included, and go-to-definition, hover, find-references and workspace symbols work across pages.
A page sees the bindings its prelude defines, and the prelude file itself opens with Rheo's context rather than a wall of unknown variables.
Hovering over `rheo-context()`, `rheo-metadata`, `rheo-index()` or `target()` shows what it is.

== Where it falls short

Every page is checked as HTML, so `target()` returns `"html"` in the editor and an `if target() == "epub"` branch gets no live diagnostics.
Label completion, go-to-definition and Rheo's own diagnostics come from the last project compile that succeeded, and until a project has compiled once in the session there are none.

`rheo lsp` can pass tinymist only string inputs, and so `sys.inputs.rheo-context` is absent in the editor.
Code that detects a Rheo build should test for `"rheo-version" in sys.inputs`, which is present in every compile (see #link(<rheo-context>)[`rheo-context`]).

== Neovim

Rheo ships a small #link("https://tangled.org/fcl.ohrg.org/rheo/tree/main/editors/nvim")[Neovim plugin] (for Neovim 0.11 or later) that starts `rheo lsp` for Typst buffers in a Rheo project.
Load it from a checkout of the Rheo repository:

```lua
vim.opt.runtimepath:append('/path/to/rheo/editors/nvim')
```

or give your plugin manager a `dir = '/path/to/rheo/editors/nvim'` spec.
The plugin starts the server only when `rheo` is executable and a `rheo.toml` sits at or above the buffer.
It doesn't detach tinymist, which you will have to keep off those buffers in whichever part of your configuration attaches it.

== Other editors

Any editor that can run a language server over stdio can run `rheo lsp`.
Register a server whose command is `rheo lsp`, attach it to Typst files in place of tinymist, and use `rheo.toml` as the root marker (or call `rheo lsp root <file>` where the editor wants a command).

== Alongside `rheo watch`

With `rheo watch` also running, every save compiles the project twice, once for the watch and once for the language server.
Pass `--lsp` to the watch to avoid this:

```bash
rheo watch my_project --lsp
```

The watch then writes its check results, along with a heartbeat, where `rheo lsp` can find them.
While the heartbeat lasts, the language server runs no checks of its own and takes its diagnostics and labels from the watch.
The watch compiles what is on disk, which means Rheo's diagnostics follow saved files only, while tinymist's per-page diagnostics still follow the buffer you are typing in.
When the watch stops, `rheo lsp` goes back to checking on the next open or save.
