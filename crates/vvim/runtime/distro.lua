-- VVIM's Neovim setup (like NvChad's): `require("vvim.distro").setup()` from
-- ~/.config/vvim/init.lua. Lightweight on purpose; add plugins as lazy.nvim specs in
-- ~/.config/vvim/lua/plugins/*.lua.
local M = {}

local function options()
  vim.g.mapleader = " "
  vim.g.maplocalleader = "\\"
  local o = vim.opt
  o.number = true
  o.cursorline = true
  o.signcolumn = "yes"
  o.termguicolors = true
  o.mouse = "a"
  o.clipboard = "unnamedplus"
  o.ignorecase = true
  o.smartcase = true
  o.splitright = true
  o.splitbelow = true
  o.expandtab = true
  o.shiftwidth = 4
  o.tabstop = 4
  o.undofile = true
  o.updatetime = 250
  o.scrolloff = 4
  o.wrap = false
end

-- IDE keys only where Vim has no use for them: F-keys, Ctrl+S, Ctrl+. and insert mode.
local function keys()
  local map = vim.keymap.set
  map({ "n", "i" }, "<C-s>", "<Cmd>write<CR>", { desc = "Save" })
  map("i", "<C-z>", "<C-o>u", { desc = "Undo" })
  map("n", "<F12>", vim.lsp.buf.definition, { desc = "Go to definition" })
  map("n", "<S-F12>", vim.lsp.buf.references, { desc = "References" })
  map("n", "<F2>", vim.lsp.buf.rename, { desc = "Rename symbol" })
  map({ "n", "v" }, "<C-.>", vim.lsp.buf.code_action, { desc = "Code actions" })
  map({ "n", "v" }, "<C-S-i>", function()
    vim.lsp.buf.format({ async = true })
  end, { desc = "Format" })
  -- The right-click menu on code (Neovim's PopUp menu), with IDE items added.
  vim.cmd([[
    anoremenu PopUp.-vvim- <Nop>
    anoremenu PopUp.Find\ references <Cmd>lua vim.lsp.buf.references()<CR>
    anoremenu PopUp.Rename\ symbol <Cmd>lua vim.lsp.buf.rename()<CR>
    anoremenu PopUp.Code\ actions <Cmd>lua vim.lsp.buf.code_action()<CR>
    anoremenu PopUp.Format\ file <Cmd>lua vim.lsp.buf.format()<CR>
  ]])
end

local function bootstrap()
  local path = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
  if not vim.uv.fs_stat(path) then
    vim.api.nvim_echo({ { "vvim: getting lazy.nvim (first start)…" } }, false, {})
    local out = vim.fn.system({ "git", "clone", "--filter=blob:none", "--branch=stable", "https://github.com/folke/lazy.nvim.git", path })
    if vim.v.shell_error ~= 0 then
      vim.api.nvim_echo({ { "vvim: could not get lazy.nvim: " .. out, "ErrorMsg" } }, true, {})
      return false
    end
  end
  vim.opt.rtp:prepend(path)
  return true
end

-- Mason packages installed on a language's first file (completion, diagnostics / lint,
-- hover docs); mason-lspconfig enables each once installed. Other languages: :Mason.
local servers = {
  python = { "pyright", "ruff" },
  html = { "html-lsp" },
  css = { "css-lsp" },
  scss = { "css-lsp" },
  less = { "css-lsp" },
  javascript = { "typescript-language-server" },
  javascriptreact = { "typescript-language-server" },
  typescript = { "typescript-language-server" },
  typescriptreact = { "typescript-language-server" },
  json = { "json-lsp" },
  jsonc = { "json-lsp" },
  lua = { "lua-language-server" },
  rust = { "rust-analyzer" },
  go = { "gopls" },
  c = { "clangd" },
  cpp = { "clangd" },
  sh = { "bash-language-server" },
  bash = { "bash-language-server" },
  markdown = { "marksman" },
  yaml = { "yaml-language-server" },
  toml = { "taplo" },
  java = { "jdtls" },
}

local function install_servers(ft)
  local names = servers[ft]
  local ok, registry = pcall(require, "mason-registry")
  if not names or not ok then
    return
  end
  registry.refresh(function()
    local todo = vim.tbl_filter(function(name)
      local found, pkg = pcall(registry.get_package, name)
      return found and not pkg:is_installed() and not pkg:is_installing()
    end, names)
    if #todo == 0 then
      return
    end
    -- One message at a time: stacked ones raise Neovim's Press-ENTER prompt, which
    -- stalls Mason's scheduled steps until a key comes.
    vim.notify("VVIM: installing " .. table.concat(todo, ", ") .. " for " .. ft .. " (Mason)")
    local left, failed = #todo, {}
    for _, name in ipairs(todo) do
      registry.get_package(name):install({}, function(success)
        vim.schedule(function()
          left = left - 1
          if not success then
            table.insert(failed, name)
          end
          if left == 0 then
            local msg = #failed == 0 and (table.concat(todo, ", ") .. " installed") or (table.concat(failed, ", ") .. " failed to install: see :Mason")
            vim.notify("VVIM: " .. msg, #failed == 0 and vim.log.levels.INFO or vim.log.levels.WARN)
          end
        end)
      end)
    end
  end)
end

local plugins = {
  {
    "nvim-treesitter/nvim-treesitter",
    branch = "main",
    build = ":TSUpdate",
    lazy = false,
    config = function()
      -- CSS keyword values (`red`, `flex`) have no capture upstream; first, so upstream's
      -- more specific patterns still win.
      local css = vim.treesitter.query.get_files("css", "highlights")
      if #css > 0 then
        local text = vim.tbl_map(function(f)
          return table.concat(vim.fn.readfile(f), "\n")
        end, css)
        pcall(vim.treesitter.query.set, "css", "highlights", "((plain_value) @constant)\n" .. table.concat(text, "\n"))
      end
      -- The languages `lang`'s queries inject by name (HTML in PHP, CSS and JavaScript in
      -- HTML): without their parsers those parts have no colours.
      -- shortcut: one level only (a PHP file's <script> waits for an HTML file to install JavaScript), until nested injections go uncoloured in practice.
      local function injected(lang)
        local names = {}
        for _, f in ipairs(vim.treesitter.query.get_files(lang, "injections")) do
          for name in table.concat(vim.fn.readfile(f), "\n"):gmatch('injection%.language "([%w_]+)"') do
            names[name] = true
          end
        end
        return vim.tbl_keys(names)
      end
      -- Parsers install on the first file of their language, with the ones it injects.
      vim.api.nvim_create_autocmd("FileType", {
        callback = function(ev)
          local lang = vim.treesitter.language.get_lang(ev.match)
          if not lang then
            return
          end
          pcall(vim.treesitter.start, ev.buf, lang)
          local ok, ts = pcall(require, "nvim-treesitter")
          -- Floats and scratch buffers (hover docs are Markdown) install nothing.
          if not ok or vim.bo[ev.buf].buftype ~= "" then
            return
          end
          local available, installed = ts.get_available(), ts.get_installed()
          local missing = vim.tbl_filter(function(l)
            return vim.tbl_contains(available, l) and not vim.tbl_contains(installed, l)
          end, vim.list_extend({ lang }, injected(lang)))
          if #missing > 0 then
            -- The install ends in a libuv callback, where buffers can't be touched.
            ts.install(missing):await(vim.schedule_wrap(function()
              if vim.api.nvim_buf_is_valid(ev.buf) then
                pcall(vim.treesitter.start, ev.buf, lang)
              end
              -- shortcut: injected parsers installed in this session colour nothing until a restart (Neovim keeps the parts it had no parser for uncoloured, even in new buffers; seen with 0.12), until that is found and reset.
              local injected_new = vim.tbl_filter(function(l) return l ~= lang end, missing)
              if #injected_new > 0 then
                vim.notify("vvim: installed " .. table.concat(injected_new, ", ") .. "; restart VVIM to colour them inside " .. lang .. " files")
              end
            end))
          end
        end,
      })
    end,
  },
  { "mason-org/mason.nvim", cmd = "Mason", opts = {} },
  {
    "mason-org/mason-lspconfig.nvim",
    event = { "BufReadPre", "BufNewFile" },
    dependencies = { "mason-org/mason.nvim", "neovim/nvim-lspconfig" },
    opts = {},
    config = function(_, opts)
      require("mason-lspconfig").setup(opts)
      -- Loaded on BufReadPre, so the first file's FileType still comes.
      if require("vvim").get("plugins.lsp_install") ~= false then
        vim.api.nvim_create_autocmd("FileType", { callback = function(ev) install_servers(ev.match) end })
      end
    end,
  },
  {
    "saghen/blink.cmp",
    version = "1.*",
    event = "InsertEnter",
    opts = function()
      local vvim = require("vvim")
      return {
        -- `editor.completion` is read as you type, so turning it off applies at once.
        enabled = function()
          return vvim.get("editor.completion") ~= false and vim.bo.buftype ~= "prompt" and vim.b.completion ~= false
        end,
        keymap = { preset = "enter" },
        completion = { documentation = { auto_show = true } },
        signature = { enabled = vvim.get("editor.signature") ~= false },
        -- "kernel": a notebook's Jupyter kernel (vvim.lua), only in notebooks.
        sources = { default = { "lsp", "path", "snippets", "buffer", "kernel" }, providers = { kernel = { name = "Kernel", module = "vvim.kernel_cmp", score_offset = 5 } } },
      }
    end,
  },
  { "lewis6991/gitsigns.nvim", event = { "BufReadPre", "BufNewFile" }, opts = {} },
  { "folke/which-key.nvim", event = "VeryLazy", opts = { preset = "helix" } },
}

-- Omarchy's current theme is a lazy.nvim spec list (LazyVim style): the colour scheme
-- plugin(s), and LazyVim's opts naming the scheme.
local function omarchy(file)
  file = file or vim.fn.expand("~/.local/state/omarchy/current/theme/neovim.lua")
  if not vim.uv.fs_stat(file) then
    return {}, nil
  end
  local ok, spec = pcall(dofile, file)
  if not ok or type(spec) ~= "table" then
    return {}, nil
  end
  local specs, scheme = {}, nil
  for _, s in ipairs(spec) do
    if s[1] == "LazyVim/LazyVim" then
      scheme = type(s.opts) == "table" and s.opts.colorscheme or scheme
    elseif type(s) == "table" then
      -- Dependencies first (hackerman needs aether), as plugins of their own, so a theme
      -- picked outside lazy.nvim's startup is fetched and loaded whole.
      for _, dep in ipairs(type(s.dependencies) == "table" and s.dependencies or {}) do
        table.insert(specs, type(dep) == "table" and dep or { dep })
      end
      s.lazy = false
      table.insert(specs, s)
    end
  end
  return specs, scheme
end

local function plugin_name(s)
  return s.name or (type(s[1]) == "string" and s[1]:match("[^/]+$")) or nil
end

--- Applies Omarchy's current theme now (VVIM calls this when Omarchy switches theme or
--- following is turned on). Like Omarchy's own hot reload: the theme
--- plugin's modules are reloaded so its setup() takes the new colours. `file`: another
--- theme's neovim.lua (a theme picked in VVIM) instead of the current one.
function M.apply_omarchy(file)
  local specs, scheme = omarchy(file)
  local ok, Config = pcall(require, "lazy.core.config")
  vim.cmd("highlight clear")
  local r, g, b = require("vvim.theme").colors.bg:match("#(%x%x)(%x%x)(%x%x)")
  local light = r and (tonumber(r, 16) + tonumber(g, 16) + tonumber(b, 16)) > 3 * 128
  vim.o.background = light and "light" or "dark"
  local missing = {}
  for _, s in ipairs(specs) do
    local name = plugin_name(s)
    local plugin = ok and name and Config.plugins[name]
    -- Not among this session's plugins (following was off at start): use it from disk,
    -- fetching it first if needed; theme plugins are small.
    local dir = plugin and plugin.dir or (name and vim.fn.stdpath("data") .. "/lazy/" .. name)
    if dir and not (plugin and plugin._.installed) and not vim.uv.fs_stat(dir) and type(s[1]) == "string" then
      local cmd = { "git", "clone", "--depth=1", "https://github.com/" .. s[1] .. ".git", dir }
      if s.branch then
        table.insert(cmd, 3, "--branch=" .. s.branch)
      end
      vim.fn.system(cmd)
    end
    if plugin and plugin._.installed or (dir and vim.uv.fs_stat(dir)) then
      local has_util, Util = pcall(require, "lazy.core.util")
      if has_util then
        Util.walkmods(dir .. "/lua", function(mod)
          package.loaded[mod] = nil
        end)
      end
      if plugin then
        require("lazy").load({ plugins = { name } })
      else
        vim.opt.rtp:append(dir)
      end
      if type(s.opts) == "table" then
        local main = s.main or (name:gsub("[.-]nvim$", ""))
        local has, mod = pcall(require, main)
        if has and type(mod) == "table" and mod.setup then
          pcall(mod.setup, s.opts)
        end
      end
    elseif name then
      table.insert(missing, name)
    end
  end
  if not (scheme and pcall(vim.cmd.colorscheme, scheme)) then
    require("vvim.theme").load()
    if #missing > 0 then
      vim.notify("vvim: restart VVIM once to install Omarchy's theme " .. table.concat(missing, ", "))
    end
  end
end

function M.follow_omarchy(on)
  if on then
    M.apply_omarchy()
  else
    require("vvim.theme").load()
  end
end

-- Settings → plugins lists every plugin, labelled vvim (VVIM's default set and what it
-- depends on) or lazy.nvim (the user's specs). Omarchy's theme plugins aren't listed.
local function report_plugins(ours, off, themes)
  local list, seen = {}, {}
  for _, p in ipairs(require("lazy").plugins()) do
    if p.name ~= "lazy.nvim" and not themes[p.name] then
      seen[p.name] = true
      table.insert(list, { name = p.name, ours = ours[p.name] == true })
    end
  end
  for name in pairs(off) do
    if not seen[name] then
      table.insert(list, { name = name, ours = ours[name] == true })
    end
  end
  table.sort(list, function(a, b)
    if a.ours ~= b.ours then
      return a.ours
    end
    return a.name < b.name
  end)
  require("vvim").notify("plugins", list)
end

function M.setup()
  options()
  keys()
  if not bootstrap() then
    require("vvim.theme").load()
    return
  end
  local spec = vim.deepcopy(plugins)
  local scheme
  local off = {}
  for name in tostring(require("vvim").get("plugins.off") or ""):gmatch("[^,%s]+") do
    off[name] = true
  end
  -- The : and / line as a popup (LazyVim's noice.nvim), only when the setting asks.
  if require("vvim").get("cmdline.popup") == true then
    table.insert(spec, {
      "folke/noice.nvim",
      event = "VeryLazy",
      dependencies = { "MunifTanjim/nui.nvim" },
      opts = {
        cmdline = { view = "cmdline_popup" },
        messages = { enabled = false },
        notify = { enabled = false },
        lsp = { progress = { enabled = false }, hover = { enabled = false }, signature = { enabled = false }, message = { enabled = false } },
      },
    })
  end
  local ours = {}
  for _, s in ipairs(spec) do
    ours[plugin_name(s)] = true
    for _, dep in ipairs(s.dependencies or {}) do
      ours[dep:match("[^/]+$")] = true
    end
  end
  local themes_from = #spec
  if require("vvim").get("theme.omarchy") == true then
    local extra
    extra, scheme = omarchy()
    vim.list_extend(spec, extra)
    -- Every Omarchy theme's plugin (lazy-loaded), so a later switch has it installed.
    local all = vim.fn.expand("~/.config/nvim/lua/plugins/all-themes.lua")
    local has, themes = pcall(dofile, all)
    if vim.uv.fs_stat(all) and has and type(themes) == "table" then
      for _, s in ipairs(themes) do
        if type(s) == "table" then
          s.lazy = true
          table.insert(spec, s)
        end
      end
    end
  end
  local themes = {}
  for i = themes_from + 1, #spec do
    themes[plugin_name(spec[i]) or ""] = true
  end
  -- An empty folder (the plugin search removed its last spec) makes lazy.nvim complain at start.
  if #vim.fn.glob(vim.fn.stdpath("config") .. "/lua/plugins/*.lua", false, true) > 0 then
    table.insert(spec, { import = "plugins" })
  end
  require("lazy").setup({
    spec = spec,
    install = { colorscheme = { "habamax" } },
    checker = { enabled = false },
    change_detection = { notify = false },
    rocks = { enabled = false },
    -- Plugins turned off in settings stay installed but aren't loaded.
    defaults = { cond = function(p)
      return not off[p.name]
    end },
  })
  report_plugins(ours, off, themes)
  if not (scheme and pcall(vim.cmd.colorscheme, scheme)) then
    require("vvim.theme").load()
  end
end

return M
