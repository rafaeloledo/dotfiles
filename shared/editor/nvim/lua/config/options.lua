-- Options are automatically loaded before lazy.nvim startup
-- Default options: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/options.lua

vim.g.autoformat = false -- format manually via <leader>cf (toggle with <leader>uf)

local opt = vim.opt
opt.relativenumber = false
opt.scrolloff = 10
opt.list = false
opt.breakindent = true
opt.laststatus = 2
opt.conceallevel = 0 -- show raw markdown/markup instead of concealing delimiters
opt.swapfile = false
opt.backup = false
opt.writebackup = false
opt.fileformat = "unix"
opt.fileformats = { "unix", "dos", "mac" }

-- Defer clipboard setup so Windows clipboard provider probing doesn't block startup
vim.schedule(function()
  opt.clipboard = "unnamed,unnamedplus"
end)

if vim.g.neovide then
  opt.cursorline = false
  vim.g.neovide_hide_mouse_when_typing = true
  vim.g.neovide_opacity = 0.9
  vim.g.neovide_normal_opacity = 0.8
  vim.g.neovide_floating_blur_amount_x = 10
  vim.g.neovide_floating_blur_amount_y = 10
  vim.g.neovide_refresh_rate = 144
  vim.g.neovide_cursor_animation_length = 0
  vim.g.neovide_window_blurred = false
  vim.g.neovide_scroll_animation_length = 0
  opt.guifont = "Hack Nerd Font:h14"
end
