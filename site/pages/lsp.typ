#import "index.typ": sidebar-site
#show: sidebar-site.with(current: "lsp")

= Editor support

Open a Rheo vertebra in an editor running #link("https://github.com/Myriad-Dreamin/tinymist")[tinymist], Typst's usual language server, and you will see a page of errors over code that compiles perfectly well.
tinymist reads each file as its own document, so it knows nothing of the #link(<rheo-context>)[`rheo-context()`] binding Rheo prepends, the names a #link(<spines>)[`[spine] prelude`] puts in scope, or the #link(<relative-linking>)[handles] of the other pages a link points to.
`rheo lsp` is a language server that sees each page the way a Rheo build does.

= What it is, and what it needs

`rheo lsp` speaks the Language Server Protocol over stdio, and does so by running `tinymist lsp` as a child process and standing between it and the editor.
It hands tinymist each open page with Rheo's context written into it, and moves every position tinymist answers with back onto the lines you actually typed.
So *`tinymist` must be on your `PATH`* alongside `rheo`, and your editor attaches `rheo lsp` _in place of_ tinymist for Typst files.
Attaching both to the same buffers gives you two sets of answers, one of which is wrong.

Rheo finds a project by looking upward from a file for a `rheo.toml` (an empty one is enough).
The process the editor starts serves every project under its workspace, starting one `rheo lsp` per project the first time a file in it is opened; a Typst file outside any project gets plain tinymist.
To see which root a file belongs to, ask:

```bash
rheo lsp root content/chapters/intro.typ
```

This prints the project root, or exits with an error when there is none.

On top of everything tinymist already answers, `rheo lsp` adds:

- *Rheo's own diagnostics.* When you open or save a file, Rheo checks the whole project as a build would, so an error on another page, in the prelude, or in #link(<marrow>)[marrow] shows up against the file it is in.
- *No false missing-label errors.* A cross-page `#link(<chapters:intro>)` or `@chapters:intro` no longer carries tinymist's "label does not exist" error, since the label exists in the project, just not in the page tinymist compiled. A label that exists nowhere keeps its error.
- *Labels across the project.* Completion after `@` or inside `#link(<` offers every label the project compiles, handles included; go-to-definition and hover jump to where a label is written, in whichever page; find-references lists every use of it; and workspace symbols search all of them.
- *The prelude in place.* A page sees the bindings its `[spine] prelude` defines, and the prelude file itself opens with Rheo's context rather than a wall of unknown variables.
- *Hover on Rheo's own bindings*, so `rheo-context()`, `rheo-metadata`, `rheo-index()` and `target()` explain themselves.

Every page is checked as HTML, so `target()` returns `"html"` in the editor and an `if target() == "epub"` branch gets no live diagnostics.
Label completion, definition, and Rheo's own diagnostics come from the last project compile that succeeded, so a project that has not yet compiled in the session has none of them.

Code that detects a Rheo build should test `"rheo-version" in sys.inputs`, not `"rheo-context" in sys.inputs`.
`rheo lsp` can pass tinymist only string inputs, so `sys.inputs.rheo-context` is absent in the editor while `rheo-version` is present in every compile; see #link(<rheo-context>)[`rheo-context`].

= Neovim

Rheo ships a small #link("https://tangled.org/fcl.ohrg.org/rheo/tree/main/editors/nvim")[Neovim plugin] (Neovim 0.11 or later) that starts `rheo lsp` for Typst buffers in a Rheo project.
Load it from a checkout of the Rheo repository:

```lua
vim.opt.runtimepath:append('/path/to/rheo/editors/nvim')
```

or with a plugin manager, as a `dir = '/path/to/rheo/editors/nvim'` spec.
The plugin does nothing if `rheo` is not executable, and it starts the server only where a `rheo.toml` sits at or above the buffer.
Remove tinymist from those buffers yourself, as whichever configuration attaches it does not know about Rheo.

= Other editors

Any editor that can run a language server over stdio can run `rheo lsp`.
Register a server whose command is `rheo lsp`, attach it to Typst files in place of tinymist, and use `rheo.toml` as the root marker (or call `rheo lsp root <file>` where the editor wants a command).
In #link("https://helix-editor.com/")[Helix], for instance, that is a few lines of `languages.toml`:

```toml
[language-server.rheo]
command = "rheo"
args = ["lsp"]

[[language]]
name = "typst"
language-servers = ["rheo"]
roots = ["rheo.toml"]
```

= Running it beside `rheo watch`

`rheo lsp` runs its own project check on every open and save, which means a project you are also watching gets compiled twice.
Pass `--lsp` to `watch` to stop that:

```bash
rheo watch my_project --lsp
```

The watch then also writes its check results where a running `rheo lsp` can find them, and keeps a heartbeat beside them.
While that heartbeat lasts, the language server runs no checks of its own and takes the watch's diagnostics and labels instead.
The watch compiles what is on disk, so Rheo's diagnostics then follow saved files only, while tinymist's per-page diagnostics still follow the buffer you are typing in.
When the watch stops, the language server goes back to checking on the next open or save.
