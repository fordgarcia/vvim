# Changelog

## VVIM 0.7.0-alpha.28 (2026-11-12): hide the browser's tabs

- **Fixed: Alt+B (and the top bar's tree button) didn't hide the tab list in browser mode.** It now shows and hides the tabs; the page takes the room. The file tree keeps its own shown/hidden state for when you leave browser mode.

## VVIM 0.7.0-alpha.27 (2026-11-12): browser keys, zoom, last tile keeps VVIM open

- **Fixed: Ctrl+W didn't close a tab** while the search bar was waiting for input (every new tab, by default). The browser's keys now come first there too; Ctrl+Backspace deletes a word in the search bar.
- **New: page zoom**: Ctrl+= (or Ctrl+Shift++, Ctrl+keypad +) zooms in, Ctrl+- out, Ctrl+0 back to the page-zoom setting. Rebindable in Settings › keybinds.
- **Changed: the top bar always shows in browser mode**, since the search bar is there, even if you hid it (or use zen mode); leaving browser mode hides it again.
- **Changed: Alt+W on the last tile** shows the welcome page instead of quitting VVIM (unsaved changes stay in their hidden buffer; quitting still asks). Alt+Esc quits.
- **YouTube** says the browser can't play its videos without the codecs: VVIM now says so when browser mode opens without them (`sudo pacman -S gst-plugins-bad gst-libav`), and installing the browser plugin installs them.

## VVIM 0.7.0-alpha.26 (2026-11-12): browser crash fixed, settings scrollbar

- **Fixed: VVIM crashed when browser mode opened** (Alt+Shift+M). Pages now open; the tab list shows their titles and the search bar their address.
- **Fixed: tracking removal and the HTTPS upgrade could replace a page with one of its embedded frames.** Only links you click in the page itself, and addresses you type, are cleaned and upgraded; embedded frames load as the site made them.
- **New: a scrollbar on the settings page** when a section has more rows than fit (plugins, keybinds…), showing where you are in the list.

## VVIM 0.7.0-alpha.25 (2026-11-12): keybinds in settings, browser plugin (preview), lazy-load

- **New: keybinds in settings** (Settings › keybinds). One row per action with its keys. Enter or a click asks **change** or **cancel**; after change, press the keys (hold Alt, Ctrl or Super, or use an F key). The window shows what you pressed and which action had those keys before; nothing changes until **done** (or Return), and **cancel** (or Esc) leaves it as it was. Saved to `state.lua`; `vvim.bind` and `bind = { … }` in `vvim.lua` still win and lock their rows.
- **New: run the first-start setup again** from settings (F2 switches between the setup and all settings), or with the `setup` action. Nothing needs reinstalling.
- **New, preview: the browser plugin** (Settings › plugins › browser, also on the setup's plugins page). Off by default; turning it on installs WebKitGTK in a terminal tile if it is missing. **Alt+Shift+M** switches browser mode: tabs in the tree's place, back / forward / reload and a search bar in the top bar, Vim keys off until you leave it (Alt keys keep working). Ctrl+L search bar, Ctrl+T / Ctrl+W new / close tab, Ctrl+Tab / Ctrl+Shift+Tab next / previous, Ctrl+R reload, Ctrl+[ / Ctrl+] back / forward. Alt+, in browser mode opens the browser's own settings (general, search, privacy, permissions, look).
  - Privacy by default, after LibreWolf and Brave: private mode (nothing kept on disk), ads and trackers blocked with Brave's filter engine on EasyList, EasyPrivacy and uBlock's lists, third-party cookies off, tracking prevention, http:// upgraded to https://, tracking parameters (utm_*, fbclid, gclid…) removed from addresses, Global Privacy Control, WebRTC off; camera, microphone, location and notifications refused unless turned on. Downloads go to ~/Downloads and never overwrite a file.
  - Browser extensions can't be installed yet: WebKitGTK doesn't support them.
- **New: lazy-load** (Settings › plugins, on by default, 30 idle minutes). The browser's pages close after that long out of browser mode (tabs stay and reload when you come back), and a notebook kernel stops after that long with nothing run (the next run starts a fresh one; its variables are gone).
- **Fixed:** Alt+W closes the tile again; an earlier draft had taken it for the browser.

## VVIM 0.7.0-alpha.24 (2026-11-12): the plugin search has its own box

- **Changed: plugin search is separate from the settings search.** The plugins section has its own search box at the bottom (↓ from the last row, or click it). It lists your installed plugins that match, then GitHub's. The settings search at the top left searches settings only and never asks GitHub. ↑ leaves the box, Enter jumps to the results.
- **Better GitHub results:** plugins are matched by name, so well-known ones like harpoon, telescope and oil come first. Plugins written only in Vim script (vim-fugitive) don't show.
- **Fixed:** removing your last searched plugin no longer makes lazy.nvim complain about an empty `lua/plugins/` at the next start.
- **Fixed:** if VVIM can't list the unsaved files when you quit, it stays open and tells you how to save, instead of quitting.

## VVIM 0.7.0-alpha.23 (2026-11-12): unsaved-changes window, plugin search, language servers, colours

- **New: the unsaved-changes window** (Alt+U, and whenever you quit or close the last tile or workspace with unsaved files). It lists each unsaved file with its added and removed lines, and offers **save all** (y), **discard & exit** (n) and **cancel** (Esc or c), by key or mouse. It replaces Neovim's question at the bottom of the window, which didn't take your keys.
- **New: plugin search** (settings → plugins, type a name). Besides your installed plugins it lists GitHub's Neovim plugins (most stars first); turning one on adds it to `lua/plugins/`, and lazy.nvim installs it at the next start. Turning it off again before then removes it.
- **New: language servers install themselves** on a language's first file (Python: pyright + ruff, HTML, CSS, JavaScript/TypeScript, JSON, Lua, Rust, Go, C/C++, shell, Markdown, YAML, TOML, Java), so you get completion, lint warnings and errors, and hover docs (Alt+I) without opening Mason. Setting **install language servers** (settings → plugins) turns it off. Function signatures now show while you type arguments.
- **Fixed: HTML, CSS, JSON and Markdown were barely coloured.** Tags, attributes, properties, CSS values, headings (each level its own colour), bold, italic, quotes, lists, links, escapes and TODO/NOTE comments now each have a colour, in every built-in theme.

## VVIM 0.7.0-alpha.22 (2026-11-12): import from VS Code

- **New: import from VS Code** (settings → share). Scans your VS Code extensions (and VSCodium's and Cursor's):
  - **colour themes** become VVIM themes named `vscode-<name>` (Alt+T), from each theme's editor and terminal colours;
  - **snippets** (from extensions and your VS Code user snippets) are copied where completion finds them;
  - **extensions** are matched: language servers (Python/Pylance → pyright, Ruff, rust-analyzer, Go, clangd, ESLint, Tailwind, YAML, Java, Lua, Docker, PHP, Vue, Svelte, TOML, Terraform, Prisma) install through mason, and Prettier, Auto Rename Tag, indent-rainbow, Rainbow CSV, Markdown All in One, Error Lens and WakaTime become their Neovim counterparts, all in `lua/plugins/vscode.lua` (restart VVIM to load them). Vim, GitLens, Jupyter, debugpy and the like are noted as already built in; the rest are listed as unmatched.
- A `lua/plugins/vscode.lua` you wrote yourself is never replaced.

## VVIM 0.7.0-alpha.21 (2026-11-12): niri and vertical layouts as designed

- **Changed: niri layout.** The column before the focused ones peeks in at the left edge, and two half-width columns fill the rest of the window, as in `docs/design/001/niri-style.png`.
- **Changed: vertical layout.** The focused tile fills the height and the one above (or below) peeks in as a strip; each tile has a title bar with a dot (green when focused, sand when unsaved), its file, `N of M` and a × that closes it (`docs/design/001/vertical-style.png`). `:split` / Alt+S add rows; `:vsplit` puts tiles side by side within a row.
- **New settings (layout):** **peek** (px of the neighbouring column or row; 0 = none, default 48) and **title bars** (vertical layout).
- Gaps and rounded corners from the references were left out, as decided.

## VVIM 0.7.0-alpha.20 (2026-11-12): matching gutter, bold and italic code

- **Fixed: the line numbers' background could differ from the editor's** (your screenshot in `docs/design/problems/`). New setting **matching gutter** (on by default): after any colour scheme, the number, sign and fold columns take the editor's background, and the cursor line's number takes the cursor line's.
- **Fixed: some Omarchy themes didn't colour the code** (hackerman, and others built on another theme plugin): the plugin they need is now fetched and loaded too, so the code looks as in your own Neovim, bold and italics included.
- **New: bold code and italic code** settings (on by default; also on the first-start window). Off removes bold or italics from the code whatever the colour scheme says; on again restores the scheme's own. VVIM's `bbs` theme now has bold keywords and functions.

## VVIM 0.7.0-alpha.19 (2026-11-11): first-start window, rices

- **New: the first-start window.** Four sections (Tab moves between them): **look** (theme, layout, fonts, Vim keys…), **parts** (a switch for each part of the window: top bar and its pieces, file tree, statusline, name tags, welcome, message line, command-line popup, zen), **plugins** (each plugin on or off), and **share**. Esc finishes, or skips it all.
- **New: rices.** Settings → share (and the first-start window): **import a rice** from a folder or a git URL, **import a theme** (a palette `.txt`, an Omarchy `colors.toml` or theme folder; it's used at once), and **export my rice** (your settings, themes and plugin specs into `~/vvim-rice` or another folder). Importing never replaces your own files with the same name, and a rice's settings are read, not run. Its plugins load after a restart.
- **Fixed:** the settings page showed an old version number (alpha.15).
- **Removed:** Alt+N (from alpha.18); the welcome line names Alt+1…9 for workspaces.

## VVIM 0.7.0-alpha.18 (2026-11-11): Vim keys optional, zen mode, sizes per part, full Omarchy themes

- **New: Vim keys can be turned off** (settings → editor → Vim keys, also on the first-start page). VVIM then has no modes: you always type, Ctrl+S saves, Ctrl+Z / Ctrl+Y undo / redo, Ctrl+A selects all, Ctrl+F finds, Shift+arrows or a mouse drag select (typing replaces the selection), Ctrl+C / X / V copy, cut and paste. The mode block leaves the statusline.
- **New: zen mode (Alt+Shift+Z).** Hides the top bar, statusline, message line, name tags and file tree; Alt+Shift+Z again brings them back. Also a setting (bars → zen mode).
- **New: text and icon sizes per part.** The top bar, statusline, file tree, name tags and popups each have their own text size (0 = the interface size, as before), and the top bar, statusline and tree have an icon size.
- **New: Omarchy themes in full.** Picking an `omarchy/<name>` theme now also colours the code with that theme's own Neovim colour scheme (fetched once on first use), not only the window.
- **Welcome line:** now reads `Alt+F file · Alt+D folder · Alt+1…9 workspace · Alt+B tree · Alt+K keys`.
- **README:** "Why VVIM" lists what VVIM is for; planned parts are marked *coming*.

## VVIM 0.7.0-alpha.17 (2026-11-11): README

- **README:** new "Why VVIM" section (what it adds to Neovim, and its purpose), a themes gallery, and every screenshot retaken at 1920 × 1080 (a 1536 × 864 window at 125 %). The main picture no longer shows the file tree.
- **Planned:** tiles pushed off-screen by a layout (niri) will peek in from the window's edge, so an overflowed terminal or file is never invisible.

## VVIM 0.7.0-alpha.16 (2026-11-11): smooth scrolling on scaled displays

- **Fixed: scrolling still lagged on scaled displays (e.g. 125 %).** VVIM drew the text at 200 % and the window shrank it to 125 % on every frame, which took about 60 ms a frame. The text is now drawn at the display's own scale, so a frame takes about 1 ms and scrolling and the glide are smooth. Text is also sharper there.

## VVIM 0.7.0-alpha.15 (2026-11-11): launch configs, tests

- **New: launch configs (Alt+L).** Pick a configuration from the workspace folder's `.vscode/launch.json` (comments and trailing commas are fine); Alt+R and F5 then run or debug that program with its arguments, environment and working folder, in this workspace. Pick "the focused file" to go back.
- **New: tests (Alt+Shift+R).** Runs pytest on the test at the cursor, else the focused test file, else everything, with the same Python as Alt+R. A popup lists each test (✓ ✗ ○) with the selected failure's report; Enter goes to where it failed, r runs again. **F8** goes to the next failure, with the popup open or closed. Needs pytest (`pip install pytest`).

## VVIM 0.7.0-alpha.14 (2026-11-11): smooth scrolling, no scroll lag

- **New: smooth scrolling.** A scroll glides into place (120 ms, eased; the cursor moves with it). Setting: motion → smooth scroll (ms, 0 = off); off when the system asks for reduced motion.
- **Fixed: scrolling lagged.** Each scroll step repainted the whole tile's text; now the picture moves and only the rows that came in are drawn.
- **Fixed:** a terminal's text touched the tile's edges; terminals now have side padding (Settings → layout → terminal padding).
- **Changed:** the settings page has no dotted lines between settings.
- **Changed:** the README has a new layout, with the welcome page and its file tree up front.

## VVIM 0.7.0-alpha.13 (2026-11-11): debugger

- **New: debugging.** F9 sets a breakpoint (a dot that moves with your edits), F5 starts the debugger on the focused file (or continues), F10 / F11 / Shift+F11 step over / into / out, Shift+F5 stops (press again to hide the panel). A panel on the right shows where the program is, the call stack (click a frame to go there), the variables (click to open; the wheel scrolls) and the output; the paused line is marked in the code. Python runs with debugpy from the same Python as Alt+R (`pip install debugpy`, or `python-debugpy`); C, C++ and Rust with gdb; JavaScript and TypeScript with js-debug. Setting: debug → debug panel width.

## VVIM 0.7.0-alpha.12 (2026-11-11): notebook fixes, same Python as Alt+R

- **Changed: notebooks use the same Python as Alt+R**: the one chosen for the folder, `$VIRTUAL_ENV`, or the nearest virtualenv up to the workspace folder (any name), then `python3`; the first of them with Jupyter installed.
- **Fixed:** `:w copy.ipynb` overwrote the notebook itself instead of writing a copy.
- **Fixed:** a cell whose kernel couldn't start stayed "running" forever.
- **Fixed:** reloading a notebook (`:e!`) left its old kernel running.
- **Fixed:** VVIM turned off relative line numbers your own Neovim config turned on; it now changes them only when you change the setting.
- **Fixed:** progress bars (tqdm, pip) in cell output showed every step; now only the latest.
- **Fixed:** a cell's final newline was dropped on save; old plot images no longer pile up in memory.

## VVIM 0.7.0-alpha.11 (2026-11-11): notebooks, plugins on/off, layout names

- **New: Jupyter notebooks (.ipynb).** Cells are edited in Neovim; outputs (text, tables, errors, plots in the theme's colours) show under each cell. Shift+Enter runs and moves on, Ctrl+Enter runs in place, Ctrl+C stops the kernel. Esc enters CELL mode: j/k move between cells, a/b add above/below, dd deletes, m/y markdown/code, Enter edits. The statusline shows the kernel, idle/busy and cell n/m. Needs `jupyter_client` + `ipykernel` in the project's `.venv`, `$VIRTUAL_ENV` or `python3`. Settings: editor → notebooks, notebook Python, plots, plot height, themed plots, output lines; bars → notebook kernel.
- **New: Settings → plugins.** Every plugin lazy.nvim knows, labelled vvim (VVIM's default set) or lazy.nvim (your own specs), with an on/off toggle (restart to apply). In `vvim.lua`: `plugins = { off = "noice.nvim" }`.
- **New: relative line numbers** (Settings → editor).
- **Changed: layouts are named after what they copy:** grid, hyprland (was dwindle), niri (was columns), vertical (was stack). Old names still work.
- **Changed:** no `~` marks below the last line of a file.

## VVIM 0.7.0-alpha.10 (2026-11-11): drag to resize and move tiles

- **New: drag a gap between tiles to resize them**, in every layout (the pointer turns into a resize arrow over a gap). The grid layout can now be resized at all, by mouse or Alt+Shift+arrows.
- **New: Alt+drag a tile** and drop it where it should go.
- **New: a new workspace left without a folder closes itself** when you switch away, unless it holds a file, a terminal or unsaved text.
- **Changed: settings with a fixed set of values** (layout, statusline, theme…) show as `◀ value ▶`: click an arrow to step back or forward, or use ←/→.
- **Fixed:** in the columns layout, a column scrolled out of view could draw outside the tiles' area.

## VVIM 0.7.0-alpha.9 (2026-11-11): first-start setup, quotes, new workspaces, new files

- **New: first-start setup.** The first time VVIM writes its config, a setup page opens with the main picks (theme, Omarchy, layout, fonts and sizes, tree, bars, quotes, command-line popup, blink, opaque window). Everything stays in Alt+, later.
- **New: quotes on the welcome** (Nietzsche, Seneca, Marcus Aurelius, Curie, Knuth…), a new one every 10 seconds. Settings: Welcome → quotes, quote time.
- **New: a new workspace has no folder** (it shows as "new", with no tree) and asks for one with the change-folder popup; Esc leaves it folderless.
- **New: new files from the file finder** (Alt+P / Alt+F / Alt+E): when nothing matches, Enter creates the typed path (folders too); Ctrl+N creates it at any time.
- **New: command-line popup** (Settings → bars, off by default): the `:` and `/` line in a centred popup, as in LazyVim (noice.nvim, downloaded when turned on; restart to apply).
- **New:** the theme row in settings steps through the installed themes with ←/→.
- **Fixed:** the cursor drifted away from the text along a line (cell width vs the font's drawn advance on fractional/HiDPI scales); text now fits its cells exactly.
- **Fixed:** the mouse wheel over a popup (settings, keys, file finder…) scrolled the tile under it; it now moves through the popup.
- **Fixed:** plugin popups made of two windows (noice's titled border) could hide their own text.

## VVIM 0.7.0-alpha.8 (2026-11-11): settings page, copy/paste, plugins key, welcome on folders

- **New: settings page (Alt+, or the gear)**: sections on the left (appearance, layout, tree, bars, motion, theme editor), rows on the right with toggles, 20-cell sliders (click or ←/→), choices (Enter or ←/→ cycle) and text/colour fields (Enter, type, Enter; Esc cancels). Typing searches every setting; Tab switches sections. Changes apply at once and are kept in `state.lua`; settings set in `vvim.lua` show locked.
- **New: Alt+C copies** the selection (visual mode or a mouse drag) to the system clipboard; **Alt+V pastes** in files, terminals and prompts.
- **New: Alt+Shift+P opens the plugin manager** (lazy.nvim).
- **Changed keys:** next layout is now Alt+Shift+V, the config workspace Alt+Shift+C.
- **Fixed:** `vvim <folder>` showed Neovim's folder listing (netrw) instead of the welcome page; the folder now becomes the workspace's folder with an empty tile. netrw is off (VVIM has its own tree).
- **Fixed:** plugin windows (lazy.nvim, hovers) were partly hidden under the file tree; they now sit on top, and a plugin's full-screen backdrop dims instead of blacking out.

## VVIM 0.7.0-alpha.7 (2026-11-11): change folder, themes tray with Omarchy's themes

- **New: change folder (Alt+O or Alt+D)** for the current workspace only: search folders under the parent folder, recent folders first (with "2h ago"), the folder's contents on the right. Enter changes here, Tab goes inside, Backspace (empty search) goes up, Ctrl+T opens it in a new workspace. Open tiles stay open; the tree and file search move.
- **Changed: themes (Alt+T) is now a tray**, as in TileIDE: the window dims and a row of colour strips sits at the bottom. ←/→ (or h/l) preview live, Enter keeps, Esc or a click outside goes back, a click on a strip previews it (a second click keeps it).
- **New: every installed Omarchy theme** is in the tray as `omarchy/<name>`, coloured through design 004's roles, so VVIM keeps its BBS look in that theme's colours. Your desktop theme doesn't change. Set it in `vvim.lua` with `theme = "omarchy/kanagawa"`.

## VVIM 0.7.0-alpha.6 (2026-11-11): tiling keys, right-click menus, themes list

- **New: TileIDE's tiling keys** alongside Vim's: Alt+W closes the tile (file or terminal), Alt+Shift+W the workspace, Alt+E opens a file in a new tile, Alt+F finds a file, Alt+S splits below, Alt+V switches layout (grid → columns → dwindle → stack), Alt+Z wraps lines, Alt+T themes, Alt+, settings, Alt+C a workspace on VVIM's config, Alt+I hover, Alt+Esc quits. Alt+arrows focus tiles, so Ctrl+W h/j/k/l is optional.
- **New: code keys**: F12 definition, Shift+F12 references, F2 rename, Ctrl+. code actions, Ctrl+Shift+I format.
- **New: right-click menus.** In the file tree (or `m` on a row): open, open in a split or a new workspace, new file / folder, rename, move, duplicate, copy path / relative path, terminal here, make it the workspace's folder, show in file manager, delete to the trash. Open files follow a rename or move. On code: Neovim's menu plus find references, rename symbol, code actions and format.
- **New: themes list (Alt+T)**: moving through it previews each theme; Enter keeps it, Esc goes back.
- **Changed:** Alt+Q no longer closes a tile; Alt+W does (as in TileIDE).

## VVIM 0.7.0-alpha.5 (2026-11-11): popups — keys, find file, run

- **New: the popup shell** (design 004 §12): centred over the dimmed tiles, a hard shadow, a header with a coloured tag, boxes titled on their border, a footer of keys. Esc closes any popup.
- **New: find file (Alt+P)**: type to filter the workspace's files (fuzzy; a piece of the file name wins, matched letters in Olive), with an info box (path, size, last change, git state) and a preview. Enter opens, Ctrl+V splits right, Ctrl+S below, Ctrl+T opens in a new workspace. The statusline shows PICKER and the message line the match count.
- **New: run (Alt+R)** saves and runs the focused file (Python, Node, shell, Lua, Ruby, Go, Java, C, C++, Rust) and shows its output: stdout, stderr in red, exit code and time, the command and its folder. Ctrl+C stops, Alt+R runs again, y copies the output; after closing, the message line keeps `ran file · exit 0 · ms`.
- **New: keys (Alt+K)**: every VVIM key from your current binds, grouped (workspaces, tiles, files, run, view, file tree, popups, Vim), repeated keys on one row, with a search.
- **Changed: Alt+K is the keys list** (design 004 §13), so Alt+H/J/K/L no longer move focus; Alt+arrows and Ctrl+W h/j/k/l do (`vvim.bind("alt", "h", "focus_left")` brings them back). The welcome's hint names Alt+P, Alt+B and Alt+K.

## VVIM 0.7.0-alpha.4 (2026-11-11): file tree, themes, opaque window

- **New: the file tree** (design 004 §9–10): Alt+B or the top bar's **tree** button. Guides, filled icons per file type, git marks (`M`, `A`, `?`), header buttons for new file, new folder, refresh and collapse all. Keys: j/k, Enter/l open (into the focused tile; a terminal tile gets a split), v open in a split, h close / go to the folder, a / A new file / folder, r refresh, W collapse all, Esc back to the tiles. Click a row to open it; the wheel scrolls. Shown or hidden is remembered.
- **New: colour themes** from design 004's palette files: `bbs` (design 004, default), `base16-ocean`, `kanagawa-dragon`, and Everforest hard/medium/soft in dark and light. Your own: `~/.config/vvim/themes/<name>.txt`. A theme colours VVIM and Neovim together; any `colors.*` you set yourself wins.
- **Changed: the window is opaque by default** (`window.opaque`): on Hyprland, Omarchy's window transparency and blur no longer apply to VVIM, so the design's background shows as drawn. Set `window.opaque = false` to keep them.
- New settings: `tree.*`, `topbar.tree_toggle`, `theme`, `window.opaque`, colours for the tree, icons and welcome stripes.

## VVIM 0.7.0-alpha.3 (2026-11-11): design 004 shell, first package

- **New: workspaces** are Neovim tabpages, each with its own tile layout: Alt+1…0 go to (or make) one, the top bar's `+` adds one, clicking a name switches. Switching back keeps every tile where it was.
- **New: the top bar** (design 004): VVIM wordmark, workspaces (the current one in a slanted Moss block), `+`, the clock, and the theme + settings block. The gear opens `vvim.lua` in a tile until the settings page exists.
- **New: Omarchy theme as a toggle.** Design 004 stays the default; the palette button (or `["theme.omarchy"] = true`) follows Omarchy's current theme and every switch you make in Omarchy, live. A theme not yet installed is fetched on the spot. The choice is kept in `~/.local/state/vvim/state.lua`.
- **New: the statusline's segments**: git branch, project folder, errors and warnings, `+added ~changed -removed`, language servers, file type; each can be turned off (`statusline.*`).
- **New: name tags** in each tile's corner (file name, or the shell for a terminal); the focused one in Moss with `[+]`.
- **New: the welcome** (VVIM art, "versatile vim", a hint line) in an empty tile; its hint and colours are settings.
- **New: mouse**: click to place the cursor and focus a tile, drag to select, the wheel scrolls; clicks on the top bar work.
- **New: blinking block cursor** (off with reduced motion or `cursor.blink = false`).
- **New: Esc closes popups** (lazy.nvim's window, plugin floats) unless the plugin uses Esc itself. Vim keys stay Vim's; VVIM's own keys stay on Alt.
- **New: Arch package** `vvim` (`packaging/arch-vvim`), with a desktop entry and icon.

## VVIM 0.7.0-alpha.2 (2026-11-11): VVIM's own Neovim setup

- **New: VVIM has its own Neovim config, like NvChad**, in `~/.config/vvim/` (Neovim runs with `NVIM_APPNAME=vvim`, plugins in `~/.local/share/vvim/`). Your terminal `nvim` and Omarchy's LazyVim are untouched. On first start VVIM writes `init.lua` (`require("vvim.distro").setup()`) and a `vvim.lua` listing every setting, commented out. Add plugins as lazy.nvim specs in `~/.config/vvim/lua/plugins/`. To run VVIM on another config: `NVIM_APPNAME=nvim vvim`.
- **New: a small default setup**: lazy.nvim, treesitter (parsers install on a language's first file), LSP servers through Mason, blink.cmp completion (Enter accepts), gitsigns, which-key. Ctrl+S saves; in insert mode Ctrl+Z undoes.
- **New: the "bbs" colour scheme** (design 004's palette) by default; `theme = "omarchy"` uses Omarchy's current Neovim theme and its background.
- **Fixed: transparent colour schemes showed a black background**; VVIM now draws `colors.bg` (or Omarchy's background) behind them.
- **Fixed:** Neovim's own ruler and mode text no longer show on the message line when VVIM's statusline is on.

## VVIM 0.7.0-alpha.1 (2026-11-11): Neovim in a tiling window

TileIDE becomes **VVIM (versatile vim)**: a new `vvim` binary that runs your real Neovim inside and lays its windows out as tiles. TileIDE 0.6.12 is the last TileIDE release.

- **New: `vvim [files]`** starts Neovim (0.10 or newer) with your own config: lazy.nvim, LazyVim and every plugin load unchanged. Arguments go to Neovim (`vvim --clean`).
- **New: tiles.** Every Neovim window is a tile. Layouts: `grid` (default: 1 full, 2–3 side by side, 2 × 2, 3 × 2…), `columns` (niri-style scrolling), `dwindle` (Hyprland-style), `stack` (vertical). `:split` stacks, `:vsplit` adds beside.
- **New keys:** Alt+Return terminal tile, Alt+Q close tile (asks about unsaved files on the last one), Alt+arrows / Alt+hjkl focus, Alt+Shift+arrows resize, Ctrl+Alt+Shift+arrows move, Alt+= / Alt+- code size. `<C-w>h/j/k/l` follow the tiles too.
- **New: design 004 statusline** (mode block, file, `[+]`, file type, `line:col  All`) and a message line under it. `statusline.source = "nvim"` shows your own (lualine…) instead.
- **New: everything is a setting.** `~/.config/vvim/vvim.lua` (or any Neovim config) calls `require("vvim").setup({ … })` and `.bind(mods, key, action)`; `vvim --settings` lists every key with its default. Bad keys and values are named on the message line. Changes apply live.
- **Safe exit:** closing the window is `:confirm qa`, so unsaved files are never lost.
