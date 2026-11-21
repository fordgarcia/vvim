-- SPDX-License-Identifier: GPL-3.0-or-later
-- The data side: every option Neovim has (groups and one-line help from its own
-- scripts/optwin.lua, allowed values from lua/vim/_meta), keymaps, and the saved file.
-- No UI here, so VVIM's settings page and the float in ui.lua share one source.

local M = {}

M.path = vim.fs.joinpath(vim.fn.stdpath("config"), "lua", "vvim-better-settings", "saved.lua")

---@type { options: table<string, any>, keymaps: { mode: string, lhs: string, rhs: string, desc: string? }[] }
local saved = { options = {}, keymaps = {} }
-- Set when the saved file didn't load: writing it then would drop what it holds.
local broken

local function read(path)
  local f = io.open(path, "r")
  if not f then return nil end
  local text = f:read("*a")
  f:close()
  return text
end

local function runtime(rel)
  local found = vim.api.nvim_get_runtime_file(rel, false)[1]
  return found and read(found)
end

-- Neovim's :options window lists every option in 26 headed groups; its table is plain Lua
-- data, so it is evaluated with nothing in scope but its gettext wrapper.
-- shortcut: Neovim 0.11 and older keep the groups in optwin.vim; there all options fall in "other", parse it if users ask.
local function optwin()
  local text = runtime("scripts/optwin.lua")
  local body = text and text:match("local options_list = (%b{})")
  local chunk = body and load("return " .. body, "optwin", "t", { N_ = function(s) return s end })
  local ok, list = pcall(chunk or error)
  return ok and list or {}
end

-- `--- @type 'a'|'b'` above `vim.o.name =` in the option docs: the values a choice option takes.
local function choices()
  local text = runtime("lua/vim/_meta/options.gen.lua") or runtime("lua/vim/_meta/options.lua") or ""
  local out = {}
  for types, name in text:gmatch("%-%-%- @type ('[^\n]*)\nvim%.o%.([%w_]+) =") do
    local list = {}
    for v in types:gmatch("'([^']*)'") do list[#list + 1] = v end
    out[name] = list
  end
  return out
end

local cache

--- Every option: `{ name, group, help, type, choices?, default, scope }`, in the :options order,
--- the ones it doesn't list last under "other".
function M.options()
  if cache then return cache end
  local info = vim.api.nvim_get_all_options_info()
  local values = choices()
  cache = {}
  local seen = {}
  local function add(name, group, help)
    local i = info[name]
    if not i or seen[name] then return end
    seen[name] = true
    cache[#cache + 1] = { name = name, group = group, help = help or "", type = i.type, choices = values[name], default = i.default, scope = i.scope }
  end
  -- "important" holds runtimepath and cpoptions: expert settings, so it goes last, not first.
  local groups = optwin()
  if groups[1] and groups[1].header == "important" then table.insert(groups, table.remove(groups, 1)) end
  for _, g in ipairs(groups) do
    for _, o in ipairs(g) do add(o[1], g.header, (o[2]:gsub("\n", " "))) end
  end
  local rest = vim.tbl_keys(info)
  table.sort(rest)
  for _, name in ipairs(rest) do add(name, "other") end
  return cache
end

-- The global value: vim.o would read the current window, which is this page's own float.
function M.value(name) return vim.api.nvim_get_option_value(name, { scope = "global" }) end

function M.changed(name) return saved.options[name] ~= nil end

-- vim.o sets the global value and the current window's or buffer's; open ones follow too,
-- as a settings page is expected to change what is on screen.
local function apply(name, value)
  vim.o[name] = value
  local scope = vim.api.nvim_get_option_info2(name, {}).scope
  if scope == "win" then
    for _, w in ipairs(vim.api.nvim_list_wins()) do pcall(vim.api.nvim_set_option_value, name, value, { win = w }) end
  elseif scope == "buf" then
    for _, b in ipairs(vim.api.nvim_list_bufs()) do
      if vim.bo[b].buflisted then pcall(vim.api.nvim_set_option_value, name, value, { buf = b }) end
    end
  end
end

local function write()
  if broken then return vim.notify("vvim-better-settings: not saved, fix " .. M.path .. " first: " .. broken, vim.log.levels.ERROR) end
  local lines = { "-- Written by vvim-better-settings.nvim (:VvimBetterSettings). Only vim.o and vim.keymap.set lines: it reads them back.", "" }
  local names = vim.tbl_keys(saved.options)
  table.sort(names)
  for _, name in ipairs(names) do
    lines[#lines + 1] = ("vim.o.%s = %s"):format(name, vim.inspect(saved.options[name]))
  end
  if #saved.keymaps > 0 then lines[#lines + 1] = "" end
  for _, k in ipairs(saved.keymaps) do
    lines[#lines + 1] = ("vim.keymap.set(%s, %s, %s, { desc = %s%s })"):format(vim.inspect(k.mode), vim.inspect(k.lhs), vim.inspect(k.rhs), vim.inspect(k.desc or ""), k.remap and ", remap = true" or "")
  end
  vim.fn.mkdir(vim.fs.dirname(M.path), "p")
  local f = assert(io.open(M.path, "w"))
  f:write(table.concat(lines, "\n") .. "\n")
  f:close()
end

--- Sets option `name` (value already of its type) now and in the saved file.
function M.set(name, value)
  local ok, err = pcall(apply, name, value)
  if not ok then return false, err end
  saved.options[name] = value
  write()
  return true
end

--- Back to Neovim's default, and out of the saved file.
function M.reset(name)
  saved.options[name] = nil
  pcall(apply, name, vim.api.nvim_get_option_info2(name, {}).default)
  write()
end

--- Sets option `name` from text, as a settings page types it: "true" / "false" for a
--- switch, a number for a number. The default value takes it out of the saved file.
function M.set_text(name, text)
  local info = vim.api.nvim_get_option_info2(name, {})
  local value = text
  if info.type == "boolean" then
    value = text == "true"
  elseif info.type == "number" then
    value = tonumber(text)
    if not value then return false, name .. " takes a number" end
  end
  if value == info.default then
    M.reset(name)
    return true
  end
  return M.set(name, value)
end

M.modes = { "n", "i", "v", "t" }

--- Every mapping in `M.modes`: `{ mode, lhs, rhs, desc, ours }` (`ours`: in the saved file).
function M.keymaps()
  local out = {}
  for _, mode in ipairs(M.modes) do
    for _, m in ipairs(vim.api.nvim_get_keymap(mode)) do
      local ours = false
      for _, k in ipairs(saved.keymaps) do
        if k.mode == mode and vim.api.nvim_replace_termcodes(k.lhs, true, true, true) == vim.api.nvim_replace_termcodes(m.lhs, true, true, true) then ours = true end
      end
      out[#out + 1] = { mode = mode, lhs = m.lhs, rhs = m.rhs or "", desc = m.desc or (m.callback and "(Lua function)") or "", ours = ours, remap = m.noremap == 0 }
    end
  end
  return out
end

local function same(a, mode, lhs)
  return a.mode == mode and vim.api.nvim_replace_termcodes(a.lhs, true, true, true) == vim.api.nvim_replace_termcodes(lhs, true, true, true)
end

--- Maps `lhs` to `rhs` (keys or `<cmd>…<cr>`) in `mode`, now and in the saved file;
--- `remap`: `rhs` is another mapping's key, replayed through it.
function M.map(mode, lhs, rhs, desc, remap)
  local ok, err = pcall(vim.keymap.set, mode, lhs, rhs, { desc = desc, remap = remap })
  if not ok then return false, err end
  for i = #saved.keymaps, 1, -1 do
    if same(saved.keymaps[i], mode, lhs) then table.remove(saved.keymaps, i) end
  end
  saved.keymaps[#saved.keymaps + 1] = { mode = mode, lhs = lhs, rhs = rhs, desc = desc, remap = remap }
  write()
  return true
end

--- Adds a keymap typed as one line, "mode keys does": `n <leader>w <cmd>w<cr>`.
function M.add_text(text)
  local mode, lhs, rhs = text:match("^%s*(%a)%s+(%S+)%s+(.-)%s*$")
  if not mode or rhs == "" then return false, "type the mode, the keys and what they do: n <leader>w <cmd>w<cr>" end
  return M.map(mode, lhs, rhs)
end

--- Removes a mapping this plugin saved (others belong to their plugin or config).
function M.unmap(mode, lhs)
  for i = #saved.keymaps, 1, -1 do
    if same(saved.keymaps[i], mode, lhs) then
      table.remove(saved.keymaps, i)
      pcall(vim.keymap.del, mode, lhs)
    end
  end
  write()
end

--- Runs the saved file for real, noting what it sets so the page knows its own rows.
function M.load()
  local text = read(M.path)
  if not text then return end
  local record = {
    o = setmetatable({}, { __newindex = function(_, k, v) saved.options[k] = v end }),
    keymap = { set = function(mode, lhs, rhs, opts) saved.keymaps[#saved.keymaps + 1] = { mode = mode, lhs = lhs, rhs = rhs, desc = opts and opts.desc, remap = opts and opts.remap } end },
  }
  local chunk, err = load(text, "@" .. M.path, "t", { vim = record })
  local ok, run_err = false, err
  if chunk then ok, run_err = pcall(chunk) end
  if not ok then
    broken = tostring(run_err)
    return vim.notify("vvim-better-settings: " .. broken, vim.log.levels.ERROR)
  end
  -- As :set in init.lua would: open buffers keep what their filetype set.
  for name, value in pairs(saved.options) do
    local applied, apply_err = pcall(function() vim.o[name] = value end)
    if not applied then vim.notify(("vvim-better-settings: %s: %s"):format(name, apply_err), vim.log.levels.WARN) end
  end
  for _, k in ipairs(saved.keymaps) do pcall(vim.keymap.set, k.mode, k.lhs, k.rhs, { desc = k.desc, remap = k.remap }) end
end

function M.open() require("vvim-better-settings.ui").open() end

return M
