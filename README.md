# VVIM — versatile vim

Neovim in a tiling window. Neovim edits; VVIM lays its windows out as tiles, draws the
design (top bar, workspaces, file tree, statusline, welcome, popups) and owns the Alt keys.
Real Neovim runs underneath (`nvim --embed`), so your Vim keys, lazy.nvim and plugins work
unchanged.

![Six tiles, design 004](docs/design/VVIM%20%C2%B7%20six%20tiles.png)

```
vvim [files]            # starts Neovim with VVIM's own config (~/.config/vvim)
NVIM_APPNAME=nvim vvim  # VVIM on your existing Neovim config instead
vvim --settings         # every setting with its default
```

## Tiling

Four layouts, picked in Settings → layout (Alt+,) or cycled with Alt+Shift+V. Alt+arrows
move the focus, Alt+Shift+arrows resize, Ctrl+Alt+Shift+arrows move a tile, Alt+S splits
below; drag a gap to resize, Alt+drag a tile to move it.

| grid (default) | hyprland |
|---|---|
| ![grid](docs/screenshots/grid.png) | ![hyprland](docs/screenshots/hyprland.png) |
| Equal cells: 2 side by side, 4 as 2×2, 6 as 3×2. | Dwindle splits, as Hyprland: each new tile halves the focused one. |

| niri | vertical |
|---|---|
| ![niri](docs/screenshots/niri.png) | ![vertical](docs/screenshots/vertical.png) |
| Scrolling columns, as niri: tiles stand in a row that scrolls sideways with the focus. | Rows that scroll up and down with the focus, one tile tall. |

In `vvim.lua`: `layout = "grid"`, `"hyprland"`, `"niri"` or `"vertical"` (the old names
`dwindle`, `columns` and `stack` still work).

## Notebooks (.ipynb)

![notebook](docs/screenshots/notebook.png)

A `.ipynb` opens as cells you edit in Neovim (undo, search, macros all work across cells).
Outputs show under their cell: text, tables, errors, and plots, which VVIM draws in the
theme's colours. Cells run in a Jupyter kernel from your Python: the project's `.venv`,
`$VIRTUAL_ENV`, or `python3` (Settings → editor → notebook Python). It needs
`jupyter_client` and `ipykernel` (`pip install jupyter_client ipykernel`). Saving writes
standard nbformat 4 that Jupyter opens as usual.

- **Shift+Enter** runs the cell and moves to the next, **Ctrl+Enter** runs it in place,
  **Ctrl+C** stops the kernel.
- **Esc** (in normal mode) enters CELL mode: **j/k** move between cells, **a/b** add a cell
  above/below, **dd** deletes it, **m/y** make it markdown/code, **Enter** goes back to
  editing.
- The statusline shows the kernel, idle/busy and `cell n/m`.

The mock it follows: [notebook design](docs/design/VVIM%20%C2%B7%20notebook%20(.ipynb).png).

## Debugging

![debugger](docs/screenshots/debug.png)

**F9** sets a breakpoint (it moves with your edits), **F5** starts the debugger on the
focused file or continues, **F10 / F11 / Shift+F11** step over / into / out, **Shift+F5**
stops (again: hides the panel). The panel shows where the program is, the call stack
(click a frame to go there), the variables (click to open, wheel to scroll) and the output.

- **Python:** debugpy, from the same Python as Alt+R (the folder's chosen one,
  `$VIRTUAL_ENV`, the nearest virtualenv, `python3`): `pip install debugpy`.
- **C, C++, Rust:** gdb ≥ 14 (built with debug info first; a Cargo project builds its binary).
- **JavaScript, TypeScript:** js-debug (`vscode-js-debug-bin`).

## Settings

![settings, plugins section](docs/screenshots/settings-plugins.png)

Alt+, (or the gear) opens the settings page; every visible part of VVIM has a row there and
in `~/.config/vvim/vvim.lua`. Changes apply at once and are kept in
`~/.local/state/vvim/state.lua`; what you set in `vvim.lua` wins and shows locked.

- **editor:** relative line numbers, notebooks, plot size and colours.
- **debug:** the debug panel's width.
- **plugins:** every plugin lazy.nvim knows, labelled **vvim** (VVIM's default set) or
  **lazy.nvim** (your own specs in `~/.config/vvim/lua/plugins/`), each with an on/off
  toggle. A plugin turned off stays installed but isn't loaded (restart VVIM to apply). In
  `vvim.lua`: `plugins = { off = "noice.nvim,which-key.nvim" }`.

## Keys

Vim keys are Neovim's; VVIM's are tiling-window-manager keys on Alt (Alt+K lists them all):
Alt+Return terminal, Alt+W close tile, Alt+Shift+W close workspace, Alt+E open a file in a
new tile, Alt+P / Alt+F find file, Alt+B file tree, Alt+R run, Alt+arrows focus (Ctrl+W
h/j/k/l too), Alt+Shift+arrows resize, Ctrl+Alt+Shift+arrows move, Alt+S split below,
Alt+Shift+V next layout, Alt+Z wrap, Alt+T themes, Alt+, settings, Alt+O / Alt+D change
folder, Alt+C copy, Alt+V paste (files, terminals, prompts), Alt+Shift+P plugins
(lazy.nvim), Alt+Shift+C config workspace, Alt+I hover, Alt+1…0 workspaces, Alt+= / Alt+-
code size, Alt+Esc quit. Debug: F5 start/continue, F9 breakpoint, F10/F11/Shift+F11
step, Shift+F5 stop. Code: F12 definition, Shift+F12 references, F2 rename, Ctrl+.
code actions, Ctrl+Shift+I format, Ctrl+S save. Esc closes popups.

- **Mouse:** right-click a file or folder in the tree for open / split / rename / move /
  duplicate / copy path / terminal here / show in file manager / delete (to trash);
  right-click code for Neovim's menu plus references, rename, code actions, format.
- **File tree:** j/k move, Enter/l open, v open in a split, h close folder, a new file,
  A new folder, m menu, r refresh, W collapse all, Esc back to the tiles.

| welcome | file picker | run output |
|---|---|---|
| ![welcome](docs/design/VVIM%20%C2%B7%20welcome.png) | ![file picker](docs/design/VVIM%20%C2%B7%20file%20picker.png) | ![run output](docs/design/VVIM%20%C2%B7%20run%20output@1x.png) |

## Config and themes

- **Config:** `~/.config/vvim/init.lua` (Neovim, written on first start) and
  `~/.config/vvim/vvim.lua` (VVIM's settings, all listed and commented out). Plugins:
  lazy.nvim specs in `~/.config/vvim/lua/plugins/`. The first start opens a short setup page
  and downloads the default plugins (needs git and internet).
- **Theme:** design 004 (`bbs`) by default; `theme = "kanagawa-dragon"`, `"base16-ocean"`,
  `"{hard,medium,soft}-everforest-{dark,light}"`, every installed Omarchy theme as
  `"omarchy/<name>"`, or your own palette file in `~/.config/vvim/themes/<name>.txt`
  (`name - #rrggbb` lines). Alt+T opens the themes tray. The palette button in the top bar
  follows Omarchy's current theme and its switches.
- **Window:** opaque by default (`window.opaque`): Omarchy's transparency and blur are
  turned off for VVIM's window; set it to false to keep them.

## Build

Rust (2024 edition), GTK 4, Neovim ≥ 0.10.

```
cargo build --release          # target/release/vvim
cd packaging/arch && makepkg -si   # Arch package
```

The design (palette, layout, every screen) is in [docs/design/design.md](docs/design/design.md);
what comes next is in [docs/roadmap.md](docs/roadmap.md).

## License

GPL-3.0-or-later.
