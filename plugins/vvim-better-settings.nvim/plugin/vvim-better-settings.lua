-- SPDX-License-Identifier: GPL-3.0-or-later
if vim.g.loaded_vvim_better_settings then return end
vim.g.loaded_vvim_better_settings = true

-- Only the saved file runs at startup; the option list and the page load on first use.
if vim.uv.fs_stat(vim.fs.joinpath(vim.fn.stdpath("config"), "lua", "vvim-better-settings", "saved.lua")) then
  require("vvim-better-settings").load()
end
vim.api.nvim_create_user_command("VvimBetterSettings", function() require("vvim-better-settings").open() end, { desc = "Neovim's settings as a page" })
