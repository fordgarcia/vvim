# Roadmap

## Done (0.7.0-alpha.1 … alpha.13)
Base window on embedded Neovim; own NvChad-style config and `bbs` theme; workspaces, top bar, statusline, name tags, welcome (with quotes), mouse, blink, Omarchy follow; file tree; themes (built-in palettes, user `.txt`, every installed Omarchy theme) in a strip tray; opaque window on Hyprland; popups: keys (Alt+K), find file (Alt+P/F/E, creates new files), run (Alt+R), right-click menus, change folder (Alt+O/D); settings page (Alt+,) and first-start setup; copy/paste (Alt+C/V); plugins (Alt+Shift+P); optional command-line popup (noice); folderless new workspaces that close when left; gap-drag resize and Alt+drag move in every layout; layouts named grid / hyprland / niri / vertical; notebooks (.ipynb: cells in Neovim, outputs and plots, kernel via jupyter_client, CELL mode); Settings → plugins (on/off, vvim or lazy.nvim); relative line numbers; debugger (F5/F9/F10/F11, panel with stack, variables, output; debugpy, gdb, js-debug via the ported TileIDE client).

## Next rounds
1. **Debug & test, round 2:** Alt+L launch configs (`.vscode/launch.json`: port TileIDE's `config/src/vscode.rs` `launch_configs`, `vvim_dap::plan_launch` is ready), Alt+Shift+R tests (pytest; port TileIDE's `src/tests_view.rs`), F8 next failure, debugging notebook cells in their kernel (`Session::connect`), conditional breakpoints, breakpoints kept across restarts.
2. **Notebook, round 2:** the mock's cell boxes and clickable `▶ run · + below · ×` buttons; kernel restart and kernel picker; HTML tables drawn as tables; markdown rendered (bold, lists, LaTeX); completion from the kernel; variables view.
3. **Later:** IME + cursor shapes (`mode_info_set`); a VVIM community list on lazy.nvim; CRT/phosphor toggle (off by default, ≤3 flashes/s); markdown/PDF/docx viewers (pandoc); import of VS Code themes, snippets and grammars; a VVIM-drawn completion menu (`ext_popupmenu`); per-grid partial scroll blits.

## Proposals (not approved)
- **Audio visualizer:** opt-in `topbar.visualizer` (off by default). Bars in the top bar only while sound plays, captured with `pactl subscribe` + `parec` as TileIDE did (no audio library, nothing records in silence); cava optional.

## Known issues / not verified on the user's display
- Notebooks were verified headless only. Each change redraws every cell's decorations (fine for normal notebooks, slow for thousands of cells). Only the kernel named in the notebook (default python3) is started; no restart key yet.
- Plugins turned off in settings take effect after a restart.
- The cursor-drift fix (text runs fitted to cells) was verified only on Broadway, by forcing a mismatch.
- Real mouse feel: gap drag, Alt+drag, pointer shapes, wheel over popups.
- Clipboard (Alt+C/V) with other applications.
- The settings page has no slider drag (click or ←/→ only). Sections without settings yet (editor, alerts, keyboard, share, extensions, toolchains) are hidden.
- In the columns layout, a column is at least 480 px wide, so in a narrow window the unfocused column is half scrolled out of view (by design, niri-style).
- `packaging/arch/PKGBUILD` `url` is set to `https://github.com/fordgarcia/vvim`. That is an assumption: change it to the real repository.
