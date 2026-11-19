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
local HINT = "Shift+Enter run · Enter edit · a/b add · dd delete · m/y md/code · j/k move · Ctrl+C stop · 00 restart · K kernel · v variables"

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

--- An image file's pixel size, PNG, JPEG or GIF: enough to reserve its rows.
local function image_size(path)
  local f = io.open(path, "rb")
  if not f then
    return nil
  end
  local b = f:read(262144) or ""
  f:close()
  local w, h = png_size(b)
  if w then
    return w, h
  end
  if b:sub(1, 4) == "GIF8" and #b >= 10 then
    return b:byte(7) + b:byte(8) * 256, b:byte(9) + b:byte(10) * 256
  end
  if b:byte(1) == 0xFF and b:byte(2) == 0xD8 then
    local i = 3
    while i + 8 <= #b and b:byte(i) == 0xFF do
      local marker = b:byte(i + 1)
      if marker >= 0xC0 and marker <= 0xCF and marker ~= 0xC4 and marker ~= 0xC8 and marker ~= 0xCC then
        return b:byte(i + 7) * 256 + b:byte(i + 8), b:byte(i + 5) * 256 + b:byte(i + 6)
      end
      i = i + 2 + b:byte(i + 2) * 256 + b:byte(i + 3)
    end
  end
end

--- The first image a Markdown line shows (`![alt](src)`), as a file with its size: a
--- PNG attachment of the cell, or a file beside the notebook. Web images aren't fetched.
-- shortcut: one image per line and only PNG attachments; add more if notebooks need them.
local function markdown_image(book, rec, line)
  local src = line:match("!%[[^%]]*%]%(<?([^)%s>]+)")
  if not src or src:match("^%a+://") then
    return nil
  end
  local name = src:match("^attachment:(.+)")
  if name then
    local a = type(rec.attachments) == "table" and rec.attachments[name]
    return type(a) == "table" and a["image/png"] and plot_file(a["image/png"]) or nil
  end
  src = src:gsub("%%(%x%x)", function(hex)
    return string.char(tonumber(hex, 16))
  end)
  local path = src:sub(1, 1) == "/" and src or vim.fn.fnamemodify(book.path, ":p:h") .. "/" .. src
  local w, h = image_size(path)
  return w and { path = path, w = w, h = h }
end

local function image_rows(h)
  local cell_h = (vim.g.vvim_cell or {})[2] or 20
  return math.max(1, math.min(math.ceil(h / cell_h), setting("notebook.plot_rows", 16)))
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

local ENTITIES = { amp = "&", lt = "<", gt = ">", quot = '"', nbsp = " ", apos = "'" }

local function unhtml(s)
  s = s:gsub("<[^>]*>", ""):gsub("&(#?%w+);", function(e)
    local code = tonumber(e:match("^#(%d+)$") or "")
    return ENTITIES[e] or (code and vim.fn.nr2char(code)) or ("&" .. e .. ";")
  end)
  return vim.trim((s:gsub("%s+", " ")))
end

--- An HTML table (a pandas DataFrame's output) as rows of cell texts. `head`: a header
--- row (only <th>); `index`: a body row that starts with a <th> (the DataFrame's index).
--- colspan pads with empty cells after the text; rowspan leaves the cells below it empty,
--- as pandas shows a MultiIndex. With `limit`, only that many body rows are read and the
--- rest only counted (`rows.more`), so a huge DataFrame costs what is shown.
function M.html_table(html, limit)
  local body = html:match("<table.->(.-)</table>")
  if not body then
    return nil
  end
  local rows, carry, bodies, pos = {}, {}, 0, 1
  while true do
    local _, e, tr = body:find("<tr%f[%s>][^>]*>(.-)</tr>", pos)
    if not e then
      break
    end
    pos = e + 1
    local row = { head = true }
    local function carried()
      while carry[#row + 1] do
        local col = #row + 1
        table.insert(row, "")
        carry[col] = carry[col] > 1 and carry[col] - 1 or nil
      end
    end
    local own = 0
    for tag, attrs, cell in tr:gmatch("<(t[hd])(%f[%s>][^>]*)>(.-)</t[hd]>") do
      carried()
      own = own + 1
      if own == 1 and tag == "th" then
        row.index = true
      end
      row.head = row.head and tag == "th"
      local col = #row + 1
      table.insert(row, unhtml(cell))
      for _ = 2, tonumber(attrs:match("colspan=\"?(%d+)")) or 1 do
        table.insert(row, "")
      end
      local down = tonumber(attrs:match("rowspan=\"?(%d+)")) or 1
      if down > 1 then
        carry[col] = down - 1
      end
    end
    carried()
    if #row > 0 then
      row.index = row.index and not row.head
      table.insert(rows, row)
      bodies = bodies + (row.head and 0 or 1)
    end
    if limit and bodies >= limit then
      local more = 0
      while true do
        local at = body:find("<tr%f[%s>]", pos)
        if not at then
          break
        end
        more, pos = more + 1, at + 3
      end
      rows.more = more
      break
    end
  end
  return #rows > 0 and rows or nil
end

--- Table rows as virtual lines: columns padded, numbers and headers right-aligned, a rule
--- under the header, at most `limit` body rows.
function M.table_lines(rows, limit)
  local widths, width, shown, bodies = {}, vim.fn.strdisplaywidth, 0, rows.more or 0
  for _, row in ipairs(rows) do
    if not row.head then
      bodies, shown = bodies + 1, shown + 1
    end
    for c, cell in ipairs(row) do
      if row.head or shown <= limit then
        widths[c] = math.max(widths[c] or 0, width(cell))
      end
    end
  end
  local function number(cell)
    return cell:match("^[-+]?[%d.,]+[eE]?[-+]?%d*%%?$") ~= nil
  end
  local out, body, ruled = {}, 0, false
  for _, row in ipairs(rows) do
    if not row.head and not ruled and #out > 0 then
      local total = -2
      for _, w in ipairs(widths) do
        total = total + w + 2
      end
      table.insert(out, { { string.rep("─", total), "VvimNbRule" } })
      ruled = true
    end
    if not row.head then
      body = body + 1
      if body > limit then
        table.insert(out, { { ("… %d more rows"):format(bodies - limit), "VvimNbMuted" } })
        break
      end
    end
    local chunks = {}
    for c, w in ipairs(widths) do
      local cell = row[c] or ""
      local pad = string.rep(" ", w - width(cell))
      local hl = row.head and "VvimNbHeading" or (c == 1 and row.index) and "VvimNbMuted" or "VvimNbOut"
      table.insert(chunks, { (row.head or number(cell)) and pad .. cell or cell .. pad, hl })
      if c < #widths then
        table.insert(chunks, { "  ", "VvimNbOut" })
      end
    end
    table.insert(out, chunks)
  end
  -- Rows html_table only counted (`rows.more`) never reach the loop above.
  if shown <= limit and bodies > shown then
    table.insert(out, { { ("… %d more rows"):format(bodies - limit), "VvimNbMuted" } })
  end
  return out
end

--- Virtual-line `chunks` cut to the display columns [`off`, `off` + `width`).
-- shortcut: a chunk cut partway counts one column per character, so wide (CJK) cells can
-- shift by a column at the cut; cut by display width if such tables show up.
function M.cut(chunks, off, width)
  local out, col = {}, 0
  for _, c in ipairs(chunks) do
    local w = vim.fn.strdisplaywidth(c[1])
    local from, to = math.max(off - col, 0), math.min(off + width - col, w)
    if to > from then
      table.insert(out, (from == 0 and to == w) and c or { vim.fn.strcharpart(c[1], from, to - from), c[2] })
    end
    col = col + w
  end
  return out
end

--- Table `lines` wider than `view.width` columns: the part from `view.off`, and a
--- scrollbar row under it (the thumb is the shown part). Records how far it can scroll in `view.max`.
function M.hscroll_lines(lines, view)
  local total = 0
  for _, l in ipairs(lines) do
    local w = 0
    for _, c in ipairs(l) do
      w = w + vim.fn.strdisplaywidth(c[1])
    end
    total = math.max(total, w)
  end
  if not (view and view.width and view.width > 0) or total <= view.width then
    return lines
  end
  local room = total - view.width
  view.max = math.max(view.max or 0, room)
  local off = math.min(view.off or 0, room)
  local out = {}
  for _, l in ipairs(lines) do
    table.insert(out, M.cut(l, off, view.width))
  end
  local thumb = math.max(1, math.floor(view.width * view.width / total))
  local at = math.floor((view.width - thumb) * off / room + 0.5)
  -- No empty pieces: a row whose first piece is empty gets no indent (`transcript_output`).
  local bar = {}
  -- The thumb in the focus colour, as VVIM's own scrollbars (`chrome::scrollbar`).
  -- shortcut: drawn in text (a thin rule, a heavy thumb), so not the faint 6 px track; draw it in VVIM like the plots if that shows.
  for _, c in ipairs({ { string.rep("─", at), "VvimNbRule" }, { string.rep("━", thumb), "VvimNbFocus" }, { string.rep("─", view.width - thumb - at), "VvimNbRule" } }) do
    if c[1] ~= "" then
      table.insert(bar, c)
    end
  end
  table.insert(out, bar)
  return out
end

-- Markdown -------------------------------------------------------------------------------

local SYMBOLS = {
  alpha = "α", beta = "β", gamma = "γ", delta = "δ", epsilon = "ε", varepsilon = "ε", zeta = "ζ", eta = "η", theta = "θ", kappa = "κ", lambda = "λ", mu = "μ", nu = "ν", xi = "ξ", pi = "π", rho = "ρ", sigma = "σ", tau = "τ", phi = "φ", varphi = "φ", chi = "χ", psi = "ψ", omega = "ω",
  Gamma = "Γ", Delta = "Δ", Theta = "Θ", Lambda = "Λ", Xi = "Ξ", Pi = "Π", Sigma = "Σ", Phi = "Φ", Psi = "Ψ", Omega = "Ω",
  cdot = "·", times = "×", div = "÷", pm = "±", mp = "∓", le = "≤", leq = "≤", ge = "≥", geq = "≥", ne = "≠", neq = "≠", approx = "≈", equiv = "≡", sim = "∼", propto = "∝",
  infty = "∞", to = "→", rightarrow = "→", leftarrow = "←", Rightarrow = "⇒", iff = "⇔", sqrt = "√", sum = "∑", prod = "∏", int = "∫", partial = "∂", nabla = "∇",
  ["in"] = "∈", notin = "∉", subset = "⊂", cup = "∪", cap = "∩", forall = "∀", exists = "∃", emptyset = "∅", circ = "∘", degree = "°", ldots = "…", cdots = "⋯",
  quad = " ", qquad = " ", [","] = " ", [";"] = " ", ["!"] = "", ["\\"] = ";", ["{"] = "{", ["}"] = "}", left = "", right = "", mathrm = "", text = "", mathbf = "", mathit = "", operatorname = "", displaystyle = "",
  dots = "…", vdots = "⋮", ddots = "⋱", star = "⋆", ast = "∗", oplus = "⊕", otimes = "⊗", perp = "⊥", parallel = "∥", angle = "∠", hbar = "ℏ", ell = "ℓ", Re = "ℜ", Im = "ℑ", mapsto = "↦", implies = "⟹", gets = "←", uparrow = "↑", downarrow = "↓", leftrightarrow = "↔", cdotp = "·", bullet = "∙", setminus = "∖", subseteq = "⊆", supseteq = "⊇", supset = "⊃", ni = "∋", wedge = "∧", vee = "∨", neg = "¬", lnot = "¬", lceil = "⌈", rceil = "⌉", lfloor = "⌊", rfloor = "⌋", langle = "⟨", rangle = "⟩", ll = "≪", gg = "≫", simeq = "≃", cong = "≅", top = "⊤", varpi = "ϖ", upsilon = "υ", Upsilon = "Υ", iota = "ι", omicron = "ο",
}
-- \begin{env} / \end{env}: what they open and close with (a matrix inline: rows ; cells space).
local ENVS = { pmatrix = { "(", ")" }, bmatrix = { "[", "]" }, Bmatrix = { "{", "}" }, vmatrix = { "|", "|" }, Vmatrix = { "‖", "‖" }, matrix = { "", "" }, cases = { "{", "" }, aligned = { "", "" }, align = { "", "" }, ["align*"] = { "", "" }, array = { "", "" } }
local BLACKBOARD = { R = "ℝ", N = "ℕ", Z = "ℤ", Q = "ℚ", C = "ℂ", P = "ℙ", E = "𝔼" }
-- Shown as their names without the backslash.
local FUNCTIONS = { sin = true, cos = true, tan = true, log = true, ln = true, exp = true, max = true, min = true, lim = true, det = true, arg = true, sup = true, inf = true }
local SUPER = { ["0"] = "⁰", ["1"] = "¹", ["2"] = "²", ["3"] = "³", ["4"] = "⁴", ["5"] = "⁵", ["6"] = "⁶", ["7"] = "⁷", ["8"] = "⁸", ["9"] = "⁹", ["+"] = "⁺", ["-"] = "⁻", ["="] = "⁼", ["("] = "⁽", [")"] = "⁾", n = "ⁿ", i = "ⁱ", x = "ˣ", T = "ᵀ" }
local SUB = { ["0"] = "₀", ["1"] = "₁", ["2"] = "₂", ["3"] = "₃", ["4"] = "₄", ["5"] = "₅", ["6"] = "₆", ["7"] = "₇", ["8"] = "₈", ["9"] = "₉", ["+"] = "₊", ["-"] = "₋", ["="] = "₌", ["("] = "₍", [")"] = "₎", i = "ᵢ", j = "ⱼ", n = "ₙ", x = "ₓ", k = "ₖ", t = "ₜ" }

--- How a Markdown line shows: marks `{ from, to, conceal?, hl? }` (0-based byte columns,
--- `to` exclusive, never overlapping). Markers hide (`**`, backticks, `$`, link targets),
--- bullets become •, and TeX inside `$…$` becomes Unicode where a character exists.
--- `display`: the whole line is TeX (a line inside a `$$` block).
function M.markdown_marks(line, display)
  local marks, taken = {}, {}
  local function free(a, b)
    for i = a, b - 1 do
      if taken[i] then
        return false
      end
    end
    return true
  end
  local function mark(a, b, conceal, hl)
    for i = a, b - 1 do
      taken[i] = true
    end
    table.insert(marks, { a, b, conceal, hl })
  end
  local function span(a, b, hl)
    table.insert(marks, { a, b, nil, hl })
  end
  local bullet = not display and line:match("^%s*()[-*+] ")
  if bullet then
    mark(bullet - 1, bullet, "•")
  end
  for a, b in line:gmatch("()`[^`]+`()") do
    if free(a - 1, b - 1) then
      mark(a - 1, a, "")
      span(a, b - 2, "VvimNbCode")
      for i = a, b - 3 do
        taken[i] = true
      end
      mark(b - 2, b - 1, "")
    end
  end
  -- `open`: the width of the `$` or `$$` at each end (0 for a display block's line).
  local function math(a, b, open)
    if open > 0 then
      mark(a, a + open, "")
    end
    span(a + open, b - open, "VvimNbMath")
    local i = a + open
    local stop = b - open
    -- What each open `{` belongs to: \frac's parts become a/b, \sqrt's √(…).
    local braces, pending = {}, nil
    local function closing(at)
      local depth = 0
      for k = at, stop - 1 do
        local c = line:sub(k + 1, k + 1)
        depth = depth + (c == "{" and 1 or c == "}" and -1 or 0)
        if depth == 0 then
          return k
        end
      end
    end
    while i < stop do
      local ch = line:sub(i + 1, i + 1)
      local name = ch == "\\" and (line:sub(i + 2):match("^(%a+)") or line:sub(i + 2, i + 2))
      local env = name and (name == "begin" or name == "end") and line:sub(i + 2 + #name):match("^{(%a+%*?)}")
      local bb = name == "mathbb" and line:sub(i + 8):match("^{(%a)}")
      if env then
        local o, c = unpack(ENVS[env] or { "", "" })
        mark(i, i + 3 + #name + #env, name == "begin" and o or c)
        i = i + 3 + #name + #env
      elseif bb then
        mark(i, i + 10, BLACKBOARD[bb] or bb)
        i = i + 10
      elseif name == "frac" or name == "sqrt" then
        mark(i, i + 5, name == "sqrt" and "√" or "")
        pending = name
        i = i + 5
      elseif name and FUNCTIONS[name] then
        mark(i, i + 1, "")
        i = i + 1 + #name
      elseif name and name ~= "" and SYMBOLS[name] then
        mark(i, i + 1 + #name, SYMBOLS[name])
        i = i + 1 + #name
      elseif ch == "&" then
        mark(i, i + 1, " ")
        i = i + 1
      elseif ch == "^" or ch == "_" then
        local map = ch == "^" and SUPER or SUB
        local group = line:sub(i + 2):match("^{([^{}]*)}")
        local chars = group or line:sub(i + 2, i + 2)
        local ok = chars ~= "" and not chars:find("[^%w%+%-=()]") and vim.iter(vim.split(chars, "")):all(function(c)
          return map[c] ~= nil
        end)
        if ok then
          mark(i, i + (group and 2 or 1), "")
          for k = 1, #chars do
            local at = i + (group and 2 or 1) + k - 1
            mark(at, at + 1, map[chars:sub(k, k)])
          end
          if group then
            mark(i + 2 + #chars, i + 3 + #chars, "")
          end
          i = i + (group and 3 or 1) + #chars
        else
          i = i + 1
        end
      elseif ch == "{" then
        local kind = pending or "group"
        local close = closing(i)
        -- √x for one character, √(x + 1) for more.
        local wide = kind == "sqrt" and close and close - i > 2
        table.insert(braces, { kind = kind, wide = wide })
        pending = nil
        mark(i, i + 1, wide and "(" or "")
        i = i + 1
      elseif ch == "}" then
        local open = table.remove(braces) or { kind = "group" }
        if open.kind == "frac" and line:sub(i + 2, i + 2) == "{" then
          mark(i, i + 2, "/")
          table.insert(braces, { kind = "group" })
          i = i + 2
        else
          mark(i, i + 1, open.wide and ")" or "")
          i = i + 1
        end
      else
        i = i + 1
      end
    end
    if open > 0 then
      mark(b - open, b, "")
    end
  end
  if display then
    math(0, #line, 0)
    return marks
  end
  for a, b in line:gmatch("()%$%$.-%$%$()") do
    if free(a - 1, b - 1) then
      math(a - 1, b - 1, 2)
    end
  end
  for a, b in line:gmatch("()%$[^$]+%$()") do
    if free(a - 1, b - 1) then
      math(a - 1, b - 1, 1)
    end
  end
  -- An image shows its alt text (muted); the picture itself is drawn below the line.
  for a, b, c in line:gmatch("()!%[[^%]]*%]()%([^)]*%)()") do
    if free(a - 1, c - 1) then
      mark(a - 1, a + 1, "")
      span(a + 1, b - 2, "VvimNbMuted")
      mark(b - 2, c - 1, "")
    end
  end
  for a, b, c in line:gmatch("()%[[^%]]+%]()%([^)]*%)()") do
    if free(a - 1, c - 1) then
      mark(a - 1, a, "")
      span(a, b - 2, "VvimNbLink")
      mark(b - 2, c - 1, "")
    end
  end
  -- `find` from each start, not `gmatch`: a skipped match (inside a word, or one star of
  -- `**`) must not swallow the real one after it.
  local function emphasis(pattern, size, hl)
    local from = 1
    while true do
      local a, last = line:find(pattern, from)
      if not a then
        break
      end
      local b = last + 1
      local before, after = line:sub(a - 1, a - 1), line:sub(b, b)
      local word = size == 1 and (before:match("[%w*_]") or after:match("[%w*_]"))
      from = a + 1
      if not word and free(a - 1, b - 1) then
        from = b
        mark(a - 1, a - 1 + size, "")
        span(a - 1 + size, b - 1 - size, hl)
        for i = a - 1 + size, b - 2 - size do
          taken[i] = true
        end
        mark(b - 1 - size, b - 1, "")
      end
    end
  end
  emphasis("%*%*[^*]+%*%*", 2, "VvimNbBold")
  emphasis("__[^_]+__", 2, "VvimNbBold")
  emphasis("%*[^*%s][^*]-%*", 1, "VvimNbItalic")
  emphasis("_[^_%s][^_]-_", 1, "VvimNbItalic")
  return marks
end

--- How wide `line` shows once its `marks` conceal (display math is centred by it).
function M.shown_width(line, marks)
  local w = vim.fn.strdisplaywidth(line)
  for _, m in ipairs(marks) do
    if m[3] then
      w = w - vim.fn.strdisplaywidth(line:sub(m[1] + 1, m[2])) + vim.fn.strdisplaywidth(m[3])
    end
  end
  return w
end

--- An HTML output that is no table, as text: scripts and styles dropped, blocks and <br>
--- on their own lines, list items as bullets. "" when nothing readable is left (a
--- script-only widget), so the plain-text form shows instead.
function M.html_text(html)
  html = html:gsub("<!%-%-.-%-%->", ""):gsub("<script.-</script>", ""):gsub("<style.-</style>", "")
  html = html:gsub("%s+", " "):gsub("<li[^>]*>", "\n• "):gsub("<br%s*/?>", "\n"):gsub("</?[pP][^>]*>", "\n")
  html = html:gsub("</?div[^>]*>", "\n"):gsub("</?h%d[^>]*>", "\n"):gsub("</?[uo]l[^>]*>", "\n"):gsub("</?pre[^>]*>", "\n")
  local out = {}
  for line in html:gmatch("[^\n]+") do
    line = unhtml(line)
    if line ~= "" then
      table.insert(out, line)
    end
  end
  return table.concat(out, "\n")
end

-- Each output's table, parsed once: re-renders (cursor moves, edits) reuse it.
local parsed = setmetatable({}, { __mode = "k" })

--- An output as virtual lines (appended to `vl`); a plot reserves rows in `images`.
--- `view`: the cell's sideways scroll for tables wider than the window (`M.hscroll_lines`).
local function add_output(vl, images, anchor, o, view)
  local limit = setting("notebook.output_lines", 40)
  -- Walks only the lines shown and counts the rest: re-rendering a million-line output
  -- must not split it all each time.
  local function add_text(text, hl)
    local stop, at = #text - (text:sub(-1) == "\n" and 1 or 0), 1
    for _ = 1, limit do
      if at > stop and at > 1 then
        return
      end
      local nl = text:find("\n", at, true)
      local line = strip_ansi(text:sub(at, math.min(nl and nl - 1 or stop, stop)))
      if #line > 4000 then
        line = vim.fn.strcharpart(line, 0, 2000) .. " …"
      end
      table.insert(vl, { { line:gsub("\t", "    "), hl } })
      at = nl and nl + 1 or stop + 1
    end
    local more = 0
    while at <= stop do
      more = more + 1
      local nl = text:find("\n", at, true)
      at = nl and nl + 1 or stop + 1
    end
    if more > 0 then
      table.insert(vl, { { ("… %d more lines"):format(more), "VvimNbMuted" } })
    end
  end
  if o.output_type == "stream" then
    add_text(text_of(o.text), o.name == "stderr" and "VvimNbErr" or "VvimNbOut")
  elseif o.output_type == "error" then
    add_text(table.concat(o.traceback or { (o.ename or "") .. ": " .. (o.evalue or "") }, "\n"), "VvimNbErr")
  else
    local data = o.data or {}
    local png = data["image/png"] and setting("notebook.plots", true) and plot_file(data["image/png"])
    local grid, html_text
    if not png and data["text/html"] then
      local html = text_of(data["text/html"])
      local memo = parsed[data]
      if not memo or memo.limit ~= limit or memo.size ~= #html then
        memo = { limit = limit, size = #html, grid = M.html_table(html, limit) or false }
        memo.text = not memo.grid and M.html_text(html) or ""
        parsed[data] = memo
      end
      grid, html_text = memo.grid, memo.text
    end
    if png then
      local rows = image_rows(png.h)
      table.insert(images, { anchor = anchor, before = #vl, rows = rows, path = png.path, w = png.w, h = png.h })
      for _ = 1, rows do
        table.insert(vl, { { "", "" } })
      end
    elseif grid then
      vim.list_extend(vl, M.hscroll_lines(M.table_lines(grid, limit), view))
    elseif html_text and html_text ~= "" then
      add_text(html_text, "VvimNbOut")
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

--- Design 002 §12.2: a cell's result under its block. `● Out[n] · time` (or `● Error[n] ·
--- name`, `✳ Running…`), then the output after `⎿`, indented; or one summary line.
function M.transcript_output(book, c, rec)
  local n = rec.count and tostring(rec.count) or " "
  local took = rec.took and seconds(rec.took) or ""
  local vl, error = { { { "", "" } } }, nil
  for _, o in ipairs(rec.outputs) do
    if o.output_type == "error" then
      error = o.ename or "error"
    end
  end
  if rec.running then
    table.insert(vl, { { "✳ Running… ", "VvimNbRun" }, { "(" .. seconds(vim.uv.hrtime() - rec.running) .. " · cell [" .. n .. "])", "VvimNbMuted" } })
  elseif error then
    table.insert(vl, { { "● Error[" .. n .. "] · " .. error, "VvimNbErr" } })
  elseif #rec.outputs > 0 then
    table.insert(vl, { { "● ", "VvimNbOk" }, { "Out[" .. n .. "]" .. (took ~= "" and " · " .. took or ""), "VvimNbOut" } })
  else
    table.insert(vl, { { "Ran cell [" .. n .. "]" .. (took ~= "" and " in " .. took or "") .. " · no output", "VvimNbMuted" } })
  end
  local from = #vl
  local view = { width = book.table_width, off = book.hscroll[rec] }
  for _, o in ipairs(rec.outputs) do
    add_output(vl, book.images, c.last, o, view)
  end
  book.wide[rec] = view.max
  for k = from + 1, #vl do
    -- Image rows stay empty: VVIM draws the plot there.
    -- A table row with no cells has no first piece.
    if vl[k][1] and vl[k][1][1] ~= "" then
      table.insert(vl[k], 1, { k == from + 1 and "  ⎿ " or "    ", "VvimNbMuted" })
    end
  end
  api.nvim_buf_set_extmark(book.buf, ns, c.last, 0, { virt_lines = vl })
end

-- shortcut: every change redraws every cell's marks (and the run clock does twice a
-- second), fine up to a few hundred cells; redraw only the changed cells if big notebooks lag.
local function render(book)
  local buf = book.buf
  if not api.nvim_buf_is_valid(buf) then
    return
  end
  api.nvim_buf_clear_namespace(buf, ns, 0, -1)
  local list, lines = cells(book)
  book.list, book.cell_at, book.images, book.buttons = list, {}, {}, nil
  local lang = book.lang == "python" and "py" or book.lang
  local win = api.nvim_get_current_buf() == buf and api.nvim_get_current_win() or vim.fn.bufwinid(buf)
  local cursor = win ~= -1 and api.nvim_win_get_cursor(win)[1] - 1 or -1
  -- Boxes round code cells (design 004's mock) need the window's width.
  local info = win ~= -1 and vim.fn.getwininfo(win)[1]
  -- The vrex rice (design 002 §12) draws cells as a transcript: prompt blocks, no boxes.
  book.transcript = setting("rice", "default") == "vrex"
  book.boxed = not book.transcript and info and setting("notebook.boxes", true) and info.width > info.textoff + 4
  -- Columns a table output may take before it scrolls sideways (transcript outputs are indented 4).
  book.table_width = info and setting("notebook.table_scroll", true) and info.width - info.textoff - (book.transcript and 4 or 0) - 1 or nil
  book.hscroll = book.hscroll or setmetatable({}, { __mode = "k" })
  book.wide = {}
  local plots = setting("notebook.plots", true)
  for i, c in ipairs(list) do
    local rec = c.rec
    for row = c.row, c.last do
      book.cell_at[row + 1] = i
    end
    local here = cursor >= c.row and cursor <= c.last
    local label = rec.kind == "code" and lang or rec.kind == "markdown" and "md" or rec.kind
    local right = { { label, "VvimNbMuted" } }
    if rec.running then
      right = { { "running " .. seconds(vim.uv.hrtime() - rec.running) .. "  ", "VvimNbRun" }, { label, "VvimNbMuted" } }
    elseif rec.took then
      right = { { seconds(rec.took) .. "  ", "VvimNbMuted" }, { label, "VvimNbMuted" } }
    end
    if book.transcript then
      right = rec.running and { { "✳ running " .. seconds(vim.uv.hrtime() - rec.running), "VvimNbRun" } } or {}
    end
    if here then
      -- The cursor's cell gets clickable buttons (design 004's notebook mock).
      local buttons = { { "▶ run", book.transcript and "VvimNbOk" or "VvimNbButton", "run" }, { "+ below", "VvimNbButton", "below" }, { "×", "VvimNbButton", "delete" } }
      if book.transcript then
        -- Design 002 §12.2's cell action row.
        buttons = {
          { "▶ run", "VvimNbOk", "run" }, { "↑", "VvimNbButton", "up" }, { "↓", "VvimNbButton", "down" },
          { "+ above", "VvimNbButton", "above" }, { "+ below", "VvimNbButton", "below" },
          { (rec.kind == "code" and "code" or "md") .. " ⌄", "VvimNbButton", "kind" }, { "×", "VvimNbButton", "delete" },
        }
      end
      if rec.kind ~= "code" then
        table.remove(buttons, 1)
      end
      local chunks, actions = {}, {}
      for _, b in ipairs(buttons) do
        table.insert(chunks, { b[1], b[2] })
        table.insert(actions, b[3])
        table.insert(chunks, { "   ", "VvimNbMuted" })
        table.insert(actions, false)
      end
      vim.list_extend(chunks, right)
      for _ = 1, #right do
        table.insert(actions, false)
      end
      right = chunks
      book.buttons = { row = c.row, chunks = chunks, actions = actions }
    end
    local boxed = book.boxed and rec.kind == "code"
    local edge = here and "VvimNbBoxFocus" or "VvimNbBox"
    if boxed then
      table.insert(right, { "─╮", edge })
      if book.buttons and book.buttons.row == c.row then
        table.insert(book.buttons.actions, false)
      end
    end
    local rule = { { string.rep("─", 500), boxed and edge or "VvimNbRule" } }
    if book.transcript then
      -- The header row: blank, or `cell [n]` over the focused cell (design 002 §12.2).
      local name = here and rec.kind == "code" and ("cell [" .. (rec.count and tostring(rec.count) or " ") .. "]") or ""
      rule = { { name, "VvimNbMuted" }, { string.rep(" ", 500), "VvimNbText" } }
    end
    api.nvim_buf_set_extmark(buf, ns, c.row, 0, { virt_text = rule, virt_text_pos = "overlay", priority = 300 })
    api.nvim_buf_set_extmark(buf, ns, c.row, 0, { virt_text = right, virt_text_pos = "right_align", priority = 310 })
    local in_math = false
    for row = c.row + 1, c.last do
      if rec.kind == "markdown" then
        local hashes = lines[row + 1]:match("^#+ ")
        if hashes then
          api.nvim_buf_set_extmark(buf, ns, row, 0, { end_col = #hashes, conceal = "" })
        end
        api.nvim_buf_set_extmark(buf, ns, row, 0, { end_row = row + 1, hl_group = hashes and "VvimNbHeading" or "VvimNbText", priority = 250 })
        -- Rendered unless the cursor is in the cell, so editing shows the Markdown as typed.
        -- vrex: only while typing in it (design 002 §12.2), so going there (the sidebar's
        -- outline) doesn't turn the text raw.
        if not here or (book.transcript and not book.inserting) then
          -- `$$` alone on a line opens and closes display math: the lines between are TeX,
          -- centred, and the fences hide. shortcut: a fence sharing its line with the
          -- formula's first or last part isn't a fence; handle it if notebooks use it.
          local text = lines[row + 1]
          local fence = vim.trim(text) == "$$"
          local display = in_math and not fence
          local marks = fence and { { 0, #text, "" } } or M.markdown_marks(text, display)
          if fence then
            in_math = not in_math
          end
          for _, m in ipairs(marks) do
            pcall(api.nvim_buf_set_extmark, buf, ns, row, m[1], { end_col = m[2], conceal = m[3], hl_group = m[4], priority = 260 })
          end
          if info and (display or text:match("^%s*%$%$.+%$%$%s*$")) then
            local pad = math.floor((info.width - info.textoff - M.shown_width(text, marks)) / 2)
            if pad > 0 then
              api.nvim_buf_set_extmark(buf, ns, row, 0, { virt_text = { { string.rep(" ", pad), "VvimNbText" } }, virt_text_pos = "inline" })
            end
          end
          local image = plots and markdown_image(book, rec, lines[row + 1])
          if image then
            local rows = image_rows(image.h)
            table.insert(book.images, { anchor = row, before = 0, rows = rows, path = image.path, w = image.w, h = image.h })
            local vl = {}
            for _ = 1, rows do
              table.insert(vl, { { "", "" } })
            end
            api.nvim_buf_set_extmark(buf, ns, row, 0, { virt_lines = vl })
          end
        end
      elseif rec.kind == "code" then
        local block = book.transcript and (here and "VvimNbBlockFocus" or "VvimNbBlock") or "VvimNbCell"
        api.nvim_buf_set_extmark(buf, ns, row, 0, { line_hl_group = block, priority = 50 })
        if boxed then
          api.nvim_buf_set_extmark(buf, ns, row, 0, { virt_text = { { "│", edge } }, virt_text_pos = "right_align", priority = 300 })
        end
      end
    end
    if book.transcript and rec.kind == "code" and (#rec.outputs > 0 or rec.running or rec.count) then
      M.transcript_output(book, c, rec)
    elseif rec.kind == "code" and #rec.outputs > 0 then
      local vl = { { { "", "" } } }
      local first = #book.images
      local view = { width = book.table_width, off = book.hscroll[rec] }
      for _, o in ipairs(rec.outputs) do
        add_output(vl, book.images, c.last, o, view)
      end
      book.wide[rec] = view.max
      for k = first + 1, boxed and #book.images or 0 do
        book.images[k].before = book.images[k].before + 1
      end
      api.nvim_buf_set_extmark(buf, ns, c.last, 0, { virt_lines = vl })
    end
    if boxed then
      -- Its own extmark, made after the outputs' (Neovim draws a row's virtual lines
      -- newest first), so it is drawn first: it starts in the gutter (leftcol) to close
      -- the left edge the gutter draws.
      local w = info.width - info.textoff - 1
      api.nvim_buf_set_extmark(buf, ns, c.last, 0, { virt_lines = { { { string.rep(" ", info.textoff - 1) .. "╰" .. string.rep("─", w) .. "╯", edge } } }, virt_lines_leftcol = true })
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
  local boxed = book.boxed and c and c.rec.kind == "code"
  local edge = (here and "%#VvimNbBoxFocus#" or "%#VvimNbBox#")
  if book.transcript then
    -- A prompt block's left edge: `❯` on its first row, the block's colour below.
    if vim.v.virtnum ~= 0 or not c or c.rec.kind ~= "code" or lnum == c.row + 1 then
      return string.rep(" ", 7)
    end
    local hl = here and "%#VvimNbPromptFocus#" or "%#VvimNbPrompt#"
    return "%#Normal#    " .. hl .. (lnum == c.row + 2 and " ❯ " or "   ") .. "%*"
  end
  if vim.v.virtnum ~= 0 or not c or c.row + 1 ~= lnum or c.rec.kind ~= "code" then
    -- A boxed code cell's source rows: the box's left edge ends the gutter.
    local side = boxed and vim.v.virtnum == 0 and edge .. "│%*" or " "
    return bar .. string.rep(" ", 5) .. side
  end
  local rec = c.rec
  local label = rec.running and "[*]" or "[" .. (rec.count and tostring(rec.count) or " ") .. "]"
  return bar .. (rec.running and "%#VvimNbRun#" or "%#VvimNbMuted#") .. (boxed and ("%4s "):format(label) .. edge .. "╭" or ("%5s "):format(label)) .. "%*"
end

--- What VVIM's statusline shows: kernel, its state, cell n/m, CELL mode.
function M.status(book)
  local buf = book.buf
  local row = 1
  local win = vim.fn.bufwinid(buf)
  if win ~= -1 then
    row = api.nvim_win_get_cursor(win)[1]
  end
  -- The Markdown headings, for the vrex sidebar's outline (design 002 §5.3): { row, text }.
  local outline = {}
  if book.list then
    for _, c in ipairs(book.list) do
      if c.rec.kind == "markdown" then
        for _, line in ipairs(api.nvim_buf_get_lines(buf, c.row + 1, c.last + 1, false)) do
          local hashes, text = line:match("^(#+)%s+(.+)")
          if hashes then
            table.insert(outline, { c.row + 1, string.rep("  ", #hashes - 1) .. text })
          end
        end
      end
    end
  end
  vim.b[buf].vvim_nb = {
    outline = outline,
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
  elseif (ev.ev == "complete" or ev.ev == "variables" or ev.ev == "debug") and book.asks[ev.id] then
    local ask = book.asks[ev.id]
    book.asks[ev.id] = nil
    ask(ev)
    return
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
local watch_idle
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
  local job
  job = vim.fn.jobstart({ python, script, book.kernel, vim.fn.fnamemodify(book.path, ":p:h") }, {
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
      -- A kernel switch starts the next bridge before this one has exited.
      if book.job ~= job then
        return
      end
      book.job = nil
      book.asks = {}
      if book.state ~= "off" then
        book.state = "off"
      end
      for _, r in pairs(book.by_key) do
        r.running = nil
      end
      schedule_render(book)
    end,
  })
  book.job = job
  if book.job <= 0 then
    book.job = nil
    book.state = "off"
    vim.notify("vvim notebook: cannot run " .. python, vim.log.levels.ERROR)
  end
end

-- Lazy-load: a kernel with nothing run for plugins.idle_minutes stops (its variables go
-- with it); the next run starts a fresh one, as the first did.
local idle_timer
watch_idle = function()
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
  if not book then
    return
  end
  book.python = python
  if book.want_kernels then
    book.want_kernels = nil
    M.kernels(buf)
    if #book.queue == 0 then
      book.state = "off"
      return M.status(book)
    end
  end
  if book.job then
    return
  end
  start(book, python)
  if book.debug_wanted then
    book.debug_wanted = nil
    M.debug(buf)
  end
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

local LIST_KERNELS = [[
import json
from jupyter_client.kernelspec import KernelSpecManager
print(json.dumps({n: s["spec"] for n, s in KernelSpecManager().get_all_specs().items()}))]]

--- The kernel picker: the installed kernels of the notebook's Python, shown by VVIM as a
--- menu (`kernels`); the pick comes back through `set_kernel`.
function M.kernels(buf)
  local book = books[buf]
  if not book.python then
    book.want_kernels = true
    vvim.notify("python", buf, book.path)
    return
  end
  vim.system({ book.python, "-c", LIST_KERNELS }, { text = true }, vim.schedule_wrap(function(r)
    local ok, specs = pcall(vim.json.decode, r.stdout or "")
    if r.code ~= 0 or not ok or type(specs) ~= "table" then
      vim.notify("vvim notebook: no Jupyter kernels found for " .. book.python .. " (pip install jupyter_client ipykernel)", vim.log.levels.ERROR)
      return
    end
    book.specs = specs
    local names = vim.tbl_keys(specs)
    table.sort(names)
    vvim.notify("kernels", buf, vim.tbl_map(function(n)
      return { n, specs[n].display_name or n, n == book.kernel }
    end, names))
  end))
end

--- Switches the notebook to kernel `name`: kept in its metadata, and a running kernel is
--- replaced (its variables go with it).
function M.set_kernel(buf, name)
  local book = books[buf]
  local spec = book and book.specs and book.specs[name]
  if not spec or name == book.kernel then
    return
  end
  book.kernel, book.display = name, spec.display_name
  book.lang = spec.language or book.lang
  if type(book.nb.metadata) ~= "table" or vim.tbl_isempty(book.nb.metadata) then
    book.nb.metadata = vim.empty_dict()
  end
  book.nb.metadata.kernelspec = { name = name, display_name = spec.display_name or name, language = spec.language }
  vim.bo[buf].modified = true
  if book.job then
    local old = book.job
    book.job = nil
    vim.fn.jobstop(old)
    start(book, book.python)
  end
  schedule_render(book)
end

local next_ask = 0

--- Asks the running kernel (`op`: complete, variables); `done` gets the bridge's answer.
--- Returns the ask's id, or nil without a kernel (nothing starts one just to ask).
local function ask(book, msg, done)
  if not book.job then
    return nil
  end
  next_ask = next_ask + 1
  msg.id = next_ask
  book.asks[next_ask] = done
  send(book, msg)
  return next_ask
end

local KINDS = { ["function"] = 3, method = 2, class = 7, module = 9, instance = 6, statement = 6, param = 6, keyword = 14, path = 17, property = 10 }

--- Completion from the kernel at `cursor` ({row, col}: 1-based row, byte column), as
--- LSP items for blink.cmp; `done({})` without a kernel. Returns a cancel function.
-- shortcut: columns are counted in characters as Jupyter does and used as bytes, so a
-- non-ASCII character before the cursor on its line shifts the replaced range; convert
-- with vim.str_byteindex if that shows up.
function M.complete(buf, cursor, done)
  local book = books[buf]
  if not book then
    done({})
    return function() end
  end
  local list, lines = cells(book)
  local row, col = cursor[1] - 1, cursor[2]
  local c
  for _, cell in ipairs(list) do
    if cell.row < row and row <= cell.last and cell.rec.kind == "code" then
      c = cell
    end
  end
  if not c then
    done({})
    return function() end
  end
  local before = vim.list_slice(lines, c.row + 2, row)
  table.insert(before, lines[row + 1]:sub(1, col))
  local pos = vim.fn.strchars(table.concat(before, "\n"))
  local cancelled = false
  local id = ask(book, { op = "complete", code = source(lines, c), pos = pos }, function(ev)
    if cancelled then
      return
    end
    local from = col - (pos - ev.start)
    local to = col + (ev["end"] - pos)
    done(vim.tbl_map(function(item)
      return {
        label = item[1],
        kind = KINDS[item[2]] or 1,
        textEdit = { newText = item[1], range = { start = { line = row, character = math.max(0, from) }, ["end"] = { line = row, character = math.max(col, to) } } },
      }
    end, ev.items or {}))
  end)
  if not id then
    done({})
  end
  return function()
    cancelled = true
  end
end

--- The variables view (CELL mode v): the kernel's variables, shown by VVIM (`variables`).
function M.variables(buf)
  local book = books[buf]
  local asked = ask(book, { op = "variables" }, function(ev)
    vvim.notify("variables", buf, ev.rows or {})
  end)
  if not asked then
    vim.notify("vvim notebook: no kernel is running; Shift+Enter starts one")
  end
end

--- Restarts the kernel (CELL mode 00): variables go, outputs stay.
function M.restart(buf)
  local book = books[buf]
  if not book.job then
    vim.notify("vvim notebook: no kernel is running; Shift+Enter starts one")
    return
  end
  book.state = "restarting"
  send(book, { op = "restart" })
  M.status(book)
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

--- A variable picked in the view: a new cell below the current one that shows it in full.
function M.inspect(buf, name)
  local book = books[buf]
  if not book or vim.fn.bufwinid(buf) == -1 then
    return
  end
  api.nvim_set_current_win(vim.fn.bufwinid(buf))
  local i, list = current(book)
  insert(book, list[i] and list[i].last + 1 or 0, "code")
  api.nvim_set_current_line(name)
  M.run(buf, false)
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

--- F5 in a notebook: the kernel's debugger listens (starting the kernel first when it is
--- off), every code cell is written where the kernel compiles it, and VVIM gets the port
--- and, per cell, `{ file, first buffer line, lines }` to map breakpoints and frames
--- (`nb_debug`). VVIM attaches, then runs the cell under the cursor.
function M.debug(buf)
  local book = books[buf]
  if not book then
    return
  end
  if not book.job then
    book.debug_wanted = true
    if book.state ~= "starting" then
      book.state = "starting"
      vvim.notify("python", buf, book.path)
      M.status(book)
    end
    return
  end
  local list, codes, spans = cells(book), {}, {}
  local lines = api.nvim_buf_get_lines(buf, 0, -1, false)
  for _, c in ipairs(list) do
    if c.rec.kind == "code" and c.last > c.row then
      table.insert(codes, source(lines, c))
      table.insert(spans, { c.row + 2, c.last - c.row })
    end
  end
  book.used = vim.uv.now()
  ask(book, { op = "debug", codes = codes }, function(ev)
    if ev.error then
      return vvim.notify("nb_debug", buf, book.path, 0, {}, ev.error)
    end
    local map = {}
    for i, path in ipairs(ev.paths or {}) do
      map[i] = { path, spans[i][1], spans[i][2] }
    end
    vvim.notify("nb_debug", buf, book.path, ev.port, map, "")
  end)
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
  ["00"] = function(book)
    M.restart(book.buf)
  end,
  K = function(book)
    M.kernels(book.buf)
  end,
  v = function(book)
    M.variables(book.buf)
  end,
}

--- A header button (`render`'s `book.buttons`) on the cell whose header is `row`.
--- Swaps two neighbouring cells (`a` above `b`), keeping each one's record (and outputs):
--- their header marks are dropped and made again at the new rows. Returns `a`'s new row.
local function swap(book, a, b)
  local buf = book.buf
  for _, row in ipairs({ a.row, b.row }) do
    for _, m in ipairs(api.nvim_buf_get_extmarks(buf, heads, { row, 0 }, { row, 0 }, {})) do
      api.nvim_buf_del_extmark(buf, heads, m[1])
    end
  end
  local la = api.nvim_buf_get_lines(buf, a.row, a.last + 1, false)
  local lb = api.nvim_buf_get_lines(buf, b.row, b.last + 1, false)
  api.nvim_buf_set_lines(buf, a.row, b.last + 1, false, vim.list_extend(vim.list_extend({}, lb), la))
  book.recs[api.nvim_buf_set_extmark(buf, heads, a.row, 0, { invalidate = true })] = b.rec
  book.recs[api.nvim_buf_set_extmark(buf, heads, a.row + #lb, 0, { invalidate = true })] = a.rec
  return a.row + #lb
end

local function press(book, row, action)
  local list = cells(book)
  for i, c in ipairs(list) do
    if c.row == row then
      if action == "up" and i > 1 then
        swap(book, list[i - 1], c)
        go(cells(book)[i - 1])
      elseif action == "down" and i < #list then
        swap(book, c, list[i + 1])
        go(cells(book)[i + 1])
      elseif action == "above" then
        insert(book, c.row, "code")
      elseif action == "kind" then
        -- The header's text alone changes, so its mark (and the cell's record) stays.
        local old = api.nvim_buf_get_lines(book.buf, c.row, c.row + 1, false)[1]
        api.nvim_buf_set_text(book.buf, c.row, 0, c.row, #old, { header(c.rec.kind == "code" and "markdown" or "code") })
      elseif action == "run" then
        go(c)
        M.run(book.buf, false)
      elseif action == "below" then
        insert(book, c.last + 1, "code")
      elseif action == "delete" and #list > 1 then
        api.nvim_buf_set_lines(book.buf, c.row, c.last + 1, false, {})
        local next = cells(book)[math.min(i, #list - 1)]
        if next then
          go(next)
        end
      end
      return schedule_render(book)
    end
  end
end

--- The vrex notebook toolbar (design 002 §12.1): `run_all`, `interrupt`, `restart`,
--- `clear` (outputs), `code` / `markdown` (a new cell at the end), `kernel` (the picker).
function M.toolbar(buf, action)
  local book = books[buf]
  if not book then
    return
  end
  local list = cells(book)
  if action == "run_all" then
    for _, c in ipairs(list) do
      if c.rec.kind == "code" then
        go(c)
        M.run(buf, false)
      end
    end
  elseif action == "interrupt" and book.job and book.state == "busy" then
    send(book, { op = "interrupt" })
  elseif action == "restart" then
    M.restart(buf)
  elseif action == "clear" then
    for _, c in ipairs(list) do
      c.rec.outputs, c.rec.count, c.rec.took = {}, nil, nil
    end
    -- The file still has them until it is saved.
    vim.bo[buf].modified = true
    schedule_render(book)
  elseif action == "code" or action == "markdown" then
    insert(book, list[#list] and list[#list].last + 1 or 0, action)
    schedule_render(book)
  elseif action == "kernel" then
    M.kernels(buf)
  end
end

--- A cell button's action (`run`, `up`, `down`, `above`, `below`, `kind`, `delete`) on the
--- cell whose header is `row`.
function M.cell_action(buf, row, action)
  if books[buf] then
    press(books[buf], row, action)
  end
end

--- Scrolls the wide table of the cell at buffer line `line` (1-based) `cols` columns
--- sideways; `false` when it has none. A row of output (virtual lines) can report the
--- line after its cell, so the cell above is tried too.
function M.hscroll(buf, line, cols)
  local book = books[buf]
  if not (book and book.wide) then
    return false
  end
  for _, l in ipairs({ line, line - 1 }) do
    local c = book.list[book.cell_at[l] or 0]
    local max = c and book.wide[c.rec]
    if max then
      book.hscroll[c.rec] = math.max(0, math.min((book.hscroll[c.rec] or 0) + cols, max))
      schedule_render(book)
      return true
    end
  end
  return false
end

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
  vim.keymap.set({ "n", "i" }, "<LeftMouse>", function()
    local book, m = books[buf], vim.fn.getmousepos()
    local b = book and book.buttons
    if b and m.winid ~= 0 and api.nvim_win_get_buf(m.winid) == buf and m.line == b.row + 1 then
      -- right_align text ends at the window's last column.
      local from_right = vim.fn.getwininfo(m.winid)[1].width - m.wincol
      local x = 0
      for i = #b.chunks, 1, -1 do
        local w = vim.fn.strdisplaywidth(b.chunks[i][1])
        if from_right >= x and from_right < x + w then
          if b.actions[i] then
            vim.schedule(function()
              press(book, b.row, b.actions[i])
            end)
            return ""
          end
          break
        end
        x = x + w
      end
    end
    return "<LeftMouse>"
  end, vim.tbl_extend("force", o("cell buttons"), { expr = true }))
  -- The sideways wheel (or Shift+wheel) over a cell whose table is wider than the window
  -- scrolls that table; elsewhere the key does what it always does.
  for lhs, cols in pairs({ ["<ScrollWheelRight>"] = 6, ["<ScrollWheelLeft>"] = -6, ["<S-ScrollWheelDown>"] = 6, ["<S-ScrollWheelUp>"] = -6 }) do
    vim.keymap.set({ "n", "i" }, lhs, function()
      local m = vim.fn.getmousepos()
      if m.winid ~= 0 and api.nvim_win_get_buf(m.winid) == buf and M.hscroll(buf, m.line, cols) then
        return ""
      end
      return lhs
    end, vim.tbl_extend("force", o("scroll a wide table"), { expr = true }))
  end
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
local OWN = { number = false, relativenumber = false, signcolumn = "no", foldcolumn = "0", conceallevel = 2, concealcursor = "nc", wrap = false, statuscolumn = "%{%v:lua.require'vvim.notebook'.column()%}" }

-- Local values only (`:setlocal`): `vim.wo` also set the window's own default, which the
-- next file opened there copied, so it had no line numbers (BufWinLeave doesn't come while
-- the notebook is still shown in another window).
local function enter_window(book, win)
  book.saved[win] = book.saved[win] or {}
  for k, v in pairs(OWN) do
    if book.saved[win][k] == nil then
      book.saved[win][k] = api.nvim_get_option_value(k, { scope = "local", win = win })
    end
    api.nvim_set_option_value(k, v, { scope = "local", win = win })
  end
end

local function leave_window(book, win)
  for k, v in pairs(book.saved[win] or {}) do
    if api.nvim_win_is_valid(win) then
      api.nvim_set_option_value(k, v, { scope = "local", win = win })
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
    asks = {},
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
      schedule_render(book)
      M.status(book)
      pcall(api.nvim__redraw, { win = api.nvim_get_current_win(), statuscolumn = true })
    end
  end })
  api.nvim_create_autocmd("InsertEnter", { group = group, buffer = buf, callback = function()
    if vim.b[buf].vvim_cell then
      cell_mode(buf, false)
    end
    book.inserting = true
    schedule_render(book)
  end })
  api.nvim_create_autocmd("InsertLeave", { group = group, buffer = buf, callback = function()
    book.inserting = false
    schedule_render(book)
  end })
  api.nvim_create_autocmd("BufWinEnter", { group = group, buffer = buf, callback = function()
    enter_window(book, api.nvim_get_current_win())
    report_images()
  end })
  api.nvim_create_autocmd("BufWinLeave", { group = group, buffer = buf, callback = function()
    -- The window it leaves is the current one; `bufwinid` is the first showing it.
    local win = api.nvim_get_current_win()
    leave_window(book, api.nvim_win_get_buf(win) == buf and win or vim.fn.bufwinid(buf))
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
  hl("VvimNbButton", { link = "Function" })
  hl("VvimNbBox", { link = "WinSeparator" })
  hl("VvimNbBoxFocus", { link = "FloatBorder" })
  hl("VvimNbCode", { link = "String" })
  hl("VvimNbMath", { link = "Special" })
  hl("VvimNbLink", { link = "Underlined" })
  hl("VvimNbBold", { bold = true })
  hl("VvimNbItalic", { italic = true })
  hl("VvimNbBlock", { link = "CursorLine" })
  hl("VvimNbBlockFocus", { link = "Visual" })
  hl("VvimNbPrompt", { link = "CursorLine" })
  hl("VvimNbPromptFocus", { link = "Visual" })
  hl("VvimNbOk", { link = "DiagnosticOk" })
end
colours()
api.nvim_create_autocmd("ColorScheme", { callback = colours })
api.nvim_create_autocmd({ "WinScrolled", "WinResized", "TabEnter" }, { callback = function(ev)
  -- Box edges are as wide as the window.
  if ev.event == "WinResized" then
    for _, book in pairs(books) do
      if vim.fn.bufwinid(book.buf) ~= -1 then
        schedule_render(book)
      end
    end
  end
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
