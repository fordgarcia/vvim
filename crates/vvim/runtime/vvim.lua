-- VVIM's side inside Neovim. The window runs this (nvim_exec_lua) before Neovim reads
-- init.lua, with its RPC channel, the paths of vvim.lua and state.lua and the sources of
-- the distro, its theme and the notebook, so any config can require("vvim") and VVIM's
-- own init.lua can require("vvim.distro").
local channel, config_path, state_path, distro_source, theme_source, notebook_source, bridge_source = ...
package.preload["vvim.distro"] = function()
  return assert(loadstring(distro_source, "=vvim/distro.lua"))()
end
package.preload["vvim.theme"] = function()
  return assert(loadstring(theme_source, "=vvim/theme.lua"))()
end
package.preload["vvim.notebook"] = function()
  return assert(loadstring(notebook_source, "=vvim/notebook.lua"))()
end
-- A blink.cmp source: completion from a notebook's kernel (distro.lua lists it).
package.preload["vvim.kernel_cmp"] = function()
  local source = {}
  function source.new()
    return setmetatable({}, { __index = source })
  end
  function source:enabled()
    return vim.bo.filetype == "notebook"
  end
  function source:get_trigger_characters()
    return { "." }
  end
  function source:get_completions(ctx, callback)
    return require("vvim.notebook").complete(ctx.bufnr, ctx.cursor, function(items)
      callback({ items = items, is_incomplete_forward = false, is_incomplete_backward = false })
    end)
  end
  return source
end
local M = { config = {}, binds = {}, errors = {} }
local read_once = false

local function notify(...)
  vim.rpcnotify(channel, "vvim", ...)
end

local function changed()
  if read_once then
    notify("config", M._read())
  end
end

--- vvim.setup({ layout = "niri", tiles = { gap = 2 }, ... }): merged into earlier calls.
function M.setup(opts)
  M.config = vim.tbl_deep_extend("force", M.config, opts or {})
  changed()
end

--- vvim.bind("alt", "p", "files"): "none" as the action removes a default bind.
function M.bind(mods, key, action)
  table.insert(M.binds, { mods = mods, key = key, action = action })
  changed()
end

local function read_state()
  if not vim.uv.fs_stat(state_path) then
    return {}
  end
  local ok, result = pcall(dofile, state_path)
  if ok and type(result) == "table" then
    return result
  elseif not ok then
    table.insert(M.errors, result)
  end
  return {}
end

--- A setting as vvim.lua, then state.lua, set it (`nil`: the default). Nested and
--- dotted forms both count: `tiles = { gap = 2 }` and `["tiles.gap"] = 2`.
function M.get(key)
  local function find(t)
    if t[key] ~= nil then
      return t[key]
    end
    local node = t
    for part in key:gmatch("[^.]+") do
      if type(node) ~= "table" then
        return nil
      end
      node = node[part]
    end
    return node
  end
  local v = find(M.config)
  if v == nil then
    v = find(read_state())
  end
  return v
end

function M._read()
  read_once = true
  local state = read_state()
  local errors = M.errors
  M.errors = {}
  return { config = M.config, binds = M.binds, state = state, errors = errors }
end

--- Tells the window something changed (`refresh` re-reads the file tree).
function M.notify(...)
  notify(...)
end

-- What a page's window turns off; `page_close` gives the window the user's values back.
local page_options = { number = false, relativenumber = false, signcolumn = "no", foldcolumn = "0", statuscolumn = "", cursorline = false, list = false }

local function tiles(tab)
  return vim.tbl_filter(function(w) return vim.api.nvim_win_get_config(w).relative == "" end, vim.api.nvim_tabpage_list_wins(tab))
end

--- The vrex rice's pages (settings, pickers) live in a tile of their own: a scratch
--- buffer `vvim://<kind>` that VVIM draws over. It takes the current tile when that is an
--- empty one, else a split beside it. Returns the window, its buffer, and the window to go
--- back to (-1: the page took that one). VVIM hears `page_closed` when the tile goes.
-- The current tile shows nothing (the welcome): a page or a restored tile takes it.
local function empty_here()
  local cur = vim.api.nvim_get_current_buf()
  return vim.api.nvim_buf_get_name(cur) == "" and not vim.bo[cur].modified and vim.bo[cur].buftype == ""
    and vim.api.nvim_buf_line_count(cur) == 1 and vim.api.nvim_buf_get_lines(cur, 0, 1, false)[1] == ""
end

function M.page_open(kind)
  local origin = vim.api.nvim_get_current_win()
  local empty = empty_here()
  local buf = vim.api.nvim_create_buf(false, true)
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].filetype = "vvimpage"
  pcall(vim.api.nvim_buf_set_name, buf, "vvim://" .. kind)
  if not empty then
    vim.cmd("rightbelow vsplit")
  end
  vim.api.nvim_win_set_buf(0, buf)
  local win = vim.api.nvim_get_current_win()
  for opt, v in pairs(page_options) do
    vim.api.nvim_set_option_value(opt, v, { scope = "local", win = win })
  end
  vim.api.nvim_create_autocmd("BufWipeout", { buffer = buf, once = true, callback = function()
    notify("page_closed", buf)
  end })
  return { win, buf, empty and -1 or origin }
end

--- Closes a page's tile (the last tile of its workspace becomes empty instead) and goes
--- back to `origin` when it is still there.
function M.page_close(win, origin)
  if vim.api.nvim_win_is_valid(win) then
    if #tiles(vim.api.nvim_win_get_tabpage(win)) > 1 then
      vim.api.nvim_win_close(win, true)
    else
      -- A new buffer copies the window's local options: the user's (global) ones first,
      -- or the file opened next in this tile has no line numbers.
      for opt in pairs(page_options) do
        vim.api.nvim_set_option_value(opt, vim.api.nvim_get_option_value(opt, { scope = "global" }), { scope = "local", win = win })
      end
      vim.api.nvim_win_call(win, function() vim.cmd.enew() end)
    end
  end
  if origin > 0 and vim.api.nvim_win_is_valid(origin) then
    vim.api.nvim_set_current_win(origin)
  elseif origin == -1 and vim.api.nvim_win_is_valid(win) then
    -- The page had taken this tile: it is the one to go back to.
    vim.api.nvim_set_current_win(win)
  end
end

-- Hover info (`editor.hover`): VVIM sends mouse moves (`<MouseMove>`); resting on a name
-- shows the language server's hover at the mouse. Alt+I shows it at the cursor.
local hover = { at = nil, win = nil, timer = nil }

local function hover_close()
  if hover.win and vim.api.nvim_win_is_valid(hover.win) then
    pcall(vim.api.nvim_win_close, hover.win, true)
  end
  hover.win = nil
end

local function hover_show()
  local p = vim.fn.getmousepos()
  if p.winid == 0 or p.line == 0 or vim.api.nvim_win_get_config(p.winid).relative ~= "" then
    return
  end
  local buf = vim.api.nvim_win_get_buf(p.winid)
  local client = vim.lsp.get_clients({ bufnr = buf, method = "textDocument/hover" })[1]
  local line = vim.api.nvim_buf_get_lines(buf, p.line - 1, p.line, false)[1] or ""
  local col = p.column - 1
  if not client or not line:sub(col + 1, col + 1):match("[%w_]") then
    return
  end
  local enc = client.offset_encoding or "utf-16"
  -- Neovim 0.11 takes the encoding; 0.10 returns UTF-32 and UTF-16 indexes.
  local ok, char = pcall(vim.str_utfindex, line, enc, col)
  if not ok or type(char) ~= "number" then
    local u32, u16 = vim.str_utfindex(line, col)
    char = enc == "utf-8" and col or enc == "utf-32" and u32 or u16
  end
  local at = hover.at
  local params = { textDocument = vim.lsp.util.make_text_document_params(buf), position = { line = p.line - 1, character = char } }
  vim.lsp.buf_request(buf, "textDocument/hover", params, function(err, result)
    -- The mouse went elsewhere while the server answered.
    if err or not result or not result.contents or hover.at ~= at then
      return
    end
    local lines = vim.lsp.util.convert_input_to_markdown_lines(result.contents)
    if #lines == 0 or (#lines == 1 and lines[1] == "") then
      return
    end
    hover_close()
    local _, win = vim.lsp.util.open_floating_preview(lines, "markdown", { relative = "mouse", focusable = false, border = "rounded", max_width = 80, max_height = 20, close_events = { "CursorMoved", "InsertCharPre", "BufLeave" } })
    hover.win = win
  end)
end

function M.hover_move()
  local p = vim.fn.getmousepos()
  if hover.win and p.winid == hover.win then
    return
  end
  local at = p.winid .. ":" .. p.line .. ":" .. p.column
  if at == hover.at then
    return
  end
  hover.at = at
  hover_close()
  hover.timer = hover.timer or vim.uv.new_timer()
  hover.timer:stop()
  hover.timer:start(500, 0, vim.schedule_wrap(hover_show))
end

vim.o.mousemoveevent = true
vim.keymap.set({ "n", "i", "v" }, "<MouseMove>", M.hover_move, { desc = "vvim: hover info" })

--- Agent mode: runs `cmd` in a terminal tile (the current tile when it is empty, else a
--- split). Returns its window and tabpage; VVIM hears `agent_closed` when the window goes.
function M.agent_open(cmd, here, dir)
  -- An empty tile of this workspace (the welcome) takes the agent.
  for _, w in ipairs(tiles(0)) do
    if not here and vim.api.nvim_win_call(w, empty_here) then
      vim.api.nvim_set_current_win(w)
      here = true
    end
  end
  if not here then
    vim.cmd("topleft vsplit")
    vim.cmd.enew()
  end
  vim.fn.jobstart(cmd, { term = true, cwd = dir })
  vim.cmd.startinsert()
  local win = vim.api.nvim_get_current_win()
  local buf = vim.api.nvim_get_current_buf()
  vim.b[buf].vvim_agent = true
  -- Its window closed, or (the workspace's last tile, emptied by Alt+W) the window shows
  -- another buffer: either way the agent ends.
  vim.api.nvim_create_autocmd("BufWinLeave", { buffer = buf, once = true, callback = function()
    notify("agent_closed", win)
    -- A hidden terminal keeps running, and the agent would go on editing unseen: its
    -- buffer goes too, which stops it (not from inside the autocmd itself).
    vim.schedule(function()
      if vim.api.nvim_buf_is_valid(buf) then
        pcall(vim.api.nvim_buf_delete, buf, { force = true })
      end
    end)
  end })
  return { win, vim.api.nvim_get_current_tabpage() }
end

--- Ends the agent at `win`: its tile closes, or (the workspace's last) shows an empty buffer;
--- either way its buffer leaves the window, which stops it (`agent_open`).
function M.agent_end(win)
  if not vim.api.nvim_win_is_valid(win) then
    return
  end
  if #tiles(vim.api.nvim_win_get_tabpage(win)) > 1 then
    vim.api.nvim_win_close(win, true)
  else
    vim.api.nvim_win_call(win, function() vim.cmd.enew() end)
  end
end

--- The wheel over an agent's tile: the tile focused in terminal mode, where Neovim passes the
--- wheel to the agent. Sent from here because nvim_input_mouse over RPC is handled on arrival,
--- before this call runs, so it would still meet Normal mode.
function M.agent_wheel(win, dir, n, grid, row, col)
  if vim.api.nvim_win_is_valid(win) then
    vim.api.nvim_set_current_win(win)
    -- <C-\><C-N> first: harmless in any mode, and no "i" reaches the agent.
    vim.api.nvim_input("<C-\\><C-N>i")
  end
  for _ = 1, n do
    vim.api.nvim_input_mouse("wheel", dir, "", grid, row, col)
  end
end

-- When Neovim last wrote each buffer: the user's saves aren't shown as the agent's writes.
vim.api.nvim_create_autocmd("BufWritePost", { callback = function(args)
  vim.b[args.buf].vvim_saved_at = vim.uv.now()
end })

--- The first line the agent changed in the current buffer: against `old` (its lines before
--- the reload), else against git's last commit. nil: unknown (a new or untracked file).
local function agent_first_change(old, path)
  if old then
    local new = vim.api.nvim_buf_get_lines(0, 0, -1, false)
    local hunks = (vim.text and vim.text.diff or vim.diff)(table.concat(old, "\n") .. "\n", table.concat(new, "\n") .. "\n", { result_type = "indices" })
    local first = hunks and hunks[1]
    -- {start_a, count_a, start_b, count_b}: a deletion's count_b is 0 and its start_b the line before.
    return first and first[3] + (first[4] == 0 and 1 or 0)
  end
  local diff = vim.fn.systemlist({ "git", "-C", vim.fs.dirname(path), "diff", "--no-color", "-U0", "--", path })
  for _, l in ipairs(vim.v.shell_error == 0 and diff or {}) do
    local start, count = l:match("^@@ %-%S+ %+(%d+),?(%d*) @@")
    if start then
      return tonumber(start) + (count == "0" and 1 or 0)
    end
  end
end

--- Shows `path` in the agent's live tile (made on the agent's right when `live` is gone),
--- reloaded from the disk unless the user changed it there, at its first changed line. The
--- focus stays where it is. Returns the live window.
function M.agent_show(agent, live, path)
  local b = vim.fn.bufnr(path)
  -- shortcut: an agent's write within 2 s of the user saving the same file is skipped too, until that race shows up in practice.
  if b > 0 and vim.b[b].vvim_saved_at and vim.uv.now() - vim.b[b].vvim_saved_at < 2000 then
    return live
  end
  -- A file not loaded before is compared by git (`agent_first_change`).
  local old = b > 0 and vim.api.nvim_buf_is_loaded(b) and vim.api.nvim_buf_get_lines(b, 0, -1, false) or nil
  if not vim.api.nvim_win_is_valid(live) then
    if not vim.api.nvim_win_is_valid(agent) then
      return -1
    end
    live = vim.api.nvim_open_win(vim.fn.bufadd(path), false, { split = "right", win = agent })
  end
  vim.api.nvim_win_call(live, function()
    pcall(vim.cmd.edit, vim.fn.fnameescape(path))
    if not vim.bo.modified then
      pcall(vim.cmd, "silent edit!")
    end
    local line = agent_first_change(old, path)
    if line then
      vim.api.nvim_win_set_cursor(0, { math.max(1, math.min(line, vim.api.nvim_buf_line_count(0))), 0 })
      vim.cmd("normal! zz")
    end
  end)
  return live
end

--- Closes the agent's live tile, unless it is the workspace's last or the user is in it.
function M.agent_hide(live)
  if vim.api.nvim_win_is_valid(live) and live ~= vim.api.nvim_get_current_win() and #tiles(vim.api.nvim_win_get_tabpage(live)) > 1 then
    pcall(vim.api.nvim_win_close, live, false)
  end
end

--- Minimize: the tile goes (the workspace's last one shows the welcome instead) and its
--- buffer stays, hidden, until `restore` or `close_hidden`. Returns the buffer.
function M.minimize(win)
  local buf = vim.api.nvim_win_get_buf(win)
  vim.b[buf].vvim_bufhidden = vim.bo[buf].bufhidden
  vim.bo[buf].bufhidden = "hide"
  if #tiles(vim.api.nvim_win_get_tabpage(win)) > 1 then
    vim.api.nvim_win_close(win, true)
  else
    vim.api.nvim_win_call(win, function() vim.cmd.enew() end)
  end
  return buf
end

--- A minimized buffer back in a tile (the current one when it is empty, else a split
--- beside it); its window, or -1 when the buffer is gone.
function M.restore(buf)
  if not vim.api.nvim_buf_is_valid(buf) then
    return -1
  end
  if not empty_here() then
    vim.cmd("rightbelow vsplit")
  end
  vim.api.nvim_win_set_buf(0, buf)
  vim.bo[buf].bufhidden = vim.b[buf].vvim_bufhidden or ""
  return vim.api.nvim_get_current_win()
end

--- Closes a minimized buffer: false (and nothing done) when it has unsaved changes.
function M.close_hidden(buf)
  if not vim.api.nvim_buf_is_valid(buf) then
    return true
  end
  if vim.bo[buf].modified then
    return false
  end
  return (pcall(vim.api.nvim_buf_delete, buf, { force = vim.bo[buf].buftype == "terminal" }))
end

--- Several folders per workspace (Alt+Shift+D): the tabpage's first folder is Neovim's
--- (`:tcd`), the others are listed in `vim.t.vvim_folders`.
function M.add_folder(path)
  local folders = vim.t.vvim_folders or {}
  if vim.t.vvim_nofolder then
    vim.cmd.tcd(vim.fn.fnameescape(path))
    vim.t.vvim_nofolder = nil
  elseif path ~= vim.fn.getcwd() and not vim.tbl_contains(folders, path) then
    table.insert(folders, path)
  end
  vim.t.vvim_folders = folders
  M.report_state()
end

--- Removes a folder from the workspace. The first one's place goes to the next; without
--- folders the workspace is folderless.
function M.remove_folder(path)
  local folders = vim.tbl_filter(function(f) return f ~= path end, vim.t.vvim_folders or {})
  if path == vim.fn.getcwd() then
    if #folders > 0 then
      vim.cmd.tcd(vim.fn.fnameescape(table.remove(folders, 1)))
    else
      vim.t.vvim_nofolder = true
    end
  end
  vim.t.vvim_folders = folders
  M.report_state()
end

--- Modified files for VVIM's unsaved popup: buffer, name, lines added / removed vs the disk.
--- Each with the tabpage showing it (`tab`, 0 when no tile shows it). With `only_tab`,
--- just the buffers shown in that tabpage's tiles.
function M.unsaved(only_tab)
  local shown = {}
  for _, tab in ipairs(vim.api.nvim_list_tabpages()) do
    for _, w in ipairs(vim.api.nvim_tabpage_list_wins(tab)) do
      local b = vim.api.nvim_win_get_buf(w)
      shown[b] = shown[b] or tab
    end
  end
  local out = {}
  for _, b in ipairs(vim.api.nvim_list_bufs()) do
    local here = not only_tab or vim.tbl_contains(vim.tbl_map(vim.api.nvim_win_get_buf, vim.api.nvim_tabpage_list_wins(only_tab)), b)
    if here and vim.bo[b].modified and vim.bo[b].buflisted and vim.bo[b].buftype == "" then
      local name = vim.api.nvim_buf_get_name(b)
      local now = vim.api.nvim_buf_get_lines(b, 0, -1, false)
      local added, removed = #now, 0
      local ok, disk = pcall(vim.fn.readfile, name)
      if name ~= "" and ok and vim.uv.fs_stat(name) then
        added = 0
        local diff = vim.text and vim.text.diff or vim.diff
        for _, h in ipairs(diff(table.concat(disk, "\n") .. "\n", table.concat(now, "\n") .. "\n", { result_type = "indices" })) do
          removed, added = removed + h[2], added + h[4]
        end
      end
      table.insert(out, { buf = b, name = name, added = added, removed = removed, tab = shown[b] or 0 })
    end
  end
  return out
end

--- Writes every modified file; returns those still unsaved (no name, or the write failed).
function M.save_all(only_tab)
  for _, f in ipairs(M.unsaved(only_tab)) do
    pcall(vim.api.nvim_buf_call, f.buf, function()
      vim.cmd("silent write")
    end)
  end
  return M.unsaved(only_tab)
end

--- Drops the unsaved changes of the files shown in `tab` (a mode is taking it over).
function M.discard(tab)
  for _, f in ipairs(M.unsaved(tab)) do
    pcall(vim.api.nvim_buf_call, f.buf, function()
      vim.cmd("silent edit!")
    end)
  end
end

--- A mode takes the workspace over: one empty tile, no folders. Returns the terminals it
--- hid (their programs go on; VVIM lists them as minimized), agents' aside.
function M.clear_workspace(tab)
  if not vim.api.nvim_tabpage_is_valid(tab) then
    return {}
  end
  local terminals = {}
  for _, w in ipairs(tiles(tab)) do
    local b = vim.api.nvim_win_get_buf(w)
    if vim.bo[b].buftype == "terminal" and not vim.b[b].vvim_agent and not vim.tbl_contains(terminals, b) then
      table.insert(terminals, b)
    end
  end
  vim.api.nvim_set_current_tabpage(tab)
  vim.cmd("silent! only!")
  vim.cmd.enew()
  vim.t.vvim_folders = {}
  vim.t.vvim_nofolder = true
  M.report_state()
  return terminals
end

-- File operations for the tree's menu. Names come through vim.ui.input, so prompt
-- plugins style them; open buffers follow a renamed or moved file.
local function follow(old, new)
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    local name = vim.api.nvim_buf_get_name(buf)
    if name == old or vim.startswith(name, old .. "/") then
      vim.api.nvim_buf_set_name(buf, new .. name:sub(#old + 1))
      if not vim.bo[buf].modified and vim.api.nvim_buf_is_loaded(buf) then
        vim.api.nvim_buf_call(buf, function()
          vim.cmd("silent! edit!")
        end)
      end
    end
  end
end

local function move(old, new)
  if new == old then
    return
  end
  if vim.uv.fs_stat(new) then
    vim.notify("vvim: " .. new .. " already exists", vim.log.levels.ERROR)
    return
  end
  vim.fn.mkdir(vim.fn.fnamemodify(new, ":h"), "p")
  local ok, err = vim.uv.fs_rename(old, new)
  if not ok then
    vim.notify("vvim: " .. err, vim.log.levels.ERROR)
    return
  end
  follow(old, new)
  notify("refresh")
end

M.fs = {}

function M.fs.rename(path)
  vim.ui.input({ prompt = "rename to: ", default = vim.fn.fnamemodify(path, ":t") }, function(name)
    if name and name ~= "" and not name:find("/") then
      move(path, vim.fn.fnamemodify(path, ":h") .. "/" .. name)
    end
  end)
end

function M.fs.move(path)
  vim.ui.input({ prompt = "move to: ", default = path, completion = "file" }, function(to)
    if to and to ~= "" then
      move(path, vim.fn.fnamemodify(vim.fn.expand(to), ":p"):gsub("/$", ""))
    end
  end)
end

--- To the trash (gio), else, after asking again, for good.
function M.fs.delete(path)
  local name = vim.fn.fnamemodify(path, ":t")
  if vim.fn.confirm("Move " .. name .. " to the trash?", "&Trash\n&Cancel", 2) ~= 1 then
    return
  end
  local ok = vim.fn.executable("gio") == 1 and vim.system({ "gio", "trash", path }):wait().code == 0
  if not ok then
    if vim.fn.confirm("No trash here. Delete " .. name .. " for good?", "&Delete\n&Cancel", 2) ~= 1 then
      return
    end
    vim.fn.delete(path, "rf")
  end
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    local b = vim.api.nvim_buf_get_name(buf)
    if (b == path or vim.startswith(b, path .. "/")) and not vim.bo[buf].modified then
      pcall(vim.api.nvim_buf_delete, buf, { force = false })
    end
  end
  notify("refresh")
end

package.loaded.vvim = M

if vim.uv.fs_stat(config_path) then
  local ok, err = pcall(dofile, config_path)
  if not ok then
    table.insert(M.errors, err)
  end
end

-- <C-w>h/j/k/l move between VVIM's tiles, which may not match Neovim's window order.
for key, dir in pairs({ h = "left", j = "down", k = "up", l = "right" }) do
  vim.keymap.set("n", "<C-w>" .. key, function()
    notify("focus", dir)
  end, { desc = "VVIM: focus tile " .. dir })
end

local group = vim.api.nvim_create_augroup("vvim", {})

-- A new workspace has no folder until one is picked (Alt+D); picking one is a :tcd.
vim.api.nvim_create_autocmd("DirChanged", {
  group = group,
  callback = function()
    vim.t.vvim_nofolder = nil
  end,
})

-- A new workspace left without a folder (Esc on the folder popup, then away) closes,
-- unless it holds something: a file, a terminal, unsaved text or VVIM's browser.
vim.api.nvim_create_autocmd("TabLeave", {
  group = group,
  callback = function()
    local tab = vim.api.nvim_get_current_tabpage()
    if not vim.t[tab].vvim_nofolder then
      return
    end
    vim.schedule(function()
      if not vim.api.nvim_tabpage_is_valid(tab) or tab == vim.api.nvim_get_current_tabpage() or not vim.t[tab].vvim_nofolder then
        return
      end
      for _, win in ipairs(vim.api.nvim_tabpage_list_wins(tab)) do
        local buf = vim.api.nvim_win_get_buf(win)
        local float = vim.api.nvim_win_get_config(win).relative ~= ""
        if not float and (vim.api.nvim_buf_get_name(buf) ~= "" or vim.bo[buf].modified or vim.bo[buf].buftype ~= "") then
          return
        end
      end
      vim.cmd.tabclose(vim.api.nvim_tabpage_get_number(tab))
    end)
  end,
})

-- VVIM draws its own tree and welcome: no netrw, and `vvim <folder>` makes that folder the
-- workspace's with an empty tile.
vim.g.loaded_netrw = 1
vim.g.loaded_netrwPlugin = 1
vim.api.nvim_create_autocmd("VimEnter", {
  group = group,
  once = true,
  callback = function()
    local arg = vim.fn.argv(0)
    if vim.fn.argc() ~= 1 or vim.fn.isdirectory(arg) ~= 1 then
      return
    end
    local dir_buf = vim.api.nvim_get_current_buf()
    vim.cmd.cd(vim.fn.fnameescape(arg))
    vim.cmd.enew()
    vim.api.nvim_buf_delete(dir_buf, { force = true })
    vim.cmd.argdelete("*")
  end,
})

-- A new split: tell the window whether it stacks (col) or sits beside (row).
vim.api.nvim_create_autocmd("WinNew", {
  group = group,
  callback = function()
    local win = vim.api.nvim_get_current_win()
    if vim.api.nvim_win_get_config(win).relative ~= "" then
      return
    end
    local function find(node, parent)
      if node[1] == "leaf" then
        return node[2] == win and parent or nil
      end
      for _, child in ipairs(node[2]) do
        local found = find(child, node[1])
        if found then
          return found
        end
      end
    end
    notify("split", win, find(vim.fn.winlayout(), "row") or "row", vim.api.nvim_get_current_tabpage())
  end,
})

-- Which of grid 1's bottom rows are the command line and Neovim's statusline. Plugins
-- set these late (noice: cmdheight=0) and not always through OptionSet, so it is checked
-- on common events and sent only when it changed.
local rows = {}
local function report_rows()
  local now = { cmdheight = vim.o.cmdheight, laststatus = vim.o.laststatus }
  if now.cmdheight ~= rows.cmdheight or now.laststatus ~= rows.laststatus then
    rows = now
    notify("rows", now)
  end
end
vim.api.nvim_create_autocmd({ "VimEnter", "User", "OptionSet", "BufEnter", "WinEnter", "ModeChanged" }, {
  group = group,
  callback = function()
    vim.schedule(report_rows)
  end,
})

-- Neovim reports black for a Normal without background (transparent themes); VVIM
-- draws its own background colour then.
local function report_normal()
  notify("transparent", vim.api.nvim_get_hl(0, { name = "Normal", link = false }).bg == nil)
end
vim.api.nvim_create_autocmd({ "VimEnter", "ColorScheme" }, { group = group, callback = report_normal })

-- What VVIM draws about Neovim: workspaces (tabpages), and per tile its file, git,
-- diagnostics and language servers. One report, sent at most once per event loop turn.
local pending = false
local function report_state()
  pending = false
  local tabs = {}
  for i, tab in ipairs(vim.api.nvim_list_tabpages()) do
    local name = vim.t[tab].vvim_name
    if type(name) ~= "string" or name == "" then
      name = vim.t[tab].vvim_nofolder and "new" or vim.fn.fnamemodify(vim.fn.getcwd(-1, i), ":t")
    end
    tabs[i] = { tab = tab, name = name }
  end
  local wins = {}
  for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    if vim.api.nvim_win_get_config(win).relative == "" then
      local buf = vim.api.nvim_win_get_buf(win)
      local bo = vim.bo[buf]
      local name = vim.api.nvim_buf_get_name(buf)
      local first = vim.api.nvim_buf_get_lines(buf, 0, 1, false)[1]
      local e = {
        win = win,
        name = name,
        modified = bo.modified,
        filetype = bo.filetype,
        buftype = bo.buftype,
        empty = name == "" and not bo.modified and bo.buftype == "" and vim.api.nvim_buf_line_count(buf) == 1 and first == "",
      }
      local git = vim.b[buf].gitsigns_status_dict
      if type(git) == "table" then
        e.branch, e.added, e.changed, e.removed = git.head, git.added, git.changed, git.removed
      end
      local counts = vim.diagnostic.count(buf)
      e.errors = counts[vim.diagnostic.severity.ERROR] or 0
      e.warnings = counts[vim.diagnostic.severity.WARN] or 0
      local lsp = {}
      for _, client in ipairs(vim.lsp.get_clients({ bufnr = buf })) do
        table.insert(lsp, client.name)
      end
      e.lsp = table.concat(lsp, " ")
      e.nb = vim.b[buf].vvim_nb
      table.insert(wins, e)
    end
  end
  notify("state", { tab = vim.api.nvim_get_current_tabpage(), tabs = tabs, win = vim.api.nvim_get_current_win(), wins = wins, cwd = vim.fn.getcwd(), nofolder = vim.t.vvim_nofolder == true, folders = vim.t.vvim_folders or {} })
end
--- Sends the state report soon (the notebook calls it when its kernel or cell changes).
function M.report_state()
  if not pending then
    pending = true
    vim.schedule(report_state)
  end
end

-- Debugging (VVIM runs the debugger): breakpoints are signs that move with the text;
-- VVIM gets each file's lines after F9 and after edits, and marks the paused line.
local breakpoints = vim.api.nvim_create_namespace("vvim_breakpoints")
local paused = vim.api.nvim_create_namespace("vvim_debug_line")

local function report_breakpoints(buf)
  local lines = {}
  for _, m in ipairs(vim.api.nvim_buf_get_extmarks(buf, breakpoints, 0, -1, {})) do
    table.insert(lines, m[2] + 1)
  end
  notify("breakpoints", vim.api.nvim_buf_get_name(buf), lines)
end

--- F9: a breakpoint on the cursor's line, or off if there is one.
function M.breakpoint()
  local buf = vim.api.nvim_get_current_buf()
  if vim.api.nvim_buf_get_name(buf) == "" or vim.bo[buf].buftype ~= "" then
    return
  end
  local row = vim.api.nvim_win_get_cursor(0)[1] - 1
  local here = vim.api.nvim_buf_get_extmarks(buf, breakpoints, { row, 0 }, { row, -1 }, {})
  if #here > 0 then
    for _, m in ipairs(here) do
      vim.api.nvim_buf_del_extmark(buf, breakpoints, m[1])
    end
  else
    vim.api.nvim_buf_set_extmark(buf, breakpoints, row, 0, { sign_text = "●", sign_hl_group = "VvimBreakpoint", priority = 20 })
  end
  report_breakpoints(buf)
end

vim.api.nvim_create_autocmd({ "TextChanged", "InsertLeave", "BufWritePost" }, {
  group = group,
  callback = function(ev)
    if #vim.api.nvim_buf_get_extmarks(ev.buf, breakpoints, 0, -1, { limit = 1 }) > 0 then
      report_breakpoints(ev.buf)
    end
  end,
})

-- A closed file's signs are gone, so its breakpoints go too (none left unseen).
vim.api.nvim_create_autocmd("BufUnload", {
  group = group,
  callback = function(ev)
    if #vim.api.nvim_buf_get_extmarks(ev.buf, breakpoints, 0, -1, { limit = 1 }) > 0 then
      notify("breakpoints", vim.api.nvim_buf_get_name(ev.buf), {})
    end
  end,
})

--- Shows `path` at `line` (in a tile already showing it, else the current one) and marks
--- it as where the program is paused; no arguments: clears the mark.
function M.debug_line(path, line)
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    vim.api.nvim_buf_clear_namespace(buf, paused, 0, -1)
  end
  if not path then
    return
  end
  local win
  for _, w in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    if vim.api.nvim_win_get_config(w).relative == "" and vim.api.nvim_buf_get_name(vim.api.nvim_win_get_buf(w)) == path then
      win = w
      break
    end
  end
  if not win then
    win = vim.api.nvim_get_current_win()
    if vim.api.nvim_win_get_config(win).relative ~= "" then
      return
    end
    vim.api.nvim_win_call(win, function()
      vim.cmd.edit(vim.fn.fnameescape(path))
    end)
  end
  vim.api.nvim_set_current_win(win)
  local buf = vim.api.nvim_win_get_buf(win)
  line = math.max(1, math.min(line, vim.api.nvim_buf_line_count(buf)))
  vim.api.nvim_win_set_cursor(win, { line, 0 })
  vim.api.nvim_buf_set_extmark(buf, paused, line - 1, 0, { line_hl_group = "VvimDebugLine", sign_text = "▶", sign_hl_group = "VvimDebugArrow", priority = 30 })
  vim.api.nvim_win_call(win, function()
    vim.cmd("normal! zz")
  end)
end

-- Colours for any colour scheme; theme.lua sets them for VVIM's own.
local function debug_colours()
  vim.api.nvim_set_hl(0, "VvimBreakpoint", { default = true, link = "DiagnosticError" })
  vim.api.nvim_set_hl(0, "VvimDebugLine", { default = true, link = "Visual" })
  vim.api.nvim_set_hl(0, "VvimDebugArrow", { default = true, link = "WarningMsg" })
end
debug_colours()
vim.api.nvim_create_autocmd("ColorScheme", { group = group, callback = debug_colours })

-- Notebooks: the module loads with the first .ipynb.
vim.api.nvim_create_autocmd("BufReadCmd", {
  group = group,
  pattern = "*.ipynb",
  callback = function(ev)
    require("vvim.notebook").read(ev.buf, vim.api.nvim_buf_get_name(ev.buf), bridge_source)
  end,
})

-- PDFs: the buffer is the text (pdftotext, page by page), so /, n, j and k are Neovim's;
-- VVIM draws the pages over the window, following the cursor's page and the search.
local pdfs = {}
-- The search's matched texts (Neovim's own regex), which VVIM finds on the pages; spaces
-- squeezed, as pdftotext -layout pads them. Each is searched on every drawn page, so
-- shortcut: a search with more than 30 distinct matches (/\w\+) lights nothing; light by poppler's text layout if that's wanted.
local function pdf_found(buf, doc)
  local pattern = vim.v.hlsearch == 1 and vim.fn.getreg("/") or ""
  if doc.pattern ~= pattern then
    doc.pattern, doc.found = pattern, {}
    local ok, hits = pcall(vim.fn.matchbufline, buf, pattern, 1, "$")
    local seen = {}
    for _, hit in ipairs(pattern ~= "" and ok and hits or {}) do
      local text = vim.trim(hit.text:gsub("%s+", " "))
      if text ~= "" and not seen[text] then
        seen[text] = true
        table.insert(doc.found, text)
      end
    end
    if #doc.found > 30 then
      doc.found = {}
    end
  end
  return doc.found
end
local function pdf_report()
  local win = vim.api.nvim_get_current_win()
  local buf = vim.api.nvim_win_get_buf(win)
  local doc = pdfs[buf]
  if not doc then
    return
  end
  local line = vim.api.nvim_win_get_cursor(win)[1] - 1
  local page = 1
  while doc.starts[page + 1] and doc.starts[page + 1] <= line do
    page = page + 1
  end
  local first, after = doc.starts[page], doc.starts[page + 1] or vim.api.nvim_buf_line_count(buf)
  local frac = after - first > 1 and (line - first) / (after - first - 1) or 0
  -- shortcut: :nohlsearch sends nothing, so matches stay lit until the cursor moves; report on an OptionSet-like hook if that bothers.
  notify("pdf", win, { path = doc.path, page = page - 1, frac = frac, found = pdf_found(buf, doc) })
end
-- A click on a page: the cursor to that place in its text.
-- shortcut: the text's lines are spread evenly down the page, so the line is near the click, not exact; use poppler's text layout if it matters.
function M.pdf_goto(win, page, frac)
  local buf = vim.api.nvim_win_get_buf(win)
  local doc = pdfs[buf]
  if not doc or not doc.starts[page + 1] then
    return
  end
  local first, after = doc.starts[page + 1], doc.starts[page + 2] or vim.api.nvim_buf_line_count(buf)
  vim.api.nvim_set_current_win(win)
  vim.api.nvim_win_set_cursor(win, { first + 1 + math.floor(frac * math.max(after - first - 1, 0) + 0.5), 0 })
end
vim.api.nvim_create_autocmd("BufReadCmd", {
  group = group,
  pattern = "*.pdf",
  callback = function(ev)
    local path = vim.fn.fnamemodify(ev.match, ":p")
    local text = vim.fn.system({ "pdftotext", "-layout", path, "-" })
    if vim.v.shell_error ~= 0 then
      vim.notify("vvim: pdftotext can't read " .. path .. " (install poppler)", vim.log.levels.ERROR)
      return
    end
    local lines, starts = {}, { 0 }
    for line in (text:gsub("\f$", "") .. "\n"):gmatch("(.-)\n") do
      local clean, feeds = line:gsub("\f", "")
      for _ = 1, feeds do
        table.insert(starts, #lines)
      end
      table.insert(lines, clean)
    end
    local bo = vim.bo[ev.buf]
    bo.modifiable = true
    vim.api.nvim_buf_set_lines(ev.buf, 0, -1, false, lines)
    bo.modifiable, bo.readonly, bo.buftype, bo.modified = false, true, "nowrite", false
    pdfs[ev.buf] = { path = path, starts = starts }
    if not text:find("%S") then
      vim.notify("vvim: this PDF has no text (scanned pages): / finds nothing in it; ocrmypdf can add a text layer", vim.log.levels.WARN)
    end
    bo.filetype = "pdf"
  end,
})
vim.api.nvim_create_autocmd({ "CursorMoved", "BufWinEnter", "WinEnter" }, { group = group, pattern = "*.pdf", callback = pdf_report })
vim.api.nvim_create_autocmd("CmdlineLeave", { group = group, callback = function() vim.schedule(pdf_report) end })
vim.api.nvim_create_autocmd("BufWipeout", { group = group, pattern = "*.pdf", callback = function(ev) pdfs[ev.buf] = nil end })

vim.api.nvim_create_autocmd({
  "VimEnter", "BufEnter", "WinEnter", "WinNew", "WinClosed", "BufModifiedSet", "BufWritePost", "BufFilePost", "FileType",
  "TermOpen", "TabEnter", "TabNew", "TabClosed", "DirChanged", "DiagnosticChanged", "LspAttach", "LspDetach", "TextChanged", "InsertLeave",
}, {
  group = group,
  callback = function()
    if not pending then
      pending = true
      vim.schedule(report_state)
    end
  end,
})
vim.api.nvim_create_autocmd("User", {
  group = group,
  pattern = "GitSignsUpdate",
  callback = function()
    if not pending then
      pending = true
      vim.schedule(report_state)
    end
  end,
})

-- Esc closes popups (lazy.nvim's window, plugin floats) unless the plugin maps Esc itself.
vim.api.nvim_create_autocmd("BufWinEnter", {
  group = group,
  callback = function(ev)
    vim.schedule(function()
      local win = vim.fn.bufwinid(ev.buf)
      if win == -1 or not vim.api.nvim_buf_is_valid(ev.buf) or vim.api.nvim_win_get_config(win).relative == "" then
        return
      end
      if vim.fn.maparg("<Esc>", "n", false, true).buffer == 1 then
        return
      end
      vim.keymap.set("n", "<Esc>", function()
        if vim.api.nvim_win_is_valid(win) then
          vim.api.nvim_win_close(win, false)
        end
      end, { buffer = ev.buf, desc = "VVIM: close popup" })
    end)
  end,
})

-- Without Vim keys (editor.vim_keys off) Neovim never rests in normal mode: any return
-- to it goes back to typing, and the usual editor shortcuts stand in for Vim's commands.
local modeless_group, modeless_opts
local modeless_maps = {
  { "i", "<Esc>", "<Nop>" },
  { "i", "<C-o>", "<Nop>" },
  { "i", "<C-s>", "<Cmd>write<CR>" },
  { "i", "<C-z>", "<Cmd>undo<CR>" },
  { "i", "<C-y>", "<Cmd>redo<CR>" },
  { "i", "<C-a>", "<Esc>gggH<C-o>G" },
  { "i", "<C-f>", "<Esc>/" },
  { "i", "<C-v>", "<C-r><C-o>+" },
  { "s", "<C-c>", '<C-g>"+y' },
  { "s", "<C-x>", '<C-g>"+d' },
  { "s", "<C-v>", '<C-g>"+P' },
}

local function back_to_typing()
  vim.schedule(function()
    if vim.fn.mode() == "n" and vim.bo.buftype == "" and vim.bo.modifiable and not vim.bo.readonly then
      vim.cmd.startinsert()
    end
  end)
end

function M.modeless(on)
  if on == (modeless_group ~= nil) then
    return
  end
  if not on then
    vim.api.nvim_del_augroup_by_id(modeless_group)
    modeless_group = nil
    for _, m in ipairs(modeless_maps) do
      pcall(vim.keymap.del, m[1], m[2])
    end
    vim.o.keymodel, vim.o.selectmode = modeless_opts[1], modeless_opts[2]
    vim.cmd.stopinsert()
    return
  end
  modeless_opts = { vim.o.keymodel, vim.o.selectmode }
  -- Shift+arrows and mouse drags select, and typing replaces the selection.
  vim.o.keymodel, vim.o.selectmode = "startsel,stopsel", "mouse,key"
  for _, m in ipairs(modeless_maps) do
    vim.keymap.set(m[1], m[2], m[3], { desc = "VVIM: without Vim keys" })
  end
  modeless_group = vim.api.nvim_create_augroup("vvim_modeless", {})
  vim.api.nvim_create_autocmd("ModeChanged", { group = modeless_group, pattern = "*:n", callback = back_to_typing })
  vim.api.nvim_create_autocmd({ "BufEnter", "WinEnter" }, { group = modeless_group, callback = back_to_typing })
  back_to_typing()
end

-- After any colour scheme: the number and sign columns take the editor's background (the
-- cursor line's on its row), and bold / italic code can be turned off.
local styles = { gutter = true, bold = true, italic = true }
local gutter = { "LineNr", "LineNrAbove", "LineNrBelow", "SignColumn", "FoldColumn", "CursorLineSign", "CursorLineFold" }
local signs = { "DiagnosticSignError", "DiagnosticSignWarn", "DiagnosticSignInfo", "DiagnosticSignHint", "GitSignsAdd", "GitSignsChange", "GitSignsDelete" }
-- Classic syntax groups; treesitter (`@…`) and LSP groups are matched by their prefix.
local syntax = {
  Comment = true, Constant = true, String = true, Character = true, Number = true, Boolean = true, Float = true,
  Identifier = true, Function = true, Statement = true, Conditional = true, Repeat = true, Label = true,
  Operator = true, Keyword = true, Exception = true, PreProc = true, Include = true, Define = true, Macro = true,
  PreCondit = true, Type = true, StorageClass = true, Structure = true, Typedef = true, Special = true,
  SpecialChar = true, Tag = true, Delimiter = true, SpecialComment = true, Debug = true,
}

local function restyle(name, change)
  local old = vim.api.nvim_get_hl(0, { name = name, link = false })
  if next(old) == nil then
    return
  end
  local new = vim.deepcopy(old)
  change(new)
  if not vim.deep_equal(new, old) then
    vim.api.nvim_set_hl(0, name, new)
  end
end

local function tidy_highlights()
  if styles.gutter then
    local bg = vim.api.nvim_get_hl(0, { name = "Normal", link = false }).bg
    local cursor_bg = vim.api.nvim_get_hl(0, { name = "CursorLine", link = false }).bg
    for _, name in ipairs(gutter) do
      restyle(name, function(h) h.bg = bg end)
    end
    restyle("CursorLineNr", function(h) h.bg = cursor_bg end)
    for _, name in ipairs(signs) do
      restyle(name, function(h) if h.bg then h.bg = bg end end)
    end
  end
  if styles.bold and styles.italic then
    return
  end
  for name in pairs(vim.api.nvim_get_hl(0, {})) do
    if syntax[name] or name:sub(1, 1) == "@" then
      restyle(name, function(h)
        h.bold = styles.bold and h.bold or nil
        h.italic = styles.italic and h.italic or nil
        if h.cterm then
          h.cterm.bold = styles.bold and h.cterm.bold or nil
          h.cterm.italic = styles.italic and h.cterm.italic or nil
        end
      end)
    end
  end
end
vim.api.nvim_create_autocmd("ColorScheme", { group = group, callback = tidy_highlights })

--- VVIM's settings editor.gutter_match, code.bold, code.italic. Turning a style back on
--- needs the scheme's own highlights, so the scheme is applied again.
function M.styles(new)
  local back = (new.bold and not styles.bold) or (new.italic and not styles.italic) or (not new.gutter and styles.gutter)
  styles = new
  if back and vim.g.colors_name then
    if vim.g.colors_name == "vvim" then
      require("vvim.theme").load()
    else
      pcall(vim.cmd.colorscheme, vim.g.colors_name)
    end
  else
    tidy_highlights()
  end
end
