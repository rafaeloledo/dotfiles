-- Autocmds are automatically loaded on the VeryLazy event
-- Default autocmds: https://github.com/LazyVim/LazyVim/blob/main/lua/lazyvim/config/autocmds.lua

local esc = vim.api.nvim_replace_termcodes("<Esc>", true, true, true)
local cr = vim.api.nvim_replace_termcodes("<CR>", true, true, true)

local function log_macro(body)
  return "yo" .. cr .. body
end

local js_log = log_macro("console.log('" .. esc .. "pa: ', " .. esc .. "p)")
local sh_log = log_macro('echo "' .. esc .. "pa: $" .. esc .. 'p"')
local cs_log = log_macro('Console.WriteLine("' .. esc .. 'pa: " + ' .. esc .. "p);")

-- Register @l logs the yanked expression for the current buffer's filetype
local log_macros = {
  javascript = js_log,
  typescript = js_log,
  javascriptreact = js_log,
  typescriptreact = js_log,
  python = log_macro("print('" .. esc .. "pa: ', " .. esc .. "p)"),
  lua = log_macro("print('" .. esc .. "pa: ', vim.inspect(" .. esc .. "p))"),
  go = log_macro('fmt.Println("' .. esc .. 'pa: ", ' .. esc .. "p)"),
  ruby = log_macro("puts '" .. esc .. "pa:'; p " .. esc .. "p"),
  php = log_macro("var_dump(" .. esc .. "p)"),
  java = log_macro('System.out.println("' .. esc .. 'pa: " + ' .. esc .. "p)"),
  rust = log_macro('println!("{}: {:?}", "' .. esc .. 'pa", ' .. esc .. "p)"),
  sh = sh_log,
  bash = sh_log,
  cpp = log_macro('std::cout << "' .. esc .. 'pa: " << ' .. esc .. "p << std::endl;"),
  cs = cs_log,
  csharp = cs_log,
  zig = log_macro('std.debug.print("{}: {}\\n", .{"' .. esc .. 'pa", ' .. esc .. "p})"),
}

vim.api.nvim_create_autocmd({ "FileType", "BufEnter" }, {
  group = vim.api.nvim_create_augroup("user_log_macro", { clear = true }),
  callback = function(ev)
    local macro = log_macros[vim.bo[ev.buf].filetype]
    if macro then
      vim.fn.setreg("l", macro)
    end
  end,
})
