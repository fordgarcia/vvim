<div align="center">

# VVIM

**versatile vim: real Neovim in a tiling, riceable window**

[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0--or--later-6B9E63)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.7.0--alpha.17-B9A05E)](CHANGELOG.md)
[![Neovim](https://img.shields.io/badge/Neovim-%E2%89%A5%200.10-4C827D?logo=neovim&logoColor=white)](https://neovim.io)
[![Platform](https://img.shields.io/badge/platform-Linux%20%C2%B7%20GTK%204-B06482)](#installation)

[Why VVIM](#why-vvim) · [Features](#features) · [Themes](#themes) · [Installation](#installation) · [Usage](#usage) · [Configuration](#configuration) · [Roadmap](#roadmap)

![VVIM: the welcome page](docs/screenshots/welcome.png)

</div>

VVIM runs Neovim underneath (`nvim --embed`) and draws everything around it: tiles,
workspaces, a file tree, a statusline, popups. Your Vim keys, lazy.nvim and plugins work
unchanged; VVIM adds tiling-window-manager keys on Alt, notebooks, a debugger, and a
look you can change down to every colour.

## Why VVIM

1. **Easy to learn, plug and play.** A first-start window to pick your look, the parts you
   want and your plugins (or skip it), a ready-made Neovim config
   (LSP, completion, treesitter, git signs) and Alt+K listing every key.
2. **Customizable down to every part.** Each visible part has a setting to show or hide it,
   with its own text and icon size; **zen mode** (Alt+Shift+Z) hides everything but your
   code. *Coming:* arranging the bars and panels by drag and drop.
3. **Vim keys optional, mouse throughout.** Turn Vim keys off (settings → editor) and VVIM
   behaves like any editor: no modes, Ctrl+S / Ctrl+Z / Ctrl+C / Ctrl+V, Shift+arrows to
   select. Click, drag gaps to resize, Alt+drag tiles, right-click for menus.
4. **A plugin manager in the settings** (lazy.nvim underneath) that **imports from VS Code**:
   its colour themes and snippets, and your extensions matched to language servers and
   Neovim plugins (Python, Ruff, Rust, Go, C/C++, ESLint, Prettier…).
5. **Rices and themes from others.** Import someone's rice (a folder or git URL) or a theme
   file in one step; every installed Omarchy theme works too, code colours included.
6. **Take your setup anywhere.** Export your settings, themes and plugins as a rice folder
   for another device or another person.
7. **Workspaces like a tiling window manager:** Alt+1…0, each with its own folder, tree and
   layout.

Neovim is a superb editor, but in a terminal it owns only a grid of characters: splits,
file trees, statuslines, pickers and pictures all have to be faked with text, one plugin
at a time, and an IDE setup means weeks of config. VVIM keeps Neovim as the editor and
gives it a real window:

| | Neovim in a terminal | VVIM |
|---|---|---|
| Editing, keys, plugins | Neovim | **the same Neovim** (`nvim --embed`), your config works |
| Windows | `Ctrl+W` splits | **tiles** in four tiling-WM layouts, moved with Alt keys or the mouse |
| Projects | one `:cd` per tabpage | **workspaces**, each with its own folder, tree and layout |
| Tree, pickers, statusline | plugins drawn in text | drawn by VVIM, one design, never in the way of your buffers |
| Notebooks, plots | plugins + an image protocol | **built in**: `.ipynb` cells in Neovim, plots drawn under them |
| Debugger, run, tests | nvim-dap etc. to configure | **built in**: F5, Alt+R, Alt+Shift+R work on first start |
| Scrolling | jumps line by line | **smooth**, at your display's own scale |
| Look | colourscheme + statusline plugin | **themes for the whole window**, follows Omarchy, a setting for every part |

**Purpose:** an IDE for people who live in tiling window managers, keyboard-first but fine
with the mouse. Vim keys stay Vim's (or off, if you prefer); everything VVIM adds is on Alt.

## Features

- **Tiling, four ways:** grid, hyprland (dwindle), niri (scrolling columns) and vertical.
  Drag a gap to resize, Alt+drag a tile to move it, Alt+Return for a terminal tile.
- **Workspaces:** each is a Neovim tabpage with its own folder, tree and layout (Alt+1…0).
- **File tree, pickers and popups:** find file, change folder, run output, keys list,
  right-click menus, all in one design (design 004, "BBS").
- **Jupyter notebooks (`.ipynb`):** cells edited in Neovim and boxed as in the design, outputs,
  tables and plots drawn under them, Markdown cells rendered (bold, lists, links, math, images), ▶ run · + below · × on the
  current cell, kernel from your project's virtualenv (switch it with K, restart with 00).
- **Debugger:** F5 / F9 / F10 / F11 with a panel for the call stack, variables and output
  (debugpy, gdb, js-debug).
- **Run (Alt+R):** Python, Node, shell, Lua, Ruby, Go, Java, C, C++ and Rust, with the
  project's virtualenv or Cargo project, or a `.vscode/launch.json` config (Alt+L).
- **Tests (Alt+Shift+R):** pytest on the test at the cursor, the file or everything, with
  each failure's report; F8 goes to the next failure.
- **Zen mode** (Alt+Shift+Z), **Vim keys off** for a modeless editor, and per-part text
  and icon sizes (top bar, statusline, tree, name tags, popups).
- **Smooth scrolling**, a settings page where every visible part has a row, and a
  ready-made Neovim config (lazy.nvim, treesitter, LSP via mason, completion, git signs).

## Screenshots

| grid | hyprland |
|---|---|
| ![grid](docs/screenshots/grid.png) | ![hyprland](docs/screenshots/hyprland.png) |
| **niri** | **vertical** |
| ![niri](docs/screenshots/niri.png) | ![vertical](docs/screenshots/vertical.png) |
| **notebook** | **debugger** |
| ![notebook](docs/screenshots/notebook.png) | ![debugger](docs/screenshots/debug.png) |

## Themes

A theme colours the whole window: tiles, tree, bars, popups and Neovim's syntax. `bbs`
(above) is the default; Alt+T previews the others live, and with Omarchy VVIM follows the
system theme.

| kanagawa-dragon | medium-everforest-dark |
|---|---|
| ![kanagawa-dragon](docs/screenshots/theme-kanagawa-dragon.png) | ![medium-everforest-dark](docs/screenshots/theme-medium-everforest-dark.png) |
| **soft-everforest-light** | **base16-ocean** |
| ![soft-everforest-light](docs/screenshots/theme-soft-everforest-light.png) | ![base16-ocean](docs/screenshots/theme-base16-ocean.png) |

<details>
<summary>Design mocks (design 004)</summary>

| six tiles | settings |
|---|---|
| ![six tiles](docs/design/VVIM%20%C2%B7%20six%20tiles.png) | ![settings](docs/design/VVIM%20%C2%B7%20settings.png) |
| **file picker** | **run output** |
| ![file picker](docs/design/VVIM%20%C2%B7%20file%20picker.png) | ![run output](docs/design/VVIM%20%C2%B7%20run%20output@1x.png) |

</details>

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

The first start opens a short setup page and downloads the default plugins (needs
internet).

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
| Alt+Shift+Z | zen mode |
| Alt+R · Alt+L | run the file · pick a `.vscode/launch.json` config for Alt+R and F5 |
| Alt+Shift+R · F8 | run the test at the cursor / file / all (pytest) · next failure |
| F5 · F9 · F10 / F11 / Shift+F11 · Shift+F5 | debug / continue · breakpoint · step over / into / out · stop |
| Alt+T · Alt+, · Alt+K | themes · settings · keys (change them in Settings › keybinds) |
| Alt+Shift+M | browser mode (the browser plugin, a preview): Ctrl+L search, Ctrl+T / Ctrl+W tabs, Ctrl+= / Ctrl+- zoom |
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
- **Themes:** `bbs` (design 004, default), `base16-ocean`, `kanagawa-dragon`,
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

## Roadmap

Next: debugging notebook cells and
tests, conditional breakpoints, and moving the bars and panels to other edges. See [docs/roadmap.md](docs/roadmap.md), the design in
[docs/design/design.md](docs/design/design.md) and the [changelog](CHANGELOG.md).

## License

[GPL-3.0-or-later](LICENSE).
