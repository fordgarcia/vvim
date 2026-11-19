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

-- Moving a cell up keeps its id and its outputs with it.
local heads = {}
for i, l in ipairs(vim.api.nvim_buf_get_lines(buf, 0, -1, false)) do
  if l:match("^# %%%%") then
    table.insert(heads, i - 1)
  end
end
local was = cells(path)
nb.cell_action(buf, heads[3], "up")
nb.write(buf, path)
local moved = cells(path)
assert(moved[2].id == was[3].id and moved[3].id == was[2].id, "cells 2 and 3 didn't swap")
assert(vim.deep_equal(moved[2].outputs, was[3].outputs), "the moved cell lost its outputs")

assert(nb.carriage("10%\r50%\r100%\ndone") == "100%\ndone")
assert(nb.carriage("a\r") == "a\r")

-- pandas' HTML: header row, index cells muted, numbers right-aligned under a rule.
local rows = nb.html_table([[<div><style scoped>.x{}</style><table border="1" class="dataframe">
<thead><tr style="text-align: right;"><th></th><th>t</th><th>name</th></tr></thead>
<tbody><tr><th>0</th><td>0.5</td><td>a &amp; b</td></tr><tr><th>1</th><td>12.25</td><td>c</td></tr></tbody></table>
<p>2 rows × 2 columns</p></div>]])
assert(#rows == 3 and rows[1].head and rows[2].index and rows[2][3] == "a & b", vim.inspect(rows))
local shown = vim.tbl_map(function(l)
  return table.concat(vim.tbl_map(function(c)
    return c[1]
  end, l))
end, nb.table_lines(rows, 1))
assert(vim.deep_equal(shown, { "     t   name", "─────────────", "0  0.5  a & b", "… 1 more rows" }), vim.inspect(shown))
assert(nb.html_table("<p>no table</p>") == nil)
-- A limit reads only the shown rows and counts the rest (huge DataFrames stay fast).
local big = "<table><thead><tr><th></th><th>v</th></tr></thead><tbody>" .. string.rep("<tr><th>i</th><td>1</td></tr>", 5) .. "</tbody></table>"
local some = nb.html_table(big, 2)
assert(#some == 3 and some.more == 3, vim.inspect(some))
local last = nb.table_lines(some, 2)
assert(last[#last][1][1] == "… 3 more rows", vim.inspect(last))

-- Markdown: what each line hides and replaces once rendered.
local function rendered(line)
  local out, marks = {}, nb.markdown_marks(line)
  table.sort(marks, function(a, b)
    return a[1] < b[1]
  end)
  local i = 0
  for _, m in ipairs(marks) do
    if m[3] then
      table.insert(out, line:sub(i + 1, m[1]))
      table.insert(out, m[3])
      i = m[2]
    end
  end
  table.insert(out, line:sub(i + 1))
  return table.concat(out)
end
assert(rendered("- **bold** and *it* and `x*y*`, **20 m**, *no air*") == "• bold and it and x*y*, 20 m, no air", rendered("- **bold** and *it* and `x*y*`, **20 m**, *no air*"))
assert(rendered("see [docs](https://x.org) now") == "see docs now")
assert(rendered("y = $20 - \\frac{1}{2} g t^2$, $\\alpha_{10} \\le \\pi$") == "y = 20 - 1/2 g t², α₁₀ ≤ π", rendered("y = $20 - \\frac{1}{2} g t^2$, $\\alpha_{10} \\le \\pi$"))
assert(rendered("snake_case_name stays") == "snake_case_name stays")

-- A MultiIndex: a header spanning two columns, an index level spanning two rows.
local multi = nb.html_table([[<table><thead><tr><th></th><th></th><th colspan="2" halign="left">a</th></tr>
<tr><th></th><th></th><th>x</th><th>y</th></tr></thead><tbody>
<tr><th rowspan="2" valign="top">k</th><th>1</th><td>1</td><td>2</td></tr>
<tr><th>2</th><td>3</td><td>4</td></tr></tbody></table>]])
assert(vim.deep_equal({ unpack(multi[1]) }, { "", "", "a", "" }), vim.inspect(multi[1]))
assert(vim.deep_equal({ unpack(multi[4]) }, { "", "2", "3", "4" }), vim.inspect(multi[4]))

-- More TeX: roots, matrices, blackboard letters, function names.
assert(rendered("$\\sqrt{x+1} \\cdot \\sqrt{2}$") == "√(x+1) · √2", rendered("$\\sqrt{x+1} \\cdot \\sqrt{2}$"))
assert(rendered("$A = \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}$") == "A = ( a   b ; c   d )", rendered("$A = \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}$"))
assert(rendered("$x \\in \\mathbb{R}, \\sin(\\theta)$") == "x ∈ ℝ, sin(θ)", rendered("$x \\in \\mathbb{R}, \\sin(\\theta)$"))
assert(rendered("$\\frac{\\pi}{2}$") == "π/2", rendered("$\\frac{\\pi}{2}$"))

-- Display math: a line inside a `$$` block is TeX from end to end, and its shown width
-- (for centring) counts what the marks conceal.
local function shown(line)
  local marks = nb.markdown_marks(line, true)
  local out, at = {}, 0
  table.sort(marks, function(a, b)
    return a[1] < b[1]
  end)
  for _, m in ipairs(marks) do
    if m[3] then
      table.insert(out, line:sub(at + 1, m[1]))
      table.insert(out, m[3])
      at = m[2]
    end
  end
  table.insert(out, line:sub(at + 1))
  return table.concat(out), marks
end
local text, marks = shown("E = mc^2 \\cdot \\frac{\\pi}{2}")
assert(text == "E = mc² · π/2", text)
assert(nb.shown_width("E = mc^2 \\cdot \\frac{\\pi}{2}", marks) == vim.fn.strdisplaywidth(text))
assert(shown("- a + b") == "- a + b", "a display line is no bullet")

-- HTML that is no table shows as text; a script-only output leaves nothing.
assert(nb.html_text("<div><h3>Report</h3><p>Mean &amp; median: <b>4.2</b></p><ul><li>one</li><li>two</li></ul><style>p{}</style></div>") == "Report\nMean & median: 4.2\n• one\n• two", nb.html_text("<div><h3>Report</h3><p>Mean &amp; median: <b>4.2</b></p><ul><li>one</li><li>two</li></ul><style>p{}</style></div>"))
assert(nb.html_text("<script>require(['x'])</script><div id='a'></div>") == "")

-- A table wider than the window shows the columns from its scroll, and a bar under it whose
-- thumb is the shown part, at the scroll's place; one that fits is left as it was.
local wide = { { { "abcdef", "A" }, { "  ", "B" }, { "ghij", "C" } } }
local text_of = function(chunks)
  local out = {}
  for _, c in ipairs(chunks) do
    table.insert(out, c[1])
  end
  return table.concat(out)
end
assert(text_of(nb.cut(wide[1], 4, 4)) == "ef  ", text_of(nb.cut(wide[1], 4, 4)))
assert(nb.cut(wide[1], 4, 4)[1][2] == "A" and nb.cut(wide[1], 4, 4)[2][2] == "B")
local view = { width = 6, off = 100 }
local lines = nb.hscroll_lines(wide, view)
assert(view.max == 6, view.max)
assert(text_of(lines[1]) == "  ghij", "the scroll stops at the table's end: " .. text_of(lines[1]))
assert(text_of(lines[2]) == "───━━━", text_of(lines[2]))
assert(#nb.hscroll_lines(wide, { width = 20, off = 0 }) == 1, "a table that fits has no bar")
