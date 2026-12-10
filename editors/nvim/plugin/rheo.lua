if vim.g.loaded_rheo_nvim then
  return
end
vim.g.loaded_rheo_nvim = true

if not (vim.lsp and vim.lsp.config and vim.lsp.enable) then
  return
end

vim.lsp.config('rheo', {
  cmd = { 'rheo', 'lsp' },
  filetypes = { 'typst' },
  root_markers = { 'rheo.toml' },
})
-- Enabling is lazy: nothing is spawned unless `rheo` is executable.
if vim.fn.executable('rheo') == 1 then
  vim.lsp.enable('rheo')
end
