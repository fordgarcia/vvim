# Roadmap

## Done (0.7.0-alpha.1 … alpha.18)
Base window on embedded Neovim; own NvChad-style config and `bbs` theme; workspaces, top bar, statusline, name tags, welcome (with quotes), mouse, blink, Omarchy follow; file tree; themes (built-in palettes, user `.txt`, every installed Omarchy theme) in a strip tray; opaque window on Hyprland; popups: keys (Alt+K), find file (Alt+P/F/E, creates new files), run (Alt+R), right-click menus, change folder (Alt+O/D); settings page (Alt+,) and first-start setup; copy/paste (Alt+C/V); plugins (Alt+Shift+P); optional command-line popup (noice); folderless new workspaces that close when left; gap-drag resize and Alt+drag move in every layout; layouts named grid / hyprland / niri / vertical; notebooks (.ipynb: cells in Neovim, outputs and plots, kernel via jupyter_client, CELL mode); Settings → plugins (on/off, vvim or lazy.nvim); relative line numbers; debugger (F5/F9/F10/F11, panel with stack, variables, output; debugpy, gdb, js-debug via the ported TileIDE client); smooth scrolling and scroll blits (at the display's own fractional scale); terminal padding; launch configs (Alt+L) and pytest (Alt+Shift+R, F8); Vim keys optional (modeless), zen mode (Alt+Shift+Z), text and icon sizes per part, Omarchy themes with their Neovim colour scheme, Alt+N new workspace.

## Next rounds
0. **User's list (2026-11-11), in this order:**
   - **Setup window:** the first-start page becomes a customisation window: checkboxes for each GUI part and each plugin, theme pick, import a rice, import a theme, skip.
   - **Rices:** import (from others' setups) and export (plugins + look for another device or person).
   - **Layouts adapted to `docs/design/001`** (geometry only, no gaps or corner radius, user): hyprland = dwindle (as now); niri = half-width columns with the previous one peeking at the left; vertical = full-width rows, the focused one filling the height and the one above peeking in as a strip, with a title bar (dot, name, `N of M`, ×). The README's `vertical.png` shows four tiles split inside one row and should be retaken.
   - **VS Code import:** colour themes and snippets converted; popular extensions matched to Neovim plugins (no extension host).
   - **Drag-and-drop arrangement** of the bars and panels (KDE Plasma's edit mode), after the per-part settings.
1. **Tile peeking:** tiles a layout pushes off-screen (niri columns) peek in from the window's edge with their name tag and a `+N` count, clickable to scroll there (design §8 "Peek"). Today an overflowed terminal or file is invisible.
2. **Debug & test, round 3:** debugging notebook cells in their kernel (`Session::connect`, TileIDE's `debug_cells`), debugging a test (F5 in the Tests popup), conditional breakpoints, breakpoints kept across restarts, launch configs from `vvim.lua`.
3. **Notebook, round 2:** the mock's cell boxes and clickable `▶ run · + below · ×` buttons; kernel restart and kernel picker; HTML tables drawn as tables; markdown rendered (bold, lists, LaTeX); completion from the kernel; variables view.
4. **Later:** IME + cursor shapes (`mode_info_set`); a VVIM community list on lazy.nvim; CRT/phosphor toggle (off by default, ≤3 flashes/s); markdown/PDF/docx viewers (pandoc); import of VS Code themes, snippets and grammars; a VVIM-drawn completion menu (`ext_popupmenu`).

## Proposals (not approved)
- **Audio visualizer:** opt-in `topbar.visualizer` (off by default). Bars in the top bar only while sound plays, captured with `pactl subscribe` + `parec` as TileIDE did (no audio library, nothing records in silence); cava optional.

## Known issues / not verified on the user's display
- Notebooks were verified headless only. Each change redraws every cell's decorations (fine for normal notebooks, slow for thousands of cells). Only the kernel named in the notebook (default python3) is started; no restart key yet.
- Plugins turned off in settings take effect after a restart.
- The cursor-drift fix (text runs fitted to cells) was verified only on Broadway, by forcing a mismatch.
- Smooth scrolling at fractional scales (alpha.16) was measured in tests and Broadway only; feel on the 1.25 display not checked.
- Real mouse feel: gap drag, Alt+drag, pointer shapes, wheel over popups.
- Clipboard (Alt+C/V) with other applications.
- The settings page has no slider drag (click or ←/→ only). Sections without settings yet (editor, alerts, keyboard, share, extensions, toolchains) are hidden.
- In the columns layout, a column is at least 480 px wide, so in a narrow window the unfocused column is half scrolled out of view (by design, niri-style).
