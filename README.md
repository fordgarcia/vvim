<div align="center">

# VVIM

**versatile vim: real Neovim in a tiling, riceable window**

[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0--or--later-6B9E63)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.7.0--alpha.15-B9A05E)](CHANGELOG.md)
[![Neovim](https://img.shields.io/badge/Neovim-%E2%89%A5%200.10-4C827D?logo=neovim&logoColor=white)](https://neovim.io)
[![Platform](https://img.shields.io/badge/platform-Linux%20%C2%B7%20GTK%204-B06482)](#installation)

[Features](#features) · [Installation](#installation) · [Usage](#usage) · [Configuration](#configuration) · [Roadmap](#roadmap)

![VVIM: the welcome page with the file tree open](docs/screenshots/welcome.png)

</div>

VVIM runs Neovim underneath (`nvim --embed`) and draws everything around it: tiles,
workspaces, a file tree, a statusline, popups. Your Vim keys, lazy.nvim and plugins work
unchanged; VVIM adds tiling-window-manager keys on Alt, notebooks, a debugger, and a
look you can change down to every colour.

## Features

- **Tiling, four ways:** grid, hyprland (dwindle), niri (scrolling columns) and vertical.
  Drag a gap to resize, Alt+drag a tile to move it.
- **Workspaces:** each is a Neovim tabpage with its own folder, tree and layout.
- **File tree, pickers and popups:** find file, change folder, run output, keys list,
  right-click menus, all in one design (design 004, "BBS").
- **Jupyter notebooks (`.ipynb`):** cells edited in Neovim, outputs and plots drawn under
  them, kernel from your project's virtualenv.
- **Debugger:** F5 / F9 / F10 / F11 with a panel for the call stack, variables and output
  (debugpy, gdb, js-debug).
- **Run (Alt+R):** Python, Node, shell, Lua, Ruby, Go, Java, C, C++ and Rust, with the
  project's virtualenv or Cargo project, or a `.vscode/launch.json` config (Alt+L).
- **Tests (Alt+Shift+R):** pytest on the test at the cursor, the file or everything, with
  each failure's report; F8 goes to the next failure.
- **Smooth scrolling**, themes (built-in, your own palette files, every Omarchy theme),
  and a settings page where every visible part has a row.

## Screenshots

| grid | hyprland |
|---|---|
| ![grid](docs/screenshots/grid.png) | ![hyprland](docs/screenshots/hyprland.png) |
| **niri** | **vertical** |
| ![niri](docs/screenshots/niri.png) | ![vertical](docs/screenshots/vertical.png) |
| **notebook** | **debugger** |
| ![notebook](docs/screenshots/notebook.png) | ![debugger](docs/screenshots/debug.png) |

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

Vim keys are Neovim's. VVIM's own keys are on Alt (Alt+K lists them all):

| Keys | Action |
|---|---|
| Alt+Return · Alt+W · Alt+S | terminal · close tile · split below |
| Alt+arrows · Alt+Shift+arrows · Ctrl+Alt+Shift+arrows | focus · resize · move a tile |
| Alt+Shift+V | next layout (grid, niri, hyprland, vertical) |
| Alt+1…0 · Alt+Shift+W | workspaces · close workspace |
| Alt+P / Alt+F · Alt+E · Alt+B · Alt+O | find file · open in a new tile · file tree · change folder |
| Alt+R · Alt+L | run the file · pick a `.vscode/launch.json` config for Alt+R and F5 |
| Alt+Shift+R · F8 | run the test at the cursor / file / all (pytest) · next failure |
| F5 · F9 · F10 / F11 / Shift+F11 · Shift+F5 | debug / continue · breakpoint · step over / into / out · stop |
| Alt+T · Alt+, · Alt+K | themes · settings · keys |
| Alt+C · Alt+V | copy · paste |
| Alt+Shift+P · Alt+Shift+C | plugins (lazy.nvim) · VVIM's config |
| F12 · Shift+F12 · F2 · Ctrl+. · Ctrl+Shift+I | definition · references · rename · code actions · format |
| Esc | closes any popup |

**Notebooks:** Shift+Enter runs a cell and moves on, Ctrl+Enter runs it in place,
Ctrl+C stops the kernel. Esc enters CELL mode: j/k move, a/b add above/below, dd deletes,
m/y make markdown/code, Enter edits.

**File tree:** j/k move, Enter/l open, v split, h close folder, a / A new file / folder,
m menu, r refresh, W collapse all. Right-click a file or code for more.

## Configuration

Alt+, opens the settings page. Changes apply at once and are kept in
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
  `{hard,medium,soft}-everforest-{dark,light}`, every installed Omarchy theme, or
  `~/.config/vvim/themes/<name>.txt` (`name - #rrggbb` lines). Alt+T previews them.
- **Python:** notebooks, Alt+R and the debugger use the folder's chosen Python,
  `$VIRTUAL_ENV`, or the nearest virtualenv, then `python3`.

## Roadmap

Next: debugging notebook cells and tests, conditional breakpoints. See [docs/roadmap.md](docs/roadmap.md), the design in
[docs/design/design.md](docs/design/design.md) and the [changelog](CHANGELOG.md).

## License

[GPL-3.0-or-later](LICENSE).
