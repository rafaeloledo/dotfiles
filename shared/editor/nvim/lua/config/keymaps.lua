-- Keymaps are automatically loaded on the VeryLazy event
-- Default keymaps: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/keymaps.lua

local map = vim.keymap.set

-- Yank entire file
map("n", "<C-a>", "ggVGy", { desc = "Yank entire file" })

-- Increment/decrement numbers (normal '-' opens Oil)
map({ "n", "v", "x" }, "+", "<C-x>", { desc = "Decrement number" })
map({ "v", "x" }, "-", "<C-a>", { desc = "Increment number" })

-- Paste from system clipboard in insert mode
map("i", "<C-v>", "<C-r>+", { desc = "Paste from clipboard" })

-- Keep cursor centered when scrolling and searching
map("n", "<C-d>", "<C-d>zz", { desc = "Scroll down centered" })
map("n", "<C-u>", "<C-u>zz", { desc = "Scroll up centered" })
map("n", "n", "nzzzv", { desc = "Next search result centered" })
map("n", "N", "Nzzzv", { desc = "Prev search result centered" })

-- Quickfix navigation
map("n", "<M-j>", "<cmd>cnext<cr>", { desc = "Next quickfix item" })
map("n", "<M-k>", "<cmd>cprevious<cr>", { desc = "Previous quickfix item" })

-- Exit terminal mode
map("t", "<M-q>", "<C-\\><C-n>", { desc = "Exit terminal mode" })
