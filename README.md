<div align="center">

# VVIM

**versatile vim: real Neovim in a tiling, riceable window**

[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0--or--later-6B9E63)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.8.0--alpha.80-B9A05E)](CHANGELOG.md)
[![Neovim](https://img.shields.io/badge/Neovim-%E2%89%A5%200.10-4C827D?logo=neovim&logoColor=white)](https://neovim.io)
[![Platform](https://img.shields.io/badge/platform-Linux%20%C2%B7%20GTK%204-B06482)](#installation)

[Why VVIM](#why-vvim) · [Also in the box](#also-in-the-box) · [Themes](#themes) · [Installation](#installation) · [Usage](#usage) · [Configuration](#configuration) · [Better settings for any Neovim](#better-settings) · [Roadmap](#roadmap)

![VVIM's default rice: the welcome page](docs/screenshots/welcome.png)

![VVIM's vrex rice: the sidebar with the file tree, and the welcome tile](docs/screenshots/vrex.png)

*Two rices, one editor. Same keys, different outfit.*

</div>

VVIM is Neovim with a real window around it. Neovim does the editing, exactly as you
know it: your keys, your config, your plugins. VVIM draws everything else: tiles,
workspaces, a file tree, popups, and a few things a terminal can't do at all.

No weeks of config. No plugin archaeology. Open it and type.

## Why VVIM

### 1. Easy to set up

![The first start: a welcome with your starting look, then the look, keys and a summary](docs/screenshots/setup.png)

The first start shows what you get, in one line, and two buttons: **Start with these
defaults**, or **Change them**. Changing them is five short steps: the look (rice, theme,
size), the layout (drag the parts where you want them), the keys (Vim or plain), the
plugins, and a summary where every line takes you back to its step. Each rice has its own
setup: the other one shows the first time you switch to it.

### 2. Easy to learn

![The settings page beside a Python file](docs/screenshots/settings.png)

Everything you can see is a switch. Don't like the clock? Off. Want the tree on, the
bars thinner, the corners rounder? It's all in Alt+, with a name, a short sentence and a
toggle. No Lua required (it's there if you want it).

![Settings › keybinds: every action and its keys](docs/screenshots/keybinds.png)

Every key is a setting too: Settings › keybinds lists each action with its keys. Pick
"press keys" and press the new ones.

Vim keys are welcome but not required: turn them off and VVIM behaves like any editor,
with Ctrl+S, Ctrl+Z and Shift+arrows. The mouse works everywhere: click, drag a gap to
resize, Alt+drag a tile to move it. Forgot a key? Alt+K lists them all.

### 3. Arrange it like KDE Plasma

![Edit mode: the sidebar held over the window's right edge, which lights up](docs/screenshots/arrange.png)

**Alt+Shift+G** (or Settings › layout › edit mode) puts a handle on every part of the
window. Grab the sidebar and drop it on the other side; move the top bar or the statusline
to the top or bottom, the debug panel to either side or under the tiles. The edges a part
can go to light up while you hold it. The eye on a handle hides the part; hidden parts wait
in the guide until you bring them back. No free floating, no layouts that break: parts snap
to edges, as Plasma's panels do. Tab, the arrows and H do it all without a mouse.

### 4. Agent mode

![Claude Code in agent mode, with the file it just edited open beside it](docs/screenshots/agent.png)

Run your coding agent (Claude Code, Codex, Gemini, Aider, whichever you have) in a tile.
Every file it writes opens next to it, and each save is replayed: the cursor walks through
the lines it changed, added ones lit green and changed ones yellow, as if you were watching
it type. You watch it work instead of asking "what did you just do?". Prefer a plain jump to
the first change? Settings › editor › agent follow: `cursor` (the replay, the default) or
`line`. Your own saves stay yours: they don't count as the
agent's. When it goes quiet, its file tile tidies itself away.

Tell VVIM your agent's command once (Settings › editor › agent commands). Then
Alt+Shift+A, pick the agent, pick a folder. That's the whole manual.

### 5. Browser mode

![Browser mode with Wikipedia open](docs/screenshots/browser.png)
<sub>Page: Wikipedia, "Vim (text editor)", CC BY-SA 4.0.</sub>

Docs open in a tile, not in another window you have to Alt+Tab to. Tabs live in the
sidebar, the address in the tile's header, ads get blocked, trackers get ignored.
Alt+Shift+M turns a workspace into a browser (it asks about unsaved files first, only if
there are any).

It's a real browser engine (WebKitGTK), loaded only when you use it, so the editor stays
light when you don't.

### 6. Notebooks

![A Jupyter notebook with a table and a plot](docs/screenshots/notebook.png)

Open an `.ipynb` and it's just Neovim: cells you edit with your keys, outputs under them,
tables as tables, plots as plots. Markdown cells render, math included. The kernel comes
from your project's virtualenv. Shift+Enter runs a cell. No browser tab, no server to
babysit.

### 7. Content Viewer

![An image and a PDF, each in its own tile](docs/screenshots/content.png)

![A Markdown file and its live preview](docs/screenshots/preview.png)

Open it like any file; VVIM shows what it is:

- **Images** (PNG, JPEG, GIF, WebP, BMP): the picture, fitted to the tile.
- **PDF:** real pages. Scroll, zoom, select text, search with `/`, and colour modes for late
  nights (night, sepia, twilight). Alt+Shift+O lists its headings and page thumbnails.
- **Markdown:** your text in Neovim, and Alt+R opens its rendered preview beside it,
  following as you type. The headings panel works here too.
- **HTML:** the same: the source in Neovim, the page beside it with Alt+R.

Read the spec next to the code that ignores it.

> **Coming:** the bbs theme, notebooks and agent mode as lazy.nvim plugins, for any
> Neovim. You'll import them straight from this repo. Star it to hear when.

## Also in the box

- **Tiling, four ways:** grid, hyprland (dwindle), niri (scrolling columns) and vertical.
  Alt+Return for a terminal, Alt+arrows to move around.
- **Workspaces** (Alt+1…0), each with its own folders, tree and layout.
- **Debugger** (F5, F9, F10, F11): call stack, variables and output in a panel (debugpy,
  gdb, js-debug).
- **Run** (Alt+R) Python, Node, shell, Lua, Ruby, Go, Java, C, C++ and Rust, or your
  `.vscode/launch.json` (Alt+L). **Tests** (Alt+Shift+R): pytest, with F8 to the next
  failure.
- **Zen mode** (Alt+Shift+Z): everything but your code, gone.
- **Smooth scrolling**, at your display's own scale.
- **Coming from VS Code?** Import its themes, snippets and extensions (they become
  language servers and Neovim plugins).
- **Rices:** export your whole look as a folder, or import someone else's from a folder
  or a git URL.

## Themes

![The theme picker (Alt+T)](docs/screenshots/themes.png)

A theme colours the whole window, code included. Alt+T previews them live: kanagawa-dragon (the
default), `bbs`, `rex`, everforest, base16-ocean, any palette file you write, and every
installed Omarchy theme. On Omarchy, VVIM can follow your system theme.

## Installation

Requirements: Linux, GTK 4, Neovim ≥ 0.10, git, and Rust (2024 edition) to build.

**Arch Linux** (the PKGBUILD builds from the checkout):

```sh
git clone https://github.com/fordgarcia/vvim.git
cd vvim/packaging/arch
makepkg -si
```

**Debian / Ubuntu** (24.04 or newer; builds a `.deb` for the release it runs on):

```sh
sudo apt install build-essential pkg-config libgtk-4-dev dpkg-dev git
curl https://sh.rustup.rs -sSf | sh     # Rust 1.85 or newer
git clone https://github.com/fordgarcia/vvim.git
cd vvim
packaging/debian/build-deb.sh
sudo apt install ./packaging/debian/vvim_*.deb
```

Ubuntu 24.04's `neovim` package is 0.9, too old: on its first start VVIM offers to
download Neovim for itself (into `~/.local/share/vvim/nvim`), or install 0.10 or newer from
[its releases](https://github.com/neovim/neovim/releases).

**From source:**

```sh
git clone https://github.com/fordgarcia/vvim.git
cd vvim
cargo build --release      # the binary is target/release/vvim
```

Optional: `ttf-jetbrains-mono` (the designed font), `python-jupyter-client` +
`python-ipykernel` (notebooks), `python-debugpy` and `gdb` (debugger), `python-pytest`
(tests).

The first start opens a short setup (start with the defaults, or change the look, layout,
keys and plugins) and downloads the default plugins (needs internet).

## Usage

```sh
vvim [files]             # VVIM's own Neovim config (~/.config/vvim)
vvim <folder>            # that folder as the workspace's
NVIM_APPNAME=nvim vvim   # VVIM on your existing Neovim config instead
vvim --settings          # every setting with its default
```

Vim keys are Neovim's (settings → editor → Vim keys turns them off). VVIM's own keys are
on Alt (Alt+K lists them all):

| Keys | Action |
|---|---|
| Alt+Return · Alt+W · Alt+S | terminal · close tile · split below |
| Alt+arrows · Alt+Shift+arrows · Ctrl+Alt+Shift+arrows | focus · resize · move a tile |
| Alt+Shift+V | next layout (grid, niri, hyprland, vertical) |
| Alt+1…0 · Alt+Shift+W | workspaces · close workspace |
| Alt+F / Alt+P · Alt+E · Alt+B · Alt+D / Alt+O | find file · open in a new tile · file tree · change folder |
| Alt+Shift+Z · Alt+Shift+O | zen mode · contents of a PDF, Markdown file or notebook (headings, pages) |
| Alt+Shift+G | edit mode: drag the sidebar, bars and panels to an edge, hide parts (Esc done) |
| Alt+R · Alt+L | run the file (on Markdown or HTML: its preview) · pick a `.vscode/launch.json` config for Alt+R and F5 |
| Alt+Shift+R · F8 | run the test at the cursor / file / all (pytest) · next failure |
| F5 · F9 · F10 / F11 / Shift+F11 · Shift+F5 | debug / continue · breakpoint · step over / into / out · stop |
| Alt+T · Alt+, · Alt+K | themes · settings · keys (change them in Settings › keybinds) |
| Alt+Shift+A | agent mode: your coding agent in a tile, its files opened live beside it |
| Alt+Shift+M | browser mode (the browser plugin, a preview): the workspace's folders close (unsaved files asked about first) and the browser opens there; again: focus it, or close it when focused. While it has the focus: Ctrl+L search, Ctrl+T / Ctrl+W tabs, Ctrl+= / Ctrl+- zoom |
| Alt+C · Alt+V | copy · paste |
| Alt+Shift+P · Alt+Shift+C | plugins (lazy.nvim) · VVIM's config |
| F12 · Shift+F12 · F2 · Ctrl+. · Ctrl+Shift+I | definition · references · rename · code actions · format |
| Esc | closes any popup |

**Notebooks:** Shift+Enter runs a cell and moves on, Ctrl+Enter runs it in place,
Ctrl+C stops the kernel. Esc enters CELL mode: j/k move, a/b add above/below, dd deletes,
m/y make markdown/code, 00 restarts the kernel, K picks another kernel, v lists the kernel's
variables, Enter edits. The current cell's ▶ run, + below and × can be clicked, and completion
offers what the running kernel knows.

**File tree:** j/k move, Enter/l open, v split, h close folder, a / A new file / folder,
m menu, r refresh, W collapse all. Right-click a file or code for more.

## Configuration

Alt+, opens the settings page: switches, sliders, and dropdowns of real choices (installed
fonts, themes, filter lists, your plugins), with the file manager for folders and a colour
picker for colours; you can still type your own value into a dropdown. Changes apply at once and are kept in
`~/.local/state/vvim/state.lua`; what you set in `~/.config/vvim/vvim.lua` wins (the file
lists every setting, commented out):

```lua
require("vvim").setup({
  layout = "niri",
  theme = "kanagawa-dragon",           -- or "omarchy/<name>", or your own palette file
  editor = { relative_numbers = true },
  motion = { smooth_scroll = 120 },    -- ms; 0 = off
  plugins = { off = "noice.nvim" },    -- lazy.nvim plugins to skip
})
```

- **Neovim config:** `~/.config/vvim/init.lua`; add plugins as lazy.nvim specs in
  `~/.config/vvim/lua/plugins/`. Settings → plugins lists them, labelled **vvim** (the
  default set) or **lazy.nvim** (yours), with an on/off toggle.
- **Themes:** `kanagawa-dragon` (default), `bbs` (design 004), `base16-ocean`,
  `{hard,medium,soft}-everforest-{dark,light}`, every installed Omarchy theme (with its
  own Neovim colour scheme for the code), or
  `~/.config/vvim/themes/<name>.txt` (`name - #rrggbb` lines). Alt+T previews them.
- **VS Code:** settings → share → import from VS Code scans `~/.vscode/extensions` (and
  VSCodium's and Cursor's): colour themes become `vscode-<name>` themes, snippets go to
  `~/.config/vvim/snippets/`, and known extensions are written to
  `~/.config/vvim/lua/plugins/vscode.lua` (language servers through mason, plugins through
  lazy.nvim); the rest are listed. VS Code extensions themselves don't run in VVIM.
- **Rices:** settings → share (also on the first-start window) imports a rice from a folder
  or git URL, imports a theme (a palette `.txt`, an Omarchy `colors.toml` or theme folder),
  or exports yours (default `~/vvim-rice`). A rice is a folder with `settings.lua`
  (`state.lua`'s form), `themes/*.txt` and `plugins/*.lua` (lazy.nvim specs); importing
  never replaces your own files with the same name.
- **Python:** notebooks, Alt+R and the debugger use the folder's chosen Python,
  `$VIRTUAL_ENV`, or the nearest virtualenv, then `python3`.

<a id="better-settings"></a>

## Better settings for any Neovim

`vvim-better-settings.nvim` is VVIM's Neovim settings page as a plugin for plain Neovim:
every option and keymap on one page, for people who would rather not learn Lua first. VVIM
ships it built in (Settings › nvim view, editing, files, search, other, keymaps).

- **Every option** (~370), grouped as Neovim's own `:options` window groups them, each with
  a one-line description. Switches toggle, choices open a list, numbers and text ask for a value.
- **Keymaps** for normal, insert, visual and terminal mode: search them, add your own, give
  any mapping (even a plugin's) another key.
- **Plain Lua out:** what you change is saved as `vim.o.…` and `vim.keymap.set(…)` lines in
  `~/.config/nvim/lua/vvim-better-settings/saved.lua` and applied at startup, after your
  `init.lua`. Your `init.lua` is never touched.

It lives in this repository, in `plugins/vvim-better-settings.nvim`. With lazy.nvim:

```lua
{
  "fordgarcia/vvim",
  name = "vvim-better-settings.nvim",
  config = function(plugin)
    vim.opt.rtp:append(plugin.dir .. "/plugins/vvim-better-settings.nvim")
    vim.cmd.runtime("plugin/vvim-better-settings.lua")
  end,
}
```

Don't lazy-load it: at startup it only runs your saved file; the option list and the page
load when you open them. Then `:VvimBetterSettings`:

| Key | Does |
| --- | --- |
| Enter | change the setting; on a keymap, add another key for it (yours: change it) |
| r | back to Neovim's default |
| K | Neovim's full help for the option |
| a / d | add a keymap / delete one you added |
| / | search |
| Tab | options ↔ keymaps |
| ? | these keys |
| q, Esc | close |

Changed rows are marked ●. Needs Neovim 0.10 or newer; the option groups need 0.12 (older
versions list every option under "other").

## Roadmap

Next: the setup's plugins step as cards, then debug & test round 3 (debugging notebook cells
and tests), then Word files. The plan lives in
[docs/roadmap.md](docs/roadmap.md), the look in [docs/design/](docs/design/design.md), and
what changed in the [changelog](CHANGELOG.md).

## License

[GPL-3.0-or-later](LICENSE).

VVIM's own icons are [Codicons](https://github.com/microsoft/vscode-codicons) by Microsoft, under [CC BY 4.0](crates/vvim/data/codicon.LICENSE); the packages install the font to `/usr/share/fonts`.
With a Nerd Font installed, VVIM draws its icons and the file tree's file-type icons from it instead (Settings › appearance › icons); the file-type glyphs and colours follow [nvim-web-devicons](https://github.com/nvim-tree/nvim-web-devicons).

The base46 themes are [NvChad's base46](https://github.com/NvChad/base46) palettes, under the [MIT licence](crates/vvim/themes/base46.LICENSE); each credits its original theme in `crates/vvim/themes/base46.txt`.
