-- SPDX-License-Identifier: GPL-3.0-or-later
-- The page inside Neovim: a float listing every option (or keymap) under its group,
-- the changed ones marked; Enter changes a row, r resets it, / searches, Tab flips pages.

local data = require("vvim-better-settings")
local M = {}

local ns = vim.api.nvim_create_namespace("vvim-better-settings")
local MODE_NAMES = { n = "normal", i = "insert", v = "visual", t = "terminal" }
local state = { page = "options", filter = "", rows = {} }

local function fit(text, width)
  text = tostring(text):gsub("\n", " ")
  if vim.fn.strdisplaywidth(text) > width then return vim.fn.strcharpart(text, 0, width - 1) .. "…" end
  return text .. (" "):rep(width - vim.fn.strdisplaywidth(text))
end

local function matches(...)
  if state.filter == "" then return true end
  local needle = state.filter:lower()
  for _, s in ipairs({ ... }) do
    if tostring(s):lower():find(needle, 1, true) then return true end
  end
  return false
end

-- Each line's row (nil for headings), so keys act on the row under the cursor.
local function lines()
  local out, rows, marks = {}, {}, {}
  local function head(text)
    out[#out + 1] = ""
    rows[#out] = nil
    out[#out + 1] = "  " .. text
    marks[#marks + 1] = { #out - 1, "Title" }
  end
  local tabs = state.page == "options" and "[ options ]   keymaps  " or "  options   [ keymaps ]"
  out[1] = " VVIM Better Settings   " .. tabs .. "   / search   Tab page   ? keys"
  if state.filter ~= "" then out[1] = out[1] .. "   search: " .. state.filter end
  marks[#marks + 1] = { 0, "TabLineSel" }
  local group
  if state.page == "options" then
    for _, o in ipairs(data.options()) do
      if matches(o.name, o.help, o.group) then
        if o.group ~= group then
          group = o.group
          head(group)
        end
        local mark = data.changed(o.name) and "● " or "  "
        out[#out + 1] = ("  %s%s %s %s"):format(mark, fit(o.name, 18), fit(vim.inspect(data.value(o.name)), 22), o.help)
        rows[#out] = o
      end
    end
  else
    for _, k in ipairs(data.keymaps()) do
      if matches(k.lhs, k.rhs, k.desc) then
        if k.mode ~= group then
          group = k.mode
          head(MODE_NAMES[k.mode] .. " mode")
        end
        local mark = k.ours and "● " or "  "
        local does = k.desc ~= "" and k.desc or k.rhs
        out[#out + 1] = ("  %s%s %s"):format(mark, fit(k.lhs, 18), does)
        rows[#out] = k
      end
    end
    out[#out + 1] = ""
    out[#out + 1] = "  a: add a keymap   Enter: another key for it (yours: change it)   d: delete yours"
    marks[#marks + 1] = { #out - 1, "Comment" }
  end
  return out, rows, marks
end

local function render()
  local buf = state.buf
  if not (buf and vim.api.nvim_buf_is_valid(buf)) then return end
  local out, rows, marks = lines()
  state.rows = rows
  vim.bo[buf].modifiable = true
  vim.api.nvim_buf_set_lines(buf, 0, -1, false, out)
  vim.bo[buf].modifiable = false
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
  for _, m in ipairs(marks) do vim.api.nvim_buf_set_extmark(buf, ns, m[1], 0, { line_hl_group = m[2] }) end
  for line, row in pairs(rows) do
    if row.ours or (row.name and data.changed(row.name)) then vim.api.nvim_buf_set_extmark(buf, ns, line - 1, 2, { end_col = 5, hl_group = "Special" }) end
  end
end

local function report(ok, err)
  if not ok then vim.notify("vvim-better-settings: " .. tostring(err), vim.log.levels.ERROR) end
  render()
end

local function row() return state.rows[vim.api.nvim_win_get_cursor(0)[1]] end

local function edit_option(o)
  local value = data.value(o.name)
  if o.type == "boolean" then return report(data.set(o.name, not value)) end
  if o.choices then
    return vim.ui.select(o.choices, { prompt = o.name .. ": " .. o.help }, function(choice)
      if choice then report(data.set(o.name, choice)) end
    end)
  end
  vim.ui.input({ prompt = o.name .. " = ", default = tostring(value) }, function(text)
    if not text then return end
    if o.type == "number" then
      local n = tonumber(text)
      if not n then return report(false, o.name .. " takes a number") end
      return report(data.set(o.name, n))
    end
    report(data.set(o.name, text))
  end)
end

local function add_keymap(mode, rhs, desc)
  local function ask_lhs(m, r, remap)
    vim.ui.input({ prompt = ("%s mode key (e.g. <leader>w): "):format(MODE_NAMES[m] or m) }, function(lhs)
      if lhs and lhs ~= "" then report(data.map(m, lhs, r, desc, remap)) end
    end)
  end
  if rhs then return ask_lhs(mode, rhs, true) end
  vim.ui.select(data.modes, { prompt = "mode", format_item = function(m) return MODE_NAMES[m] end }, function(m)
    if not m then return end
    vim.ui.input({ prompt = "does (keys, or <cmd>…<cr>): " }, function(r)
      if r and r ~= "" then ask_lhs(m, r) end
    end)
  end)
end

local function enter()
  local r = row()
  if not r then return end
  if state.page == "options" then return edit_option(r) end
  if r.ours then
    return vim.ui.input({ prompt = r.lhs .. " does: ", default = r.rhs }, function(rhs)
      if rhs and rhs ~= "" then report(data.map(r.mode, r.lhs, rhs, r.desc, r.remap)) end
    end)
  end
  -- Another key for any mapping, even a Lua one: the new key replays the old one.
  add_keymap(r.mode, r.lhs, r.desc ~= "" and r.desc or r.rhs)
end

local HELP = {
  "Enter   change the setting (keymaps: add another key, or change yours)",
  "r       back to Neovim's default (options)",
  "K       Neovim's full help for the option",
  "a / d   add a keymap / delete one you added",
  "/       search, Tab other page, q or Esc close",
  "● marks what you changed; it is saved in " .. data.path,
}

local function close()
  if state.win and vim.api.nvim_win_is_valid(state.win) then vim.api.nvim_win_close(state.win, true) end
end

function M.open()
  state.buf = vim.api.nvim_create_buf(false, true)
  local buf = state.buf
  vim.bo[buf].filetype = "vvim-better-settings"
  local width = math.min(vim.o.columns - 4, 120)
  local height = vim.o.lines - 6
  state.win = vim.api.nvim_open_win(buf, true, {
    relative = "editor", width = width, height = height, row = 2, col = math.floor((vim.o.columns - width) / 2),
    style = "minimal", border = "rounded", title = " Settings ", title_pos = "center",
  })
  vim.wo[state.win].cursorline = true
  local function map(lhs, fn) vim.keymap.set("n", lhs, fn, { buffer = buf, nowait = true }) end
  map("q", close)
  map("<Esc>", close)
  map("<CR>", enter)
  map("<Tab>", function()
    state.page = state.page == "options" and "keymaps" or "options"
    render()
  end)
  map("/", function()
    vim.ui.input({ prompt = "search: ", default = state.filter }, function(text)
      if text then
        state.filter = text
        render()
      end
    end)
  end)
  map("r", function()
    local r = row()
    if r and r.name then
      data.reset(r.name)
      render()
    end
  end)
  map("K", function()
    local r = row()
    if not (r and r.name) then return end
    close()
    vim.cmd.help("'" .. r.name .. "'")
  end)
  map("a", function() add_keymap() end)
  map("d", function()
    local r = row()
    if r and r.ours then
      data.unmap(r.mode, r.lhs)
      render()
    end
  end)
  map("?", function() vim.notify(table.concat(HELP, "\n")) end)
  render()
end

return M
