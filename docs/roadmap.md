# Roadmap

## Done (0.7.0-alpha.1 … alpha.28)
Base window on embedded Neovim; own NvChad-style config and `bbs` theme; workspaces, top bar, statusline, name tags, welcome (with quotes), mouse, blink, Omarchy follow; file tree; themes (built-in palettes, user `.txt`, every installed Omarchy theme) in a strip tray; opaque window on Hyprland; popups: keys (Alt+K), find file (Alt+P/F/E, creates new files), run (Alt+R), right-click menus, change folder (Alt+O/D); settings page (Alt+,) and first-start setup; copy/paste (Alt+C/V); plugins (Alt+Shift+P); optional command-line popup (noice); folderless new workspaces that close when left; gap-drag resize and Alt+drag move in every layout; layouts named grid / hyprland / niri / vertical; notebooks (.ipynb: cells in Neovim, outputs and plots, kernel via jupyter_client, CELL mode); Settings → plugins (on/off, vvim or lazy.nvim); relative line numbers; debugger (F5/F9/F10/F11, panel with stack, variables, output; debugpy, gdb, js-debug via the ported TileIDE client); smooth scrolling and scroll blits (at the display's own fractional scale); terminal padding; launch configs (Alt+L) and pytest (Alt+Shift+R, F8); Vim keys optional (modeless), zen mode (Alt+Shift+Z), text and icon sizes per part, Omarchy themes with their Neovim colour scheme; first-start window (look, parts, plugins, share) and rices (import from folder or git, theme import, export); matching gutter; bold / italic code toggles; niri and vertical layouts as in `docs/design/001` (peek, title bars); VS Code import (themes, snippets, extensions → servers/plugins); unsaved-changes window (Alt+U, on quit); plugin search on GitHub (its own box in the plugins section); language servers installed per language; fuller syntax colours; keybinds section (change / press keys / done), setup again (F2); browser plugin (preview: WebKitGTK, tabs in the tree, search bar, privacy defaults, ad blocking with Brave's engine); lazy-load (idle pages and kernels stop).

## Next rounds
0. **Browser, finish (user, 2026-11-12):**
   - Check on the user's display: pages, tabs, search bar, keys, downloads, permissions, blocking on real pages, idle unload (signatures, page load, frame-safe rewrites and list compiling were verified headless in alpha.26).
   - Userscripts and userstyles (Greasemonkey / Stylus style) from `~/.config/vvim/web/`.
   - Per-site switches (blocking off for a site, permission prompts instead of global allow/deny).
   - Browser extensions when WebKitGTK ships WebExtensions (Igalia's 2026 plan).
0. **User's list (2026-11-11), in this order:**
   - **Drag-and-drop arrangement** of the bars and panels (KDE Plasma's edit mode), after the per-part settings.
1. **Tile peeking (next, agreed 2026-11-12):** tiles a layout pushes off-screen (niri columns) peek in from the window's edge with their name tag and a `+N` count, clickable to scroll there (design §8 "Peek"). Today an overflowed terminal or file is invisible.
   - **A toggle, off by default:** new setting `tiles.peek_tags` (layout section, a `DEFS` row, so also in `vvim.lua`). Off draws exactly what VVIM draws today; nothing else in the layout changes with it.
   - **Keep today's look:** the current style stays the default, so the plain Neovim/Vim look (tiles edge to edge, no badges) is always one switch away. Turning it on adds only the edge strips, name tags and `+N`; `tiles.peek` (px of the neighbouring column) stays its own setting.
   - Before building: headless snapshots of today's grid / niri / vertical layouts as the reference the "off" state must still match pixel for pixel.
2. **Debug & test, round 3:** debugging notebook cells in their kernel (`Session::connect`, TileIDE's `debug_cells`), debugging a test (F5 in the Tests popup), conditional breakpoints, breakpoints kept across restarts, launch configs from `vvim.lua`.
3. **Notebook, round 2:** the mock's cell boxes and clickable `▶ run · + below · ×` buttons; kernel restart and kernel picker; HTML tables drawn as tables; markdown rendered (bold, lists, LaTeX); completion from the kernel; variables view.
4. **Later:** IME + cursor shapes (`mode_info_set`); a VVIM community list on lazy.nvim; CRT/phosphor toggle (off by default, ≤3 flashes/s); markdown/PDF/docx viewers (pandoc); exact VS Code token colours per highlight group, `.code-snippets` files; a VVIM-drawn completion menu (`ext_popupmenu`).

5. **VVIM on Windows, macOS and every Linux distribution (user's plan, 2026-11-12).** Order: (1) a Flatpak for all Linux distributions, (2) the editor on Windows and macOS without the browser, (3) browser backends there.
   - Core (GTK4 + Neovim) builds on all three, but each needs its own packaging: GTK4's DLLs on Windows (MSYS2), a GTK bundle on macOS (no native look), Neovim found or shipped beside VVIM.
   - Linux distributions: a **Flatpak** on the GNOME runtime would ship GTK4 *and* WebKitGTK 6.0 + GStreamer codecs, so the browser plugin needs no install at all there (it would answer the "enable and play" proposal below for Flatpak users). Native packages: `install_browser` hardcodes pacman (Debian/Fedora names differ).
   - Browser: WebKitGTK doesn't exist on Windows/macOS. There it would be WebView2 (Windows, Chromium) and WKWebView (macOS), each a separate backend behind `browser.rs`, likely with different privacy features (content blockers exist on WKWebView; WebView2 has request filtering).
   - Desktop-specific parts to guard per platform: Hyprland opacity (`hyprctl`), Omarchy theme following, `/usr/lib` paths, `curl` (blocklists, GitHub search), Alt keys (on macOS Option types characters, so the tiling keys need another modifier there).

## Proposals (not approved)
- **Browser plugin, "enable and play" (asked 2026-11-12, awaiting the user's pick):** WebKitGTK (139 MB) and the codecs are system libraries, so some root install is unavoidable; bundling them is impractical (size, GPU/process helpers, security updates). Options: (A, recommended) keep the plugin row, run the one `sudo pacman` in a terminal tile, then open browser mode by itself once WebKit loads, so the password is the only step; (B) make `webkitgtk-6.0 gst-plugins-bad gst-libav` hard dependencies of the vvim package (zero steps, but ~143 MB for everyone); (C) `pkexec` with a password dialog: the user's system runs no polkit agent, so it would fail there.
- **Audio visualizer:** opt-in `topbar.visualizer` (off by default). Bars in the top bar only while sound plays, captured with `pactl subscribe` + `parec` as TileIDE did (no audio library, nothing records in silence); cava optional.

## Known issues / not verified on the user's display
- The browser plugin (preview) has run headless only. No browser extensions (WebKitGTK has none); fingerprinting protection is partial (no LibreWolf-style resistFingerprinting); uBlock scriptlets and `removeparam` rules don't convert to WebKit's format. Unloading a page loses its back/forward history and unsent form input.
- Lazy-load stops an idle notebook kernel, and its variables go with it.
- README `niri.png` and `vertical.png` predate the alpha.21 layouts (`vertical.png` shows tiles split inside one row); retake them from the `numpy` scratch workspace.
- Notebooks were verified headless only. Each change redraws every cell's decorations (fine for normal notebooks, slow for thousands of cells). Only the kernel named in the notebook (default python3) is started; no restart key yet.
- Plugins turned off in settings, and plugins added from the search, take effect after a restart. A searched plugin's own dependencies are fetched only if lazy.nvim finds them (telescope's plenary was not). The search finds Lua plugins by name only (no Vim-script-only plugins), and GitHub allows ~10 searches a minute without a login.
- Language servers that need a toolchain (gopls: Go, jdtls: Java 21, npm-based ones: Node) fail to install without it; the message points to :Mason.
- The cursor-drift fix (text runs fitted to cells) was verified only on Broadway, by forcing a mismatch.
- Smooth scrolling at fractional scales (alpha.16) was measured in tests and Broadway only; feel on the 1.25 display not checked.
- Real mouse feel: gap drag, Alt+drag, pointer shapes, wheel over popups.
- Clipboard (Alt+C/V) with other applications.
- The settings page has no slider drag (click or ←/→ only), and its scrollbar shows position but can't be dragged. Sections without settings yet (alerts, keyboard, extensions, toolchains) are hidden. Rices carry settings, themes and plugin specs, not key binds (`vvim.bind` lives in vvim.lua).
- In the columns layout, a column is at least 480 px wide, so in a narrow window the unfocused column is half scrolled out of view (by design, niri-style).
