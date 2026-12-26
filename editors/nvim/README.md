# rheo for Neovim

A plugin directory (Neovim 0.11+) that starts `rheo lsp` for Typst buffers.
`rheo` must be on `PATH`; without it the plugin does nothing.
`rheo lsp` runs tinymist itself (release builds carry their own), so this plugin replaces attaching tinymist to
Typst buffers in rheo projects. Do not also attach tinymist to the same buffers.
The server starts only in a project with a `rheo.toml` (an empty one is enough);
it is looked up from the buffer's directory upward.

## Loading

```lua
vim.opt.runtimepath:append('/path/to/rheo/editors/nvim')
```

or, with a plugin manager, a `dir = '/path/to/rheo/editors/nvim'` spec.
