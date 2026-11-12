-- VVIM's notebooks (design 004, "notebook"). An .ipynb opens as one buffer: each cell is
-- a `# %%` header line and its source, so Neovim edits, undoes and searches all of it.
-- Outputs are virtual lines under their cell; a plot is blank virtual lines that VVIM
-- paints the PNG on. Cells run in a Jupyter kernel through bridge.py (jupyter_client in
-- the user's Python). Loaded only when a notebook opens.
local M = {}
local vvim = require("vvim")
local api = vim.api
local ns = api.nvim_create_namespace("vvim_notebook")
local heads = api.nvim_create_namespace("vvim_notebook_cells")
local books = {}
local next_key = 0
local HEADER = "^# %%%%"
local HINT = "Shift+Enter run · Enter edit · a/b add · dd delete · m/y md/code · j/k move · Ctrl+C stop"

local function setting(key, default)
  local v = vvim.get(key)
  if v == nil then
    return default
  end
  return v
end

local function new_rec(kind)
  next_key = next_key + 1
  return { key = next_key, kind = kind, meta = vim.empty_dict(), outputs = {} }
end

local function kind_of(line)
  return line:match(HEADER .. " %[(%a+)%]") or "code"
end

local function header(kind)
  return kind == "code" and "# %%" or "# %% [" .. kind .. "]"
end

--- The cells as the buffer has them now: header row, last source row (0-based), record.
--- A header line without a mark (typed or pasted) starts a new cell.
local function cells(book)
  local buf = book.buf
  local lines = api.nvim_buf_get_lines(buf, 0, -1, false)
  local at = {}
  for _, m in ipairs(api.nvim_buf_get_extmarks(buf, heads, 0, -1, { details = true })) do
    if not m[4].invalid and not at[m[2]] then
      at[m[2]] = m[1]
    end
  end
  local list = {}
  for i, line in ipairs(lines) do
    local row = i - 1
    if line:match(HEADER) then
      local id = at[row]
      local rec = id and book.recs[id]
      if not rec then
        rec = new_rec(kind_of(line))
        id = api.nvim_buf_set_extmark(buf, heads, row, 0, { invalidate = true })
        book.recs[id] = rec
      end
      rec.kind = kind_of(line)
      book.by_key[rec.key] = rec
      if #list > 0 then
        list[#list].last = row - 1
      end
      table.insert(list, { row = row, last = row, rec = rec })
    end
  end
  if #list > 0 then
    list[#list].last = #lines - 1
  end
  return list, lines
end

local function source(lines, c)
  return table.concat(vim.list_slice(lines, c.row + 2, c.last + 1), "\n")
end

-- Plots -------------------------------------------------------------------------------

local function png_size(bytes)
  local function be(i)
    local a, b, c, d = bytes:byte(i, i + 3)
    return ((a * 256 + b) * 256 + c) * 256 + d
  end
  if #bytes < 24 or bytes:sub(2, 4) ~= "PNG" then
    return nil
  end
  return be(17), be(21)
end

-- shortcut: plot files stay in ~/.cache/vvim/plots (a few KB each); clean old ones if the
-- folder ever grows large.
local function plot_file(b64)
  b64 = (type(b64) == "table" and table.concat(b64) or b64):gsub("%s", "")
  local dir = vim.fn.stdpath("cache") .. "/vvim/plots"
  local path = dir .. "/" .. vim.fn.sha256(b64):sub(1, 20) .. ".png"
  local ok, bytes = pcall(vim.base64.decode, b64)
  if not ok then
    return nil
  end
  if not vim.uv.fs_stat(path) then
    vim.fn.mkdir(dir, "p")
    local f = io.open(path, "wb")
    if not f then
      return nil
    end
    f:write(bytes)
    f:close()
  end
  local w, h = png_size(bytes)
  return w and { path = path, w = w, h = h }
end

-- Outputs -----------------------------------------------------------------------------

--- `\r` as a terminal treats it: what follows replaces the line, so a progress bar keeps
--- only its latest state. A line ending in `\r` keeps it, so the next piece of the
--- stream still replaces that line.
function M.carriage(text)
  text = text:gsub("\r\n", "\n")
  if not text:find("\r", 1, true) then
    return text
  end
  local out = {}
  for _, line in ipairs(vim.split(text, "\n", { plain = true })) do
    local parts, last = vim.split(line, "\r", { plain = true }), ""
    for i = #parts, 1, -1 do
      if parts[i] ~= "" then
        last = parts[i]
        break
      end
    end
    table.insert(out, line:sub(-1) == "\r" and last .. "\r" or last)
  end
  return table.concat(out, "\n")
end

local function text_of(v)
  return type(v) == "table" and table.concat(v) or tostring(v or "")
end

local function strip_ansi(s)
  return (s:gsub("\27%[[%d;]*[A-Za-z]", ""))
end

--- An output as virtual lines (appended to `vl`); a plot reserves rows in `images`.
local function add_output(vl, images, anchor, o)
  local limit = setting("notebook.output_lines", 40)
  local function add_text(text, hl)
    local lines = vim.split((strip_ansi(text):gsub("\n$", "")), "\n", { plain = true })
    for i, l in ipairs(lines) do
      if i > limit then
        table.insert(vl, { { ("… %d more lines"):format(#lines - limit), "VvimNbMuted" } })
        break
      end
      table.insert(vl, { { l:gsub("\t", "    "), hl } })
    end
  end
  if o.output_type == "stream" then
    add_text(text_of(o.text), o.name == "stderr" and "VvimNbErr" or "VvimNbOut")
  elseif o.output_type == "error" then
    add_text(table.concat(o.traceback or { (o.ename or "") .. ": " .. (o.evalue or "") }, "\n"), "VvimNbErr")
  else
    local data = o.data or {}
    local png = data["image/png"] and setting("notebook.plots", true) and plot_file(data["image/png"])
    if png then
      local cell_h = (vim.g.vvim_cell or {})[2] or 20
      local rows = math.max(1, math.min(math.ceil(png.h / cell_h), setting("notebook.plot_rows", 16)))
      table.insert(images, { anchor = anchor, before = #vl, rows = rows, path = png.path, w = png.w, h = png.h })
      for _ = 1, rows do
        table.insert(vl, { { "", "" } })
      end
    elseif data["text/plain"] then
      add_text(text_of(data["text/plain"]), "VvimNbOut")
    elseif data["text/markdown"] then
      add_text(text_of(data["text/markdown"]), "VvimNbOut")
    elseif next(data) then
      add_text("[" .. next(data) .. " output]", "VvimNbMuted")
    end
  end
end

-- Drawing -----------------------------------------------------------------------------

local function seconds(ns_)
  local s = ns_ / 1e9
  return s < 10 and ("%.1fs"):format(s) or ("%ds"):format(s)
end

local report_images

-- shortcut: every change redraws every cell's marks (and the run clock does twice a
-- second), fine up to a few hundred cells; redraw only the changed cells if big notebooks lag.
local function render(book)
  local buf = book.buf
  if not api.nvim_buf_is_valid(buf) then
    return
  end
  api.nvim_buf_clear_namespace(buf, ns, 0, -1)
  local list, lines = cells(book)
  book.list, book.cell_at, book.images = list, {}, {}
  local lang = book.lang == "python" and "py" or book.lang
  for i, c in ipairs(list) do
    local rec = c.rec
    for row = c.row, c.last do
      book.cell_at[row + 1] = i
    end
    local label = rec.kind == "code" and lang or rec.kind == "markdown" and "md" or rec.kind
    local right = { { label, "VvimNbMuted" } }
    if rec.running then
      right = { { "running " .. seconds(vim.uv.hrtime() - rec.running) .. "  ", "VvimNbRun" }, { label, "VvimNbMuted" } }
    elseif rec.took then
      right = { { seconds(rec.took) .. "  ", "VvimNbMuted" }, { label, "VvimNbMuted" } }
    end
    api.nvim_buf_set_extmark(buf, ns, c.row, 0, { virt_text = { { string.rep("─", 500), "VvimNbRule" } }, virt_text_pos = "overlay", priority = 300 })
    api.nvim_buf_set_extmark(buf, ns, c.row, 0, { virt_text = right, virt_text_pos = "right_align", priority = 310 })
    for row = c.row + 1, c.last do
      if rec.kind == "markdown" then
        local hashes = lines[row + 1]:match("^#+ ")
        if hashes then
          api.nvim_buf_set_extmark(buf, ns, row, 0, { end_col = #hashes, conceal = "" })
        end
        api.nvim_buf_set_extmark(buf, ns, row, 0, { end_row = row + 1, hl_group = hashes and "VvimNbHeading" or "VvimNbText", priority = 250 })
      elseif rec.kind == "code" then
        api.nvim_buf_set_extmark(buf, ns, row, 0, { line_hl_group = "VvimNbCell", priority = 50 })
      end
    end
    if rec.kind == "code" and #rec.outputs > 0 then
      local vl = { { { "", "" } } }
      for _, o in ipairs(rec.outputs) do
        add_output(vl, book.images, c.last, o)
      end
      api.nvim_buf_set_extmark(buf, ns, c.last, 0, { virt_lines = vl })
    end
  end
  M.status(book)
  report_images()
end

local pending = {}
local function schedule_render(book)
  if pending[book.buf] then
    return
  end
  pending[book.buf] = true
  vim.defer_fn(function()
    pending[book.buf] = nil
    render(book)
  end, 30)
end

--- The gutter: `[n]` on each header row (`[*]` while it runs) and a bar beside the
--- cursor's cell, outputs included.
function M.column()
  local win = vim.g.statusline_winid or api.nvim_get_current_win()
  local book = books[api.nvim_win_get_buf(win)]
  if not book or not book.cell_at then
    return ""
  end
  local lnum = vim.v.lnum
  local i = book.cell_at[lnum]
  local here = i and i == book.cell_at[api.nvim_win_get_cursor(win)[1]]
  local bar = here and "%#VvimNbFocus#▎%*" or " "
  local c = i and book.list[i]
  if vim.v.virtnum ~= 0 or not c or c.row + 1 ~= lnum or c.rec.kind ~= "code" then
    return bar .. string.rep(" ", 6)
  end
  local rec = c.rec
  local label = rec.running and "[*]" or "[" .. (rec.count and tostring(rec.count) or " ") .. "]"
  return bar .. (rec.running and "%#VvimNbRun#" or "%#VvimNbMuted#") .. ("%5s "):format(label) .. "%*"
end

--- What VVIM's statusline shows: kernel, its state, cell n/m, CELL mode.
function M.status(book)
  local buf = book.buf
  local row = 1
  local win = vim.fn.bufwinid(buf)
  if win ~= -1 then
    row = api.nvim_win_get_cursor(win)[1]
  end
  vim.b[buf].vvim_nb = {
    kernel = book.display or book.kernel,
    state = book.state,
    cell = book.cell_at and book.cell_at[row] or 0,
    cells = book.list and #book.list or 0,
    cell_mode = vim.b[buf].vvim_cell == true,
  }
  vvim.report_state()
end

-- Plot positions for VVIM: per window, each visible plot's first screen row in the
-- window. Virtual lines below a row count as filler of the next row in text_height.
local sent = {}
report_images = function()
  if pending.images then
    return
  end
  pending.images = true
  vim.schedule(function()
    pending.images = nil
    local now = {}
    for _, win in ipairs(api.nvim_tabpage_list_wins(0)) do
      local book = books[api.nvim_win_get_buf(win)]
      if book and book.images and #book.images > 0 and api.nvim_win_get_config(win).relative == "" then
        local info = vim.fn.getwininfo(win)[1]
        local top0 = info.topline - 1
        local view = api.nvim_win_call(win, vim.fn.winsaveview)
        local hidden = api.nvim_win_text_height(win, { start_row = top0, end_row = top0 }).fill - (view.topfill or 0)
        local items = {}
        for _, im in ipairs(book.images) do
          local row
          if im.anchor == top0 - 1 then
            row = im.before - hidden
          elseif im.anchor >= top0 and im.anchor < info.botline then
            row = api.nvim_win_text_height(win, { start_row = top0, end_row = im.anchor }).all - hidden + im.before
          end
          if row and row < info.height and row + im.rows > 0 then
            table.insert(items, { row = row, rows = im.rows, path = im.path })
          end
        end
        now[win] = true
        vvim.notify("images", win, info.textoff, items)
      end
    end
    for win in pairs(sent) do
      if not now[win] then
        vvim.notify("images", win, 0, {})
      end
    end
    sent = now
  end)
end

-- Kernel ------------------------------------------------------------------------------

-- Plots in the theme's colours: a matplotlibrc read only when the kernel imports
-- matplotlib, so nothing loads up front.
local function plot_style()
  local c = require("vvim.theme").colors
  local h = function(k)
    return ((c[k] or "#888888"):gsub("#", ""))
  end
  local dir = vim.fn.stdpath("cache") .. "/vvim/matplotlib"
  vim.fn.mkdir(dir, "p")
  vim.fn.writefile({
    "figure.facecolor: none",
    "axes.facecolor: none",
    "savefig.facecolor: none",
    "text.color: " .. h("fg"),
    "axes.labelcolor: " .. h("fg2"),
    "axes.edgecolor: " .. h("box"),
    "xtick.color: " .. h("muted"),
    "ytick.color: " .. h("muted"),
    "grid.color: " .. h("line"),
    "axes.prop_cycle: cycler('color', ['" .. table.concat({ h("moss"), h("sand"), h("rose"), h("teal"), h("sage") }, "', '") .. "'])",
  }, dir .. "/matplotlibrc")
  return dir
end

local function on_event(book, ev)
  local rec = ev.id and book.by_key[ev.id]
  if ev.ev == "ready" then
    book.display = ev.display
  elseif ev.ev == "status" then
    book.state = ev.state
  elseif ev.ev == "count" and rec then
    rec.count = ev.count
  elseif ev.ev == "output" and rec then
    local last = rec.outputs[#rec.outputs]
    local o = ev.output
    if last and o.output_type == "stream" and last.output_type == "stream" and last.name == o.name then
      last.text = M.carriage(text_of(last.text) .. o.text)
    else
      if o.output_type == "stream" then
        o.text = M.carriage(text_of(o.text))
      end
      table.insert(rec.outputs, o)
    end
  elseif ev.ev == "clear" and rec then
    rec.outputs = {}
  elseif ev.ev == "done" and rec then
    rec.took = ev.ns or (rec.running and vim.uv.hrtime() - rec.running)
    rec.running = nil
    vim.bo[book.buf].modified = true
  elseif ev.ev == "restarted" then
    for _, r in pairs(book.by_key) do
      r.running = nil
    end
  elseif ev.ev == "fatal" then
    book.state = "off"
    vim.notify("vvim notebook: " .. ev.message, vim.log.levels.ERROR)
  end
  schedule_render(book)
end

local bridge_source
local function start(book, python)
  local script = vim.fn.stdpath("cache") .. "/vvim/bridge.py"
  vim.fn.mkdir(vim.fn.fnamemodify(script, ":h"), "p")
  vim.fn.writefile(vim.split(bridge_source, "\n", { plain = true }), script)
  local env = {}
  if setting("notebook.plot_theme", true) and not vim.env.MATPLOTLIBRC then
    env.MATPLOTLIBRC = plot_style()
  end
  local partial = ""
  book.state = "starting"
  book.used = vim.uv.now()
  watch_idle()
  book.job = vim.fn.jobstart({ python, script, book.kernel, vim.fn.fnamemodify(book.path, ":p:h") }, {
    env = env,
    on_stdout = function(_, data)
      data[1] = partial .. data[1]
      partial = table.remove(data)
      for _, line in ipairs(data) do
        local ok, ev = pcall(vim.json.decode, line)
        if ok and type(ev) == "table" then
          book.used = vim.uv.now()
          on_event(book, ev)
        end
      end
    end,
    on_exit = function()
      book.job = nil
      if book.state ~= "off" then
        book.state = "off"
      end
      for _, r in pairs(book.by_key) do
        r.running = nil
      end
      schedule_render(book)
    end,
  })
  if book.job <= 0 then
    book.job = nil
    book.state = "off"
    vim.notify("vvim notebook: cannot run " .. python, vim.log.levels.ERROR)
  end
end

-- Lazy-load: a kernel with nothing run for plugins.idle_minutes stops (its variables go
-- with it); the next run starts a fresh one, as the first did.
local idle_timer
local function watch_idle()
  if idle_timer then
    return
  end
  idle_timer = vim.uv.new_timer()
  idle_timer:start(60000, 60000, vim.schedule_wrap(function()
    if not setting("plugins.lazy_load", true) then
      return
    end
    local minutes = setting("plugins.idle_minutes", 30)
    for _, book in pairs(books) do
      local running = false
      for _, r in pairs(book.by_key) do
        running = running or r.running ~= nil
      end
      if book.job and not running and vim.uv.now() - (book.used or 0) > minutes * 60000 then
        vim.fn.jobstop(book.job)
        vim.notify(("vvim notebook: kernel stopped after %d idle minutes (lazy-load); the next run starts a fresh one"):format(minutes))
      end
    end
  end))
end

local function send(book, msg)
  if book.job then
    vim.fn.chansend(book.job, vim.json.encode(msg) .. "\n")
  end
end

--- VVIM's answer to "python": the Python for this notebook's kernel. Cells run before
--- it came are sent now, or stop running when the kernel can't start.
function M.start(buf, python)
  local book = books[buf]
  if not book or book.job then
    return
  end
  start(book, python)
  for _, msg in ipairs(book.queue) do
    if book.job then
      send(book, msg)
    elseif book.by_key[msg.id] then
      book.by_key[msg.id].running = nil
    end
  end
  book.queue = {}
  schedule_render(book)
end

-- The clock on running cells.
local ticker
local function tick()
  if ticker then
    return
  end
  ticker = vim.uv.new_timer()
  ticker:start(500, 500, vim.schedule_wrap(function()
    local any = false
    for _, book in pairs(books) do
      for _, r in pairs(book.by_key) do
        if r.running then
          any = true
          schedule_render(book)
          break
        end
      end
    end
    if not any and ticker then
      ticker:stop()
      ticker:close()
      ticker = nil
    end
  end))
end

-- Cell actions --------------------------------------------------------------------------

local function current(book)
  local list, lines = cells(book)
  book.list = list
  local row = api.nvim_win_get_cursor(0)[1] - 1
  for i = #list, 1, -1 do
    if list[i].row <= row then
      return i, list, lines
    end
  end
  return 1, list, lines
end

local function go(c)
  api.nvim_win_set_cursor(0, { math.min(c.row + 2, c.last + 1), 0 })
end

local function insert(book, at_row, kind)
  local rec = new_rec(kind)
  api.nvim_buf_set_lines(book.buf, at_row, at_row, false, { header(kind), "" })
  local id = api.nvim_buf_set_extmark(book.buf, heads, at_row, 0, { invalidate = true })
  book.recs[id] = rec
  api.nvim_win_set_cursor(0, { at_row + 2, 0 })
end

function M.run(buf, advance)
  local book = books[buf]
  vim.cmd("stopinsert")
  local i, list, lines = current(book)
  local c = list[i]
  if not c then
    return
  end
  if c.rec.kind == "code" then
    local rec = c.rec
    rec.outputs, rec.count, rec.took, rec.running = {}, nil, nil, vim.uv.hrtime()
    local msg = { op = "execute", id = rec.key, code = source(lines, c) }
    book.used = vim.uv.now()
    if book.job then
      send(book, msg)
    else
      table.insert(book.queue, msg)
      if #book.queue == 1 then
        book.state = "starting"
        vvim.notify("python", buf, book.path)
      end
    end
    tick()
  end
  if advance then
    if list[i + 1] then
      go(list[i + 1])
    else
      insert(book, c.last + 1, "code")
    end
  end
  schedule_render(book)
end

local function cell_mode(buf, on)
  vim.b[buf].vvim_cell = on
  if on then
    api.nvim_echo({ { HINT, "VvimNbMuted" } }, false, {})
  end
  if books[buf] then
    M.status(books[buf])
  end
end

local actions = {
  j = function(book)
    local i, list = current(book)
    if list[i + 1] then
      go(list[i + 1])
    end
  end,
  k = function(book)
    local i, list = current(book)
    if list[i - 1] then
      go(list[i - 1])
    end
  end,
  a = function(book)
    local i, list = current(book)
    insert(book, list[i] and list[i].row or 0, "code")
  end,
  b = function(book)
    local i, list = current(book)
    insert(book, list[i] and list[i].last + 1 or 0, "code")
  end,
  dd = function(book)
    local i, list = current(book)
    local c = list[i]
    if c and #list > 1 then
      api.nvim_buf_set_lines(book.buf, c.row, c.last + 1, false, {})
    end
  end,
  m = function(book)
    local i, list = current(book)
    if list[i] then
      api.nvim_buf_set_lines(book.buf, list[i].row, list[i].row + 1, false, { header("markdown") })
    end
  end,
  y = function(book)
    local i, list = current(book)
    if list[i] then
      api.nvim_buf_set_lines(book.buf, list[i].row, list[i].row + 1, false, { header("code") })
    end
  end,
}

local function keys(buf)
  local o = function(desc)
    return { buffer = buf, desc = "Notebook: " .. desc }
  end
  vim.keymap.set({ "n", "i" }, "<S-CR>", function()
    M.run(buf, true)
  end, o("run cell, next"))
  vim.keymap.set({ "n", "i" }, "<C-CR>", function()
    M.run(buf, false)
  end, o("run cell"))
  vim.keymap.set("n", "<Esc>", function()
    cell_mode(buf, true)
  end, o("cell mode"))
  vim.keymap.set("n", "<CR>", function()
    if vim.b[buf].vvim_cell then
      cell_mode(buf, false)
    else
      api.nvim_feedkeys(vim.keycode("<CR>"), "n", false)
    end
  end, o("edit cell"))
  vim.keymap.set("n", "<C-c>", function()
    local book = books[buf]
    if book.job and book.state == "busy" then
      send(book, { op = "interrupt" })
    end
  end, o("interrupt the kernel"))
  for lhs, fn in pairs(actions) do
    vim.keymap.set("n", lhs, function()
      if not vim.b[buf].vvim_cell then
        return lhs
      end
      vim.schedule(function()
        fn(books[buf])
        schedule_render(books[buf])
      end)
      return ""
    end, vim.tbl_extend("force", o("cell " .. lhs), { expr = true }))
  end
end

-- Windows show the gutter while the notebook is in them, and get their own back after.
local OWN = { number = false, relativenumber = false, signcolumn = "no", foldcolumn = "0", conceallevel = 2, wrap = false, statuscolumn = "%{%v:lua.require'vvim.notebook'.column()%}" }

local function enter_window(book, win)
  book.saved[win] = book.saved[win] or {}
  for k, v in pairs(OWN) do
    if book.saved[win][k] == nil then
      book.saved[win][k] = vim.wo[win][k]
    end
    vim.wo[win][k] = v
  end
end

local function leave_window(book, win)
  for k, v in pairs(book.saved[win] or {}) do
    if api.nvim_win_is_valid(win) then
      vim.wo[win][k] = v
    end
  end
  book.saved[win] = nil
end

-- Reading and writing -------------------------------------------------------------------

local function raw(buf, path)
  local lines = vim.uv.fs_stat(path) and vim.fn.readfile(path) or {}
  api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.bo[buf].filetype = "json"
  vim.bo[buf].modified = false
end

function M.read(buf, path, bridge)
  bridge_source = bridge
  if books[buf] and books[buf].job then
    vim.fn.jobstop(books[buf].job)
  end
  if setting("notebook.enabled", true) == false then
    return raw(buf, path)
  end
  local nb
  if vim.uv.fs_stat(path) then
    local ok, decoded = pcall(vim.json.decode, table.concat(vim.fn.readfile(path, "b"), "\n"))
    if not ok or type(decoded) ~= "table" or type(decoded.cells) ~= "table" then
      vim.notify("vvim: " .. vim.fn.fnamemodify(path, ":t") .. " is not a notebook VVIM can read; showing its JSON", vim.log.levels.WARN)
      return raw(buf, path)
    end
    nb = decoded
  else
    nb = { nbformat = 4, nbformat_minor = 5, metadata = vim.empty_dict(), cells = { { cell_type = "code", source = "", metadata = vim.empty_dict(), outputs = {} } } }
  end
  local meta = type(nb.metadata) == "table" and nb.metadata or {}
  local spec = type(meta.kernelspec) == "table" and meta.kernelspec or {}
  local info = type(meta.language_info) == "table" and meta.language_info or {}
  local book = {
    buf = buf,
    path = path,
    nb = nb,
    recs = {},
    by_key = {},
    saved = {},
    queue = {},
    kernel = spec.name or "python3",
    lang = info.name or spec.language or "python",
    state = "off",
  }
  local lines, rows = {}, {}
  for _, cell in ipairs(nb.cells) do
    local rec = new_rec(cell.cell_type or "code")
    rec.id, rec.attachments = cell.id, cell.attachments
    rec.meta = cell.metadata or vim.empty_dict()
    rec.outputs = cell.outputs or {}
    rec.count = cell.execution_count ~= vim.NIL and cell.execution_count or nil
    table.insert(rows, { #lines, rec })
    table.insert(lines, header(rec.kind))
    vim.list_extend(lines, vim.split(text_of(cell.source), "\n", { plain = true }))
  end
  nb.cells = nil
  books[buf] = book
  api.nvim_buf_clear_namespace(buf, heads, 0, -1)
  local undolevels = vim.bo[buf].undolevels
  vim.bo[buf].undolevels = -1
  api.nvim_buf_set_lines(buf, 0, -1, false, lines)
  vim.bo[buf].undolevels = undolevels
  for _, r in ipairs(rows) do
    book.recs[api.nvim_buf_set_extmark(buf, heads, r[1], 0, { invalidate = true })] = r[2]
  end
  vim.bo[buf].modified = false
  vim.bo[buf].filetype = "notebook"
  -- The language's parser installs on first use, as for code files.
  if not pcall(vim.treesitter.start, buf, book.lang) then
    local ok, ts = pcall(require, "nvim-treesitter")
    if ok and ts.install then
      pcall(function()
        ts.install({ book.lang }):await(function()
          if api.nvim_buf_is_valid(buf) then
            pcall(vim.treesitter.start, buf, book.lang)
          end
        end)
      end)
    end
  end
  keys(buf)
  local group = api.nvim_create_augroup("vvim_notebook_" .. buf, { clear = true })
  api.nvim_create_autocmd({ "TextChanged", "TextChangedI" }, { group = group, buffer = buf, callback = function()
    schedule_render(book)
  end })
  local last_cell
  api.nvim_create_autocmd({ "CursorMoved", "CursorMovedI" }, { group = group, buffer = buf, callback = function()
    local cell = book.cell_at and book.cell_at[api.nvim_win_get_cursor(0)[1]]
    if cell ~= last_cell then
      last_cell = cell
      M.status(book)
      pcall(api.nvim__redraw, { win = api.nvim_get_current_win(), statuscolumn = true })
    end
  end })
  api.nvim_create_autocmd("InsertEnter", { group = group, buffer = buf, callback = function()
    if vim.b[buf].vvim_cell then
      cell_mode(buf, false)
    end
  end })
  api.nvim_create_autocmd("BufWinEnter", { group = group, buffer = buf, callback = function()
    enter_window(book, api.nvim_get_current_win())
    report_images()
  end })
  api.nvim_create_autocmd("BufWinLeave", { group = group, buffer = buf, callback = function()
    leave_window(book, vim.fn.bufwinid(buf))
    report_images()
  end })
  api.nvim_create_autocmd({ "BufWipeout", "BufDelete" }, { group = group, buffer = buf, callback = function()
    if book.job then
      vim.fn.jobstop(book.job)
    end
    books[buf] = nil
    report_images()
  end })
  api.nvim_create_autocmd("BufWriteCmd", { group = group, buffer = buf, callback = function(ev)
    M.write(buf, ev.match)
  end })
  enter_window(book, api.nvim_get_current_win())
  if api.nvim_get_current_buf() == buf then
    api.nvim_win_set_cursor(0, { math.min(2, #lines), 0 })
  end
  render(book)
end

local function random_id()
  return vim.fn.sha256(tostring(vim.uv.hrtime()) .. tostring(vim.uv.os_getpid())):sub(1, 8)
end

function M.write(buf, path)
  local book = books[buf]
  local list, lines = cells(book)
  local out = {}
  for _, c in ipairs(list) do
    local rec = c.rec
    local src = vim.list_slice(lines, c.row + 2, c.last + 1)
    for i = 1, #src - 1 do
      src[i] = src[i] .. "\n"
    end
    -- nbformat lists lines; a final "" adds nothing (an empty cell is []).
    if src[#src] == "" then
      table.remove(src)
    end
    local cell = { cell_type = rec.kind, metadata = rec.meta, source = src, attachments = rec.attachments }
    cell.id = rec.id or ((book.nb.nbformat or 4) * 100 + (book.nb.nbformat_minor or 0) >= 405 and random_id() or nil)
    rec.id = cell.id
    if rec.kind == "code" then
      cell.outputs, cell.execution_count = rec.outputs, rec.count or vim.NIL
    end
    table.insert(out, cell)
  end
  book.nb.cells = out
  local ok, text = pcall(vim.json.encode, book.nb, { indent = " ", sort_keys = true })
  book.nb.cells = nil
  if not ok then
    vim.notify("vvim notebook: cannot save: " .. text, vim.log.levels.ERROR)
    return
  end
  local tmp = path .. ".vvim-save"
  local f, err = io.open(tmp, "wb")
  if not f then
    vim.notify("vvim notebook: cannot save: " .. err, vim.log.levels.ERROR)
    return
  end
  f:write(text, "\n")
  f:close()
  local renamed, rerr = os.rename(tmp, path)
  if not renamed then
    vim.notify("vvim notebook: cannot save: " .. rerr, vim.log.levels.ERROR)
    return
  end
  -- `:w copy.ipynb` writes a copy; the buffer stays unsaved.
  if vim.fn.fnamemodify(path, ":p") == vim.fn.fnamemodify(api.nvim_buf_get_name(buf), ":p") then
    vim.bo[buf].modified = false
  end
  api.nvim_exec_autocmds("BufWritePost", { buffer = buf })
end

-- Colours for any colour scheme; theme.lua sets them for VVIM's own.
local function colours()
  local hl = function(name, spec)
    spec.default = true
    api.nvim_set_hl(0, name, spec)
  end
  hl("VvimNbCell", { link = "CursorLine" })
  hl("VvimNbRule", { link = "WinSeparator" })
  hl("VvimNbMuted", { link = "Comment" })
  hl("VvimNbRun", { link = "WarningMsg" })
  hl("VvimNbFocus", { link = "Function" })
  hl("VvimNbOut", { link = "Normal" })
  hl("VvimNbErr", { link = "DiagnosticError" })
  hl("VvimNbHeading", { link = "Title" })
  hl("VvimNbText", { link = "Normal" })
end
colours()
api.nvim_create_autocmd("ColorScheme", { callback = colours })
api.nvim_create_autocmd({ "WinScrolled", "WinResized", "TabEnter" }, { callback = function()
  report_images()
end })
api.nvim_create_autocmd("VimLeavePre", { callback = function()
  for _, book in pairs(books) do
    if book.job then
      vim.fn.jobstop(book.job)
    end
  end
end })

return M
