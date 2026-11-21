local ok, err = pcall(function()
local d = require("vvim-better-settings")
assert(vim.o.number == true and vim.o.tabstop == 4 and vim.o.signcolumn == "auto", "loaded")
assert(d.changed("number") and not d.changed("signcolumn"))
assert(vim.fn.maparg("<F2>", "n") == "\\w" and vim.fn.maparg("<leader>w", "n") ~= "")
local ours = 0; for _, k in ipairs(d.keymaps()) do if k.ours then ours = ours + 1 end end
assert(ours == 2, ours)
print("reload ok")
print("PASS") end) if not ok then print(err) end vim.cmd("qa!")
