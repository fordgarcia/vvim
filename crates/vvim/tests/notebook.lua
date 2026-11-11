-- Runs runtime/notebook.lua in a bare Neovim: read → write keeps every cell, `:w copy`
-- leaves the buffer unsaved, an edit keeps cell ids, and progress bars collapse.
-- nvim --headless --clean -l notebook.lua <notebook.lua source> <fixture> <copy>
local src, path, copy = arg[1], arg[2], arg[3]
package.preload["vvim"] = function()
  return { get = function() end, notify = function() end, report_state = function() end }
end
package.preload["vvim.theme"] = function()
  return { colors = {} }
end
local nb = assert(loadstring(table.concat(vim.fn.readfile(src), "\n"), "=notebook.lua"))()
local function cells(p)
  return vim.json.decode(table.concat(vim.fn.readfile(p), "\n")).cells
end
local before = cells(path)
local buf = vim.api.nvim_create_buf(true, false)
vim.api.nvim_buf_set_name(buf, path)
vim.api.nvim_set_current_buf(buf)
nb.read(buf, path, "")

vim.bo[buf].modified = true
nb.write(buf, copy)
assert(vim.deep_equal(cells(copy), before), "a write changed the cells")
assert(vim.bo[buf].modified, "writing a copy marked the buffer saved")

local lines = vim.api.nvim_buf_get_lines(buf, 0, -1, false)
local at = assert(vim.iter(ipairs(lines)):find(function(_, l)
  return l == "g = 9.81"
end))
vim.api.nvim_buf_set_lines(buf, at, at, false, { "x = 1" })
nb.write(buf, path)
local after = cells(path)
assert(#after == #before, "cell count changed")
for i, c in ipairs(after) do
  assert(c.id == before[i].id, "cell " .. i .. " lost its id")
end
assert(table.concat(after[3].source) == "g = 9.81\nx = 1\nt = 2", table.concat(after[3].source))
assert(vim.deep_equal(after[3].outputs, before[3].outputs), "outputs changed")
assert(not vim.bo[buf].modified, "saving its own file left the buffer unsaved")

vim.api.nvim_buf_set_lines(buf, -1, -1, false, { "# %%", "a", "" })
nb.write(buf, path)
assert(table.concat(cells(path)[4].source) == "a\n", "a final newline was lost")

assert(nb.carriage("10%\r50%\r100%\ndone") == "100%\ndone")
assert(nb.carriage("a\r") == "a\r")
