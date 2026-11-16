-- VVIM's "bbs" colour scheme: design 004's retro earthy palette (§2).
local M = {}

local c = {
  bg = "#0b0d0b",
  popup = "#0e110e",
  raised = "#171b17",
  select = "#1e231e",
  cursorline = "#151915",
  line = "#262b25",
  box = "#3d4842",
  fg = "#dcd7c3",
  fg2 = "#a7a897",
  muted = "#7f8477",
  sage = "#86A699",
  moss = "#6B9E63",
  teal = "#4C827D",
  rose = "#B06482",
  olive = "#B1BB1C",
  sand = "#B9A05E",
  black = "#000200",
  rose_text = "#c47a97",
  teal_text = "#5e9a94",
  red_text = "#b8697a",
  hit_bg = "#3a3a1a",
  hit_fg = "#e8ec9a",
}
M.colors = c

--- VVIM sends the chosen theme's roles (`{ bg = "#0b0d0b", … }`); applied now if this
--- scheme is the one in use. `scheme_file`: a picked Omarchy theme's neovim.lua, whose
--- colour scheme then draws the code; `following`: Omarchy's current theme does.
function M.use(roles, scheme_file, following, name)
  M.name = name
  for k, v in pairs(roles) do
    c[k] = v
  end
  if scheme_file == vim.NIL then
    scheme_file = nil
  end
  local was = M.scheme_file
  M.scheme_file = scheme_file
  if following then
    return
  end
  if scheme_file then
    if scheme_file ~= was then
      local function apply()
        local ok, distro = pcall(require, "vvim.distro")
        if ok then
          distro.apply_omarchy(scheme_file)
        end
      end
      -- At start the config (and lazy.nvim with it) hasn't loaded yet.
      if vim.v.vim_did_enter == 1 then
        apply()
      else
        vim.api.nvim_create_autocmd("VimEnter", { once = true, nested = true, callback = apply })
      end
    end
  elseif vim.g.colors_name == "vvim" or was then
    M.load()
  end
end

function M.load()
  vim.cmd("highlight clear")
  vim.o.background = "dark"
  vim.g.colors_name = "vvim"
  local hl = function(name, spec)
    vim.api.nvim_set_hl(0, name, spec)
  end
  local rex = M.name == "rex"
  local groups = {
    Normal = { fg = c.fg, bg = c.bg },
    NormalFloat = { fg = c.fg, bg = c.popup },
    FloatBorder = { fg = c.box, bg = c.popup },
    FloatTitle = { fg = c.sage, bg = c.popup },
    CursorLine = { bg = c.cursorline },
    CursorLineNr = { fg = c.sand, bg = c.cursorline, bold = true },
    LineNr = { fg = c.muted },
    SignColumn = { bg = c.bg },
    EndOfBuffer = { fg = c.line },
    NonText = { fg = c.line },
    Whitespace = { fg = c.line },
    WinSeparator = { fg = c.line },
    Visual = { bg = c.select },
    Search = { fg = c.hit_fg, bg = c.hit_bg },
    IncSearch = { fg = c.black, bg = c.olive, bold = true },
    CurSearch = { fg = c.black, bg = c.olive, bold = true },
    MatchParen = { fg = c.sand, bold = true },
    Pmenu = { fg = c.fg2, bg = c.popup },
    PmenuSel = { fg = c.fg, bg = c.select, bold = true },
    PmenuSbar = { bg = c.popup },
    PmenuThumb = { bg = c.box },
    StatusLine = { fg = c.fg2, bg = c.black },
    StatusLineNC = { fg = c.muted, bg = c.black },
    TabLine = { fg = c.fg2, bg = c.black },
    TabLineSel = { fg = c.black, bg = c.moss, bold = true },
    TabLineFill = { bg = c.black },
    Title = { fg = c.sage, bold = true },
    Directory = { fg = c.teal_text },
    Folded = { fg = c.muted, bg = c.raised },
    ModeMsg = { fg = c.fg2 },
    MoreMsg = { fg = c.moss },
    Question = { fg = c.moss },
    ErrorMsg = { fg = c.red_text },
    WarningMsg = { fg = c.sand },
    Error = { fg = c.red_text },
    Todo = { fg = c.black, bg = c.sand, bold = true },

    Comment = { fg = c.muted, italic = true },
    -- Design 002 §3 (rex): bold only for headings, never for code words.
    Keyword = { fg = c.rose_text, bold = not rex },
    Statement = { fg = c.rose_text, bold = not rex },
    Conditional = { fg = c.rose_text, bold = true },
    Repeat = { fg = c.rose_text, bold = true },
    Include = { fg = c.rose_text, bold = true },
    PreProc = { fg = c.rose_text },
    String = { fg = c.sage },
    Character = { fg = c.sage },
    Function = { fg = c.sand, bold = not rex },
    Number = { fg = c.teal_text },
    Float = { fg = c.teal_text },
    Boolean = { fg = c.teal_text },
    Constant = { fg = c.teal_text },
    Type = { fg = c.sage },
    Identifier = { fg = c.fg },
    Operator = { fg = c.fg2 },
    Delimiter = { fg = c.fg2 },
    Special = { fg = c.sand },

    ["@keyword"] = { link = "Keyword" },
    ["@string"] = { link = "String" },
    ["@function"] = { link = "Function" },
    ["@function.call"] = { link = "Function" },
    ["@function.method.call"] = { link = "Function" },
    ["@number"] = { link = "Number" },
    ["@comment"] = { link = "Comment" },
    ["@variable"] = { fg = c.fg },
    ["@variable.parameter"] = { fg = c.fg },
    ["@type"] = { link = "Type" },
    ["@constant"] = { link = "Constant" },
    ["@operator"] = { link = "Operator" },
    ["@punctuation"] = { fg = c.fg2 },
    -- Members, attributes and tags were plain fg, so HTML, CSS, JSON and object-heavy code
    -- read uncoloured: each gets its own hue.
    ["@property"] = { fg = c.moss },
    ["@variable.member"] = { link = "@property" },
    ["@attribute"] = { fg = c.olive },
    ["@tag"] = { fg = c.rose_text },
    ["@tag.builtin"] = { link = "@tag" },
    ["@tag.attribute"] = { fg = c.sand, italic = true },
    ["@tag.delimiter"] = { fg = c.muted },
    ["@module"] = { fg = c.teal_text, italic = true },
    ["@label"] = { fg = c.olive },
    ["@constructor"] = { fg = c.sand },
    ["@type.builtin"] = { fg = c.sage, italic = true },
    ["@variable.builtin"] = { fg = c.rose_text, italic = true },
    ["@constant.builtin"] = { fg = c.teal_text, bold = true },
    ["@string.escape"] = { fg = c.olive },
    ["@string.special"] = { fg = c.olive },
    ["@string.regexp"] = { fg = c.olive },
    ["@character.special"] = { fg = c.olive },
    ["@string.documentation"] = { fg = c.muted, italic = true },
    ["@comment.todo"] = { link = "Todo" },
    ["@comment.error"] = { fg = c.black, bg = c.red_text, bold = true },
    ["@comment.warning"] = { fg = c.black, bg = c.sand, bold = true },
    ["@comment.note"] = { fg = c.black, bg = c.teal_text, bold = true },
    ["@markup.heading"] = { fg = c.sand, bold = true },
    ["@markup.heading.1"] = { fg = rex and c.rose_text or c.sand, bold = true },
    ["@markup.heading.2"] = { fg = c.rose_text, bold = true },
    ["@markup.heading.3"] = { fg = c.sage, bold = true },
    ["@markup.heading.4"] = { fg = c.teal_text, bold = true },
    ["@markup.heading.5"] = { fg = c.moss, bold = true },
    ["@markup.heading.6"] = { fg = c.olive, bold = true },
    ["@markup.strong"] = { fg = c.fg, bold = true },
    ["@markup.italic"] = { fg = c.fg, italic = true },
    ["@markup.strikethrough"] = { fg = c.muted, strikethrough = true },
    ["@markup.underline"] = { underline = true },
    ["@markup.quote"] = { fg = c.fg2, italic = true },
    ["@markup.list"] = { fg = c.rose_text },
    ["@markup.list.checked"] = { fg = c.moss },
    ["@markup.list.unchecked"] = { fg = c.muted },
    ["@markup.raw"] = { fg = c.sage },
    ["@markup.link"] = { fg = c.teal_text, underline = true },
    ["@markup.link.label"] = { fg = c.teal_text },
    ["@markup.link.url"] = { fg = c.muted, underline = true },
    ["@diff.plus"] = { fg = c.moss },
    ["@diff.minus"] = { fg = c.red_text },
    ["@diff.delta"] = { fg = c.sand },

    DiagnosticError = { fg = c.red_text },
    DiagnosticWarn = { fg = c.sand },
    DiagnosticInfo = { fg = c.teal_text },
    DiagnosticHint = { fg = c.muted },
    DiagnosticUnderlineError = { undercurl = true, sp = c.red_text },
    DiagnosticUnderlineWarn = { undercurl = true, sp = c.sand },
    DiffAdd = { fg = c.moss },
    DiffChange = { fg = c.sand },
    DiffDelete = { fg = c.red_text },
    GitSignsAdd = { fg = c.moss },
    GitSignsChange = { fg = c.sand },
    GitSignsDelete = { fg = c.red_text },
    VvimBreakpoint = { fg = c.red_text },
    VvimDebugLine = { bg = c.hit_bg },
    VvimDebugArrow = { fg = c.sand },
    VvimNbCell = { bg = c.popup },
    VvimNbRule = { fg = c.line },
    VvimNbMuted = { fg = c.muted },
    VvimNbRun = { fg = c.sand },
    VvimNbFocus = { fg = c.sage },
    VvimNbOut = { fg = c.fg },
    VvimNbErr = { fg = c.red_text },
    VvimNbHeading = { fg = rex and c.fg or c.sand, bold = true },
    VvimNbText = { fg = c.fg2 },
    VvimNbButton = { fg = c.fg },
    VvimNbBox = { fg = c.line },
    VvimNbBoxFocus = { fg = c.sage },
    VvimNbCode = { fg = c.teal },
    VvimNbMath = { fg = c.sage, italic = true },
    VvimNbLink = { fg = c.teal, underline = true },
    VvimNbBold = { fg = c.fg, bold = true },
    VvimNbItalic = { fg = c.fg2, italic = true },
    VvimNbBlock = { bg = c.raised },
    VvimNbBlockFocus = { bg = c.select },
    VvimNbPrompt = { fg = c.fg2, bg = c.raised },
    VvimNbPromptFocus = { fg = c.moss, bg = c.select, bold = true },
    VvimNbOk = { fg = c.moss },
  }
  for name, spec in pairs(groups) do
    hl(name, spec)
  end
  local terminal = { c.black, c.red_text, c.moss, c.sand, c.teal, c.rose, c.teal_text, c.fg2, c.muted, c.red_text, c.moss, c.olive, c.teal_text, c.rose_text, c.sage, c.fg }
  for i, colour in ipairs(terminal) do
    vim.g["terminal_color_" .. (i - 1)] = colour
  end
  -- Not a colors/ file, so say it as `:colorscheme` would (VVIM's style pass listens).
  vim.api.nvim_exec_autocmds("ColorScheme", { pattern = "vvim", modeline = false })
end

return M
