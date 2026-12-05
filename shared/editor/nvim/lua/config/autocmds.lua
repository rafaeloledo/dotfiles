-- Autocmds are automatically loaded on the VeryLazy event
-- Default autocmds: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/autocmds.lua

local esc = vim.api.nvim_replace_termcodes("<Esc>", true, true, true)
local cr = vim.api.nvim_replace_termcodes("<CR>", true, true, true)

-- Register @l logs the yanked expression for the current filetype
local log_macros = {
  javascript = "yo" .. cr .. "console.log('" .. esc .. "pa: ', " .. esc .. "p)",
  typescript = "yo" .. cr .. "console.log('" .. esc .. "pa: ', " .. esc .. "p)",
  javascriptreact = "yo" .. cr .. "console.log('" .. esc .. "pa: ', " .. esc .. "p)",
  typescriptreact = "yo" .. cr .. "console.log('" .. esc .. "pa: ', " .. esc .. "p)",
  python = "yo" .. cr .. "print('" .. esc .. "pa: ', " .. esc .. "p)",
  lua = "yo" .. cr .. "print('" .. esc .. "pa: ', vim.inspect(" .. esc .. "p))",
  go = "yo" .. cr .. "fmt.Println('" .. esc .. "pa: ', " .. esc .. "p)",
  ruby = "yo" .. cr .. "puts '" .. esc .. "pa:'; p " .. esc .. "p",
  php = "yo" .. cr .. "var_dump(" .. esc .. "p)",
  java = "yo" .. cr .. 'System.out.println("' .. esc .. 'pa: " + ' .. esc .. "p)",
  rust = "yo" .. cr .. 'println!("{}: {:?}", "' .. esc .. 'pa", ' .. esc .. "p)",
  sh = "yo" .. cr .. 'echo "' .. esc .. "pa: $" .. esc .. 'p"',
  bash = "yo" .. cr .. 'echo "' .. esc .. "pa: $" .. esc .. 'p"',
  cpp = "yo" .. cr .. 'std::cout << "' .. esc .. 'pa: " << ' .. esc .. "p << std::endl;",
  cs = "yo" .. cr .. 'Console.WriteLine("' .. esc .. 'pa: " + ' .. esc .. "p);",
  csharp = "yo" .. cr .. 'Console.WriteLine("' .. esc .. 'pa: " + ' .. esc .. "p);",
  zig = "yo" .. cr .. 'std.debug.print("{}: {}\\n", .{"' .. esc .. 'pa", ' .. esc .. "p})",
}

vim.api.nvim_create_autocmd("FileType", {
  group = vim.api.nvim_create_augroup("user_log_macro", { clear = true }),
  pattern = vim.tbl_keys(log_macros),
  callback = function(ev)
    vim.fn.setreg("l", log_macros[ev.match])
  end,
})
