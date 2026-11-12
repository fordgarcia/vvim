# Roadmap

## Done (0.7.0-alpha.1 … alpha.24)
Base window on embedded Neovim; own NvChad-style config and `bbs` theme; workspaces, top bar, statusline, name tags, welcome (with quotes), mouse, blink, Omarchy follow; file tree; themes (built-in palettes, user `.txt`, every installed Omarchy theme) in a strip tray; opaque window on Hyprland; popups: keys (Alt+K), find file (Alt+P/F/E, creates new files), run (Alt+R), right-click menus, change folder (Alt+O/D); settings page (Alt+,) and first-start setup; copy/paste (Alt+C/V); plugins (Alt+Shift+P); optional command-line popup (noice); folderless new workspaces that close when left; gap-drag resize and Alt+drag move in every layout; layouts named grid / hyprland / niri / vertical; notebooks (.ipynb: cells in Neovim, outputs and plots, kernel via jupyter_client, CELL mode); Settings → plugins (on/off, vvim or lazy.nvim); relative line numbers; debugger (F5/F9/F10/F11, panel with stack, variables, output; debugpy, gdb, js-debug via the ported TileIDE client); smooth scrolling and scroll blits (at the display's own fractional scale); terminal padding; launch configs (Alt+L) and pytest (Alt+Shift+R, F8); Vim keys optional (modeless), zen mode (Alt+Shift+Z), text and icon sizes per part, Omarchy themes with their Neovim colour scheme; first-start window (look, parts, plugins, share) and rices (import from folder or git, theme import, export); matching gutter; bold / italic code toggles; niri and vertical layouts as in `docs/design/001` (peek, title bars); VS Code import (themes, snippets, extensions → servers/plugins); unsaved-changes window (Alt+U, on quit); plugin search on GitHub (its own box in the plugins section); language servers installed per language; fuller syntax colours.

## Next rounds
0. **User's list (2026-11-11), in this order:**
   - **Drag-and-drop arrangement** of the bars and panels (KDE Plasma's edit mode), after the per-part settings.
1. **Tile peeking (next, agreed 2026-11-12):** tiles a layout pushes off-screen (niri columns) peek in from the window's edge with their name tag and a `+N` count, clickable to scroll there (design §8 "Peek"). Today an overflowed terminal or file is invisible.
   - **A toggle, off by default:** new setting `tiles.peek_tags` (layout section, a `DEFS` row, so also in `vvim.lua`). Off draws exactly what VVIM draws today; nothing else in the layout changes with it.
   - **Keep today's look:** the current style stays the default, so the plain Neovim/Vim look (tiles edge to edge, no badges) is always one switch away. Turning it on adds only the edge strips, name tags and `+N`; `tiles.peek` (px of the neighbouring column) stays its own setting.
   - Before building: headless snapshots of today's grid / niri / vertical layouts as the reference the "off" state must still match pixel for pixel.
2. **Debug & test, round 3:** debugging notebook cells in their kernel (`Session::connect`, TileIDE's `debug_cells`), debugging a test (F5 in the Tests popup), conditional breakpoints, breakpoints kept across restarts, launch configs from `vvim.lua`.
3. **Notebook, round 2:** the mock's cell boxes and clickable `▶ run · + below · ×` buttons; kernel restart and kernel picker; HTML tables drawn as tables; markdown rendered (bold, lists, LaTeX); completion from the kernel; variables view.
4. **Later:** IME + cursor shapes (`mode_info_set`); a VVIM community list on lazy.nvim; CRT/phosphor toggle (off by default, ≤3 flashes/s); markdown/PDF/docx viewers (pandoc); exact VS Code token colours per highlight group, `.code-snippets` files; a VVIM-drawn completion menu (`ext_popupmenu`).

## Proposals (not approved)
- **Audio visualizer:** opt-in `topbar.visualizer` (off by default). Bars in the top bar only while sound plays, captured with `pactl subscribe` + `parec` as TileIDE did (no audio library, nothing records in silence); cava optional.

## Known issues / not verified on the user's display
- README `niri.png` and `vertical.png` predate the alpha.21 layouts (`vertical.png` shows tiles split inside one row); retake them from the `numpy` scratch workspace.
- Notebooks were verified headless only. Each change redraws every cell's decorations (fine for normal notebooks, slow for thousands of cells). Only the kernel named in the notebook (default python3) is started; no restart key yet.
- Plugins turned off in settings, and plugins added from the search, take effect after a restart. A searched plugin's own dependencies are fetched only if lazy.nvim finds them (telescope's plenary was not). The search finds Lua plugins by name only (no Vim-script-only plugins), and GitHub allows ~10 searches a minute without a login.
- Language servers that need a toolchain (gopls: Go, jdtls: Java 21, npm-based ones: Node) fail to install without it; the message points to :Mason.
- The cursor-drift fix (text runs fitted to cells) was verified only on Broadway, by forcing a mismatch.
- Smooth scrolling at fractional scales (alpha.16) was measured in tests and Broadway only; feel on the 1.25 display not checked.
- Real mouse feel: gap drag, Alt+drag, pointer shapes, wheel over popups.
- Clipboard (Alt+C/V) with other applications.
- The settings page has no slider drag (click or ←/→ only). Sections without settings yet (alerts, keyboard, extensions, toolchains) are hidden. Rices carry settings, themes and plugin specs, not key binds (`vvim.bind` lives in vvim.lua).
- In the columns layout, a column is at least 480 px wide, so in a narrow window the unfocused column is half scrolled out of view (by design, niri-style).
