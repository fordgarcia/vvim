<div align="center">

# VVIM

**versatile vim: real Neovim in a tiling, riceable window**

[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0--or--later-6B9E63)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.8.0--alpha.42-B9A05E)](CHANGELOG.md)
[![Neovim](https://img.shields.io/badge/Neovim-%E2%89%A5%200.10-4C827D?logo=neovim&logoColor=white)](https://neovim.io)
[![Platform](https://img.shields.io/badge/platform-Linux%20%C2%B7%20GTK%204-B06482)](#installation)

[Why VVIM](#why-vvim) · [Also in the box](#also-in-the-box) · [Themes](#themes) · [Installation](#installation) · [Usage](#usage) · [Configuration](#configuration) · [Roadmap](#roadmap)

![VVIM's default rice: the welcome page](docs/screenshots/welcome.png)

![VVIM's vrex rice: the sidebar with the file tree, and the welcome tile](docs/screenshots/vrex.png)

*Two rices, one editor. Same keys, different outfit.*

</div>

VVIM is Neovim with a real window around it. Neovim does the editing, exactly as you
know it: your keys, your config, your plugins. VVIM draws everything else: tiles,
workspaces, a file tree, popups, and a few things a terminal can't do at all.

No weeks of config. No plugin archaeology. Open it and type.

## Why VVIM

### 1. Easy to learn

![The settings page beside a Python file](docs/screenshots/settings.png)

Everything you can see is a switch. Don't like the clock? Off. Want the tree on, the
bars thinner, the corners rounder? It's all in Alt+, with a name, a short sentence and a
toggle. No Lua required (it's there if you want it).

Vim keys are welcome but not required: turn them off and VVIM behaves like any editor,
with Ctrl+S, Ctrl+Z and Shift+arrows. The mouse works everywhere: click, drag a gap to
resize, Alt+drag a tile to move it. Forgot a key? Alt+K lists them all.

### 2. Agent mode

![Claude Code in agent mode, with the file it just edited open beside it](docs/screenshots/agent.png)

Run your coding agent (Claude Code, Codex, Gemini, Aider, whichever you have) in a tile.
Every file it writes opens next to it, at the line it changed. You watch it work instead
of asking "what did you just do?". Your own saves stay yours: they don't count as the
agent's. When it goes quiet, its file tile tidies itself away.

Tell VVIM your agent's command once (Settings › editor › agent commands). Then
Alt+Shift+A, pick the agent, pick a folder. That's the whole manual.

### 3. Browser mode

![Browser mode with Wikipedia open](docs/screenshots/browser.png)
<sub>Page: Wikipedia, "Vim (text editor)", CC BY-SA 4.0.</sub>

Docs open in a tile, not in another window you have to Alt+Tab to. Tabs live in the
sidebar, the address in the tile's header, ads get blocked, trackers get ignored.
Alt+Shift+M turns a workspace into a browser (it asks about unsaved files first, only if
there are any).

It's a real browser engine (WebKitGTK), loaded only when you use it, so the editor stays
light when you don't.

### 4. Notebooks

![A Jupyter notebook with a table and a plot](docs/screenshots/notebook.png)

Open an `.ipynb` and it's just Neovim: cells you edit with your keys, outputs under them,
tables as tables, plots as plots. Markdown cells render, math included. The kernel comes
from your project's virtualenv. Shift+Enter runs a cell. No browser tab, no server to
babysit.

### 5. PDF viewer

![A PDF open in a tile](docs/screenshots/pdf.png)
<sub>PDF: Wikipedia, "Kepler's laws of planetary motion", CC BY-SA 4.0.</sub>

Papers and manuals open in a tile like any file: scroll with the wheel, zoom, select
text, search with `/`, and dark pages for late nights. Alt+Shift+O opens its contents:
the headings (its bookmarks, or the lines set in larger type) and the pages as thumbnails,
each a click away. Markdown files and notebooks get the same headings panel. Read the spec
next to the code that ignores it.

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

A theme colours the whole window, code included. Alt+T previews them live: `bbs` (the
default), `rex`, kanagawa, everforest, base16-ocean, any palette file you write, and every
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
| Alt+Shift+Z · Alt+Shift+O | zen mode · contents of a PDF, Markdown file or notebook (headings, pages) |
| Alt+R · Alt+L | run the file · pick a `.vscode/launch.json` config for Alt+R and F5 |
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

Next: small workspace leftovers, then notebooks round 3 (display math, debugging cells,
see-through windows), then moving the bars and panels to other edges. The plan lives in
[docs/roadmap.md](docs/roadmap.md), the look in [docs/design/](docs/design/design.md), and
what changed in the [changelog](CHANGELOG.md).

## License

[GPL-3.0-or-later](LICENSE).

The vrex rice's icons are [Codicons](https://github.com/microsoft/vscode-codicons) by Microsoft, under [CC BY 4.0](crates/vvim/data/codicon.LICENSE); the packages install the font to `/usr/share/fonts`.
