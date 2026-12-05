return {
  -- Picker shortcuts & excludes (inherits Telescope muscle memory on Snacks)
  {
    "folke/snacks.nvim",
    keys = {
      { ";f", function() Snacks.picker.files() end, desc = "Find Files" },
      { ";r", function() Snacks.picker.grep() end, desc = "Grep" },
      { "<leader>r", function() Snacks.picker.grep() end, desc = "Grep" },
      { "<leader>/", function() Snacks.picker.lines() end, desc = "Buffer Lines" },
      { ";;", function() Snacks.picker.resume() end, desc = "Resume Picker" },
    },
    opts = {
      scroll = { enabled = false },
      picker = {
        sources = {
          files = {
            exclude = { "*.png", "*.jpg", "*.jpeg", "*.svg", "*.gif", "*.ttf", "*lock.json", "*.lock" },
          },
        },
      },
    },
  },

  -- mini.files: <C-p> shortcut + custom git status signs (preview is on by default in LazyVim extra)
  {
    "nvim-mini/mini.files",
    keys = {
      { "<C-p>", function() require("mini.files").open() end, desc = "Open mini.files" },
    },
    init = function()
      require("lib.mini-files-git").setup()
    end,
  },

  -- Buffer-style directory editing on '-'
  {
    "stevearc/oil.nvim",
    cmd = "Oil",
    keys = {
      { "-", "<cmd>Oil<cr>", desc = "Open parent directory (Oil)" },
    },
    opts = {
      preview_win = {
        preview_method = "load",
        win_options = { wrap = true },
      },
    },
  },

  -- Extra tools kept from vanilla setup
  { "nvim-mini/mini.align", event = "VeryLazy", opts = {} },
  {
    "tpope/vim-fugitive",
    cmd = { "Git", "G", "Gdiffsplit", "Gread", "Gwrite", "Gblame", "Glog", "GBrowse" },
  },

  -- Dadbod UI keymaps & layout (plugin + completion come from lang.sql extra)
  {
    "kristijanhusak/vim-dadbod-ui",
    cmd = { "DBUI", "DBUIToggle", "DBUIAddConnection", "DBUIFindBuffer", "DBUIRenameBuffer", "DBUILastQueryInfo" },
    keys = {
      { "<leader>db", "<cmd>DBUIToggle<cr>", desc = "Toggle Dadbod UI" },
      { "<leader>du", "<cmd>DBUIToggle<cr>", desc = "Toggle Dadbod UI" },
      { "<leader>df", "<cmd>DBUIFindBuffer<cr>", desc = "Dadbod Find Buffer" },
      { "<leader>dr", "<cmd>DBUIRenameBuffer<cr>", desc = "Dadbod Rename Buffer" },
      { "<leader>dl", "<cmd>DBUILastQueryInfo<cr>", desc = "Dadbod Last Query Info" },
    },
    init = function()
      local data_path = vim.fn.stdpath("data")
      vim.g.db_ui_auto_execute_table_helpers = 1
      vim.g.db_ui_save_location = data_path .. "/db_ui"
      vim.g.db_ui_tmp_query_location = data_path .. "/db_ui/tmp"
      vim.g.db_ui_show_database_icon = 1
      vim.g.db_ui_use_nerd_fonts = 1
      vim.g.db_ui_force_echo_notifications = 1
      vim.g.db_ui_win_position = "left"
      vim.g.db_ui_winwidth = 35
      vim.g.db_ui_execute_on_save = false
    end,
  },

  -- Extra formatters & treesitter parsers not covered by enabled extras
  {
    "stevearc/conform.nvim",
    opts = {
      formatters_by_ft = {
        python = { "isort", "black" },
        rust = { "rustfmt", lsp_format = "fallback" },
      },
    },
  },
  {
    "nvim-treesitter/nvim-treesitter",
    opts = {
      ensure_installed = { "nix" },
    },
  },
}
