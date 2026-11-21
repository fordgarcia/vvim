# Changelog

## VVIM 0.8.0-alpha.80 (2026-11-21): Nerd Font icons, 96 NvChad themes, colour swatches

- **Icons:** Settings › appearance › icons. With a Nerd Font installed, VVIM draws every icon from it, and the file tree shows each file type's own coloured devicon (Python, Rust, Lua, Markdown, JSON, HTML…), as Neovim's nvim-web-devicons does. Without one, or with **vvim** picked, VVIM's own icons show.
- **96 more themes:** NvChad's base46 set (tokyonight, catppuccin, gruvbox, onedark, rose-pine, nord, everforest, solarized and many more), each colouring both VVIM and the code.
- **The theme list shows each theme's colours:** four rounded swatches after every name.
- **Colours as NvChad shows them:** the theme editor's rows show a rounded swatch, then the hex (`■ #181616`).

## VVIM 0.8.0-alpha.79 (2026-11-21): headings only where they help, sidebar / tree, a crash fix

- **Group headings only where no switch groups the rows:** the sidebar switch heads its width, place and button, so it has no heading; "tree sizes" and "tree rows" do, and their rows are indented under it.
- **Smaller groups:** statusline segments, command line, animation, typing, gutter, agent mode, documents, spacing, focus, tile labels, and more, each with the settings that belong together.
- **Sidebar / tree:** the tree's section is now "sidebar / tree" and its switch "sidebar (file tree)"; searching "sidebar" finds every row of it.
- **Fixed:** a crash when the settings list got shorter under the selection (deleting the last keymap in nvim keymaps while it was selected).

## VVIM 0.8.0-alpha.78 (2026-11-21): themes in their own colours, group labels, a search that finds the name first

- **Themes show their own colours:** focus, NORMAL, the wordmark, the active workspace and the welcome logo take the theme's accent (Omarchy themes: their own `accent`), INSERT is green, VISUAL magenta, COMMAND orange, TERMINAL cyan, and titles and tags a second hue. Before, most of these were the theme's green on every theme. Muted themes (kanagawa-dragon) use their brighter colours. bbs is unchanged.
- **Group labels in every settings section** (default rice): "top bar", "statusline", "reading and writing files", … above their rows.
- **The search finds the name first:** "number", "numbers" or ":set number" puts the `number` option at the top, then names that start with it, then rows that only mention it.
- **Codicons in the default rice's bars:** the tree, palette, settings, branch, folder and window buttons use the same icons as vrex.
- **Fixed:** the Neovim sections showed window options (number, wrap…) as the settings page's own window had them, so a toggle could flip the wrong way; options VVIM sets itself (statusline, command line height, tab line, relative numbers) no longer show there, since VVIM would undo them; a mapping on `+` no longer clashes with "add a keymap"; a hand-edited saved file that fails to load is never overwritten.

## VVIM 0.8.0-alpha.77 (2026-11-21): Neovim's own settings on the settings page, the default rice for new users

- **Every Neovim option on the settings page:** six new sections, nvim view, editing, files, search, other and keymaps, list all of Neovim's ~370 options with a one-line description each, grouped as Neovim's own `:options` window groups them. Switches toggle, choices open a list, numbers and text are typed. The settings search finds them too ("line numbers", "tab").
- **Keymaps:** nvim keymaps lists every normal, insert, visual and terminal mapping. Change what one does, clear one you added, or add one with the "add a keymap" row (`n <leader>w <cmd>w<cr>`).
- What you change is saved as plain Lua in `~/.config/vvim/lua/vvim-better-settings/saved.lua` and applied after your `init.lua`.
- **vvim-better-settings.nvim:** the same page as a plugin for any Neovim (`:VvimBetterSettings`); see the README's "Better settings for any Neovim".
- **Ctrl+Enter** switches the selected switch or plugin, and installs a found plugin, without opening it.
- **Settings are grouped:** every section's rows sit under the switch they depend on (the top bar's under "top bar", the keystrokes' under "show keystrokes", …), in the default rice too.
- **The help has room:** on wide windows the label and help column grows, so the help isn't cut beside empty space.
- **New users start on the default rice.** Your own rice choice stays as it is.

## VVIM 0.8.0-alpha.76 (2026-11-20): the double exposure as designed, centred welcome, crash fixes

- **Background on by default:** VVIM now starts with its own pictures, design 006's gold streaks behind the window. Settings › appearance › background › theme turns them off.
- **The logo's double exposure works like the design:** the letters show a second picture (by default a nebula), with the background picture blended over it and brightened. The new **logo picture** setting picks your own. Before, the letters showed the background itself, so a dark wallpaper left them as dark holes.
- **Dim level** now sets only how much the theme's colour covers the background (default 84 %).
- **The welcome is centred:** the logo and the quote sit in the middle of the tile, and a long quote wraps centred.
- **Faster:** the background is scaled once per window size instead of on every frame (about 5 ms less per frame at 1080p).
- **Fixed:** settings that VVIM removed (the welcome stripes and hint colours) no longer show "unknown setting" at start; an unreadable picture is tried once, not on every settings change; two crashes, when the arrange handles met a very small window and when the pointer was over an empty Neovim window.

## VVIM 0.8.0-alpha.75 (2026-11-20): your own wallpaper, a new welcome

- **Background picture:** Settings › appearance › background. Choose **custom** to show a picture of yours behind the window. Under it:
  - **apply to sidebar** and **apply to tiles** choose where the picture shows. In tiles it shows behind the text; cells with their own colour (selection, cursor line) stay solid.
  - **dim level** sets how much of the theme's colour covers the picture: 0 % shows the picture as it is.
- **New welcome (design 006):** a large VVIM wordmark with the quote under it, left of centre. Over a background picture, the wordmark shows the picture undimmed (a double exposure); at 0 % dim it fades into the picture. Without a picture it takes the theme's colour. The wordmark's font is a setting (welcome › logo font).
- The old welcome's stripes, ASCII art and their five colour settings are gone.

## VVIM 0.8.0-alpha.74 (2026-11-20): the new settings page, git on the branch

- **Settings (default rice), as in design 006:** no title bar or footer; the "settings" tag sits on the search box. The page is in the code font. The sections list has no title, and each setting shows its name in bold over a short line of help.
  - Settings that only matter under the one above them are indented beneath it.
  - Controls now fit their values: buttons for two to five choices (rice, corner style), switches for on and off, dropdowns with a drawn arrow, and sliders of 16 cells with their unit. Dropdown lists use the code font too.
- **Statusline:** the branch shows its changes, e.g. `main ~2`, and only the counts there are.
- **Fixed:** help lines for times in seconds lost their first letter ("Econds after the last key").

## VVIM 0.8.0-alpha.73 (2026-11-20): clearer dropdowns, plain selection, no tildes

- **Dropdown arrows** are drawn as a proper V that keeps its shape at small zoom (the old ▾ shrank to a dot).
- **Selected rows** in pickers, menus and settings are one lighter fill, without the coloured bar on their left.
- **No `~` after the end of a file**, in both rices. Settings › editor › end-of-file tildes brings them back.
- **Default rice, settings:** controls have a thin edge, so a dropdown still shows on the highlighted row.

## VVIM 0.8.0-alpha.72 (2026-11-20): a more Neovim-like default rice, steadier plugin cards

- **Plugins page:** moving the mouse over Discover no longer scrolls the cards. The half-shown row at the bottom no longer takes the focus under the pointer; click it or use the arrow keys to bring it up.
- **Default rice: title bars like Neovim's winbar.** Each tile names its file at the top, with `[+]` when unsaved, its folder, and × to close; the focused tile has a green square and a bold name. They replace the name tags in the corner, which could cover code. Settings › layout › title bars turns them off (the name tags come back).
- **Statusline:** no longer repeats the file (the title bar has it), and shows git changes, errors and warnings only when there are some.
- **Welcome:** the line of keys under the logo is gone; Alt+K lists every key.
- **Popups:** no more rows of keys at the bottom or key names in the title. The file picker's info box is gone: the file's lines, size, last change and git state are in the preview's title.
- **Settings:** each control sits right after its name instead of at the far edge; no version, counters or repeated section name. Settings that do nothing right now are dimmed and say why (corner radius while the corners are square, name tags while the title bars show the names). Sliders show their unit (14 px) and their empty cells are easier to see. Help lines no longer name keys.

## VVIM 0.8.0-alpha.71 (2026-11-20): a quieter plugins page

- **No more instructions on screen:** the plugins page no longer spells out keys and clicks ("next tab", "just type", "Enter · R · G · I", "back (Esc)", the hint lines under the cards and updates). The search field just says "Search plugins", and the back link names where it goes.
- **Details:** the buttons are Install, README, Open picture and GitHub; ← and → move between them and Enter presses one. The title shows the plugin's name; who made it is on the line below.
- **Discover:** one "All categories" menu (type to filter) replaces the row of category chips. Cards light up under the pointer and when chosen with the keys, and their Install buttons are quieter. A cut-off row at the bottom shows there are more.
- **Installed:** VVIM's own switches and your lazy.nvim plugins sit under their own headings. The "plugins off" list is left to `vvim.lua`, since each plugin's switch already shows it.
- **Updates:** the word "update" shows only on the row you're on.

## VVIM 0.8.0-alpha.70 (2026-11-20): a plugin marketplace, agent change signs

- **Plugins page (Settings › plugins):** a search field on top (just type), and three tabs. **Installed:** your plugins and VVIM's plugin switches, as before. **Discover:** about 1,300 plugins from awesome-neovim as cards with a picture, author, description, stars and an Install button, filtered by category chips. **Updates:** lazy.nvim's check, with "update all" or one at a time. Ctrl+Tab changes the tab, Ctrl+←/→ the category.
- **Details:** click a card (or Enter) for the plugin's page: who made it, last update, stars, license, open issues, a large picture, and buttons for Install / Remove, README (rendered beside the page), GitHub and Issues.
- **Install without a restart:** Install downloads and loads the plugin right away. Removing one still needs a restart.
- **Pictures:** clicking a plugin's picture no longer closes the settings. It opens beside the page, or full size inside the settings window when that is a popup (Esc or a click goes back).
- **Agent mode:** a green **+** beside each line the agent added or changed, a red **−** where it removed lines, counted from the file as it was when the agent started. They stay until the agent ends. Settings › editor › agent signs turns them off.
- New settings: plugin card width, plugin pictures (on Discover's cards), agent signs.

## VVIM 0.8.0-alpha.69 (2026-11-19): bigger plugin pictures, details, pictures in a tile

- **Plugin dropdown:** the picture is much larger (it fills the dropdown, up to twice its own size) and the dropdown takes what room the page has.
- **Details:** each plugin's dropdown now shows who made it, when it was last updated, its stars, license, language and open issues. Archived plugins say they are no longer maintained, in red. Details are kept for a day.
- **Open the picture:** click it (or press Shift+Enter) to open it in a tile of its own.

## VVIM 0.8.0-alpha.68 (2026-11-19): every Neovim plugin in Settings › plugins

- **Plugin catalog:** Settings › plugins now lists the plugins from the awesome-neovim list (about 1,300) under yours, each marked "not installed" with its category, so you can browse without searching. Switch one on and lazy.nvim installs it on the next start. The list is downloaded once and kept for a week.
- **A look at each plugin:** click a plugin (or press Enter on it) to open a short description and the first picture from its README under the row. Click it again or press Esc to close it. Space switches a plugin on or off.
- The search box at the bottom now looks through the catalog's names, categories and descriptions too, then asks GitHub for anything the catalog misses.

## VVIM 0.8.0-alpha.67 (2026-11-19): edit mode fixes, a settings switch for it, a new README

- **Edit mode:** grab a part anywhere on it or on its whole handle, not only by its six dots; parts that stay in place no longer show a grip, and the guide names the parts that move. A drag now ends even when the release gets lost on the way. A press on the top bar in edit mode no longer moves the window. Esc and the arrows work in browser mode too.
- **Settings › layout › edit mode:** a switch that opens edit mode (it isn't kept: Done or Esc ends it).
- **Setup:** Enter on the Keys step goes on to Plugins instead of switching your keys.
- **Fixes:** a very small image tile, notebook plot or setup logo no longer blanks the window or draws mirrored; an image edited while shown no longer keeps its old copies in memory, and images aren't reloaded after every notebook plot.
- **README:** new sections for the setup, the keybinds, edit mode ("Arrange it like KDE Plasma") and the Content Viewer (images, PDF, Markdown and HTML), and agent mode's cursor replay.

## VVIM 0.8.0-alpha.66 (2026-11-19): arrange the window by dragging

- **Arrange the window (Alt+Shift+G):** each part of the window gets a handle. Drag the sidebar (or the tree) to the left or right edge, the top bar or the statusline to the top or bottom, the debug panel to the left, right or bottom: the edges it can go to light up while you hold it. The eye on a handle hides or shows the part; hidden parts wait in the guide under "not on screen now". Without a mouse: Tab picks a part, the arrows move it, H hides it, Enter or Esc is done. Reset puts every part back. Everything you change is a normal setting, kept in state.lua.
- **Setup:** its Layout step is now this mode, on your own window; the Keys step shows Vim keys and plain keys as two cards with the keys each one means.

## VVIM 0.8.0-alpha.65 (2026-11-19): a step-by-step setup, images, sideways scrolling

- **New setup:** the first start opens a short setup: a welcome with your starting look ("Start with these defaults" or "Change them"), then Look, Layout, Keys and Plugins as steps with Back and Next, and a summary to finish ("Open a folder" or "Start empty"). Each rice has its own: vrex's shows on the first start, the default rice's the first time you switch to it. F2 still swaps it for all settings.
- **Images:** PNG, JPEG, GIF, WebP, BMP, ICO and TIFF files open as their picture, fitted to the tile and never enlarged; SVG stays text. Setting: `image.render`.
- **Sideways scrolling:** Shift+wheel scrolls sideways (wide lines with wrap off, notebook tables), as in other editors; a touchpad swipe that is mostly sideways scrolls sideways.
- **Settings:** the sections column has the same background as the page (it was a darker block, and stayed solid with transparency on); the chosen theme and rice are marked by a thin light edge instead of a ring around their border; a locked setting's box is rounded like the others and its text no longer runs to the edge; the search field shows focus as a lighter fill instead of a ring.
- **Fix: hover** on a switch, a field or a choice fills the control's own shape instead of a square around it.

## VVIM 0.8.0-alpha.64 (2026-11-19): a new default look

- **New defaults:** VVIM now starts in the vrex rice with the kanagawa-dragon theme, at 74 % zoom with an 11 px interface (15 px tree and popups), a slimmer top bar and statusline, the audio visualizer and the keys-pressed box on, the browser plugin on, and twilight pages for PDFs. The first-start setup page is where to change any of it. Your own settings are kept: only values you never changed follow the new defaults.
- **Agent mode** offers common coding agents by default (codex, gemini, aider, opencode, goose, amp, crush, cursor-agent, qwen): only the installed ones are listed; add others in Settings › editor › agent commands.

## VVIM 0.8.0-alpha.63 (2026-11-19): a menu on workspaces

- **Right-click a workspace** (the top bar's tabs, or the vrex sidebar's rows): rename…, move left, move right, change folder…, new workspace, close workspace. Renaming asks on the command line; an empty name goes back to the folder's. Moving swaps the two workspaces' numbers, so Alt+1…9 follow the new order.

## VVIM 0.8.0-alpha.62 (2026-11-19): headings land at the top, hover, one scrollbar style

- **Fix: contents headings** clicked above where you are reading now land at the top of the view and stay lit; before, the page settled with the heading mid-view and the heading above it lit.
- **Hover:** buttons and rows show they can be clicked: the pointer turns into a hand and the target gets a faint fill, in both rices and in popups.
- **One scrollbar style** everywhere, the PDF view's: lists, the settings page, popups, the sideways bar and the contents panel (which now has one). Notebook tables' bars use the same focus colour.
- **Pane headers (vrex)** show the file's name only; its folder is in the footer already. Setting: `rice.pane_path` (off).
- **Bigger × buttons** (24 px) on the contents panel, workspace rows, tree rows and the notice.

## VVIM 0.8.0-alpha.61 (2026-11-19): agent edits replayed live, PDF colour modes, sideways scrollbar; fixes

- **Agent mode follows the edit as it happens** (new default): each file the agent saves is replayed in its tile, the cursor walking through the changed lines; added lines light green, changed ones yellow, removed ones get a "− N lines removed" mark. The marks fade 2 s after. A save replays in about 1.5 s at most, so the tile keeps up with the agent. Several files saved at once are shown one after another. Move the cursor or type in the tile and the replay stops. Settings: `agent.follow` (cursor, or line for the old jump to the first change), `agent.follow_speed`. With reduced motion it jumps.
- **Document color mode** (replaces "dark PDF pages"): Day, Night (the old dark pages), Night Contrast, Sepia, Sepia Contrast, Twilight and Console, for the pages and the contents thumbnails. A config with dark PDF pages on starts in Night. Setting: `document.color_mode`.
- **Sideways scrollbar:** with wrap off (Alt+W), a tile whose lines are wider than it has a bar along its bottom; drag it or click it to scroll sideways. Setting: `tiles.hscrollbar`.
- **Workspaces (vrex):** the "N tiles" count after a workspace's name is now a setting, off by default: `tree.workspace_tiles`.
- **PDFs open at once:** the pages show straight away and the text (search, cursor) follows a moment later; a long PDF took about a second before anything showed.
- **Fix: clicking a heading in the contents** lit the heading above it; the clicked one stays lit now, and the cursor lands on the heading's own line, not near it.
- **Fixes (agent mode):** a big file an agent writes (over 4 MB) is no longer opened; an agent's temporary files are never shown; a failed open no longer moves the cursor in another file.

## VVIM 0.8.0-alpha.60 (2026-11-19): contents for PDFs and documents; UI fixes

- **Contents (Alt+Shift+O)**, in both rices: a panel at the left of a PDF, Markdown file or notebook.
  - **Headings:** the document's headings by level (like Heading 1, 2, 3), the one you are reading marked. Click one and it goes to the top of the view. A PDF's come from its bookmarks, or, when it has none, from the lines set in larger type than its text.
  - **Pages (PDFs):** every page as a small picture with its number; the page you are reading is ringed and stays in view. Click one to go there.
  - With the vrex rice, a contents button leads the pane's buttons. Settings: `contents.width`, `rice.contents_button`.
- **File tree (vrex):** a workspace's one folder is the heading only; its files start right under it.
- **Workspaces (vrex):** the count after a workspace's name reads "2 tiles".
- **Keys:** keys that do the same read "Alt+F / Alt+P" (it read like Alt+F then P).
- **Settings:** each setting's help is one short sentence in both rices; nothing is cut off mid-word.
- **Keys pressed box** sits above the panes' footers instead of over their counts.
- **Fix:** a page's title (find file, change folder) no longer shows its tile's name for a moment.
- **Audio visualizer:** quiet noise no longer leaves thin lines above the statusline.

## VVIM 0.8.0-alpha.59 (2026-11-19): create launch.json from the notice; fixes

With the vrex rice:
- **"create launch.json":** when Alt+L finds no `.vscode/launch.json`, the notice has a link that writes a starter one (run the focused file with debugpy) and opens it.
- **Settings:** the categories column has its own shade, as in the reference.
- **Fix:** find file's "3 matches" line no longer covers the panes' footers; the count is in the search field.

Fixes in both rices:
- Alt+L in a workspace without a folder says so, instead of reading the launch.json of the folder VVIM started in.
- Clicking a theme card while `theme` is set in vvim.lua says it is locked there (it said "not a valid value").

## VVIM 0.8.0-alpha.58 (2026-11-19): sliders you can drag; transparency back to 0

- **Sliders** can be held and dragged (before, only a click moved them). With the vrex rice they look as in the fixed design: a green track up to a light thumb, with tick marks.
- **Fix:** turning transparency back to 0 takes effect at once; before, it needed a restart.

## VVIM 0.8.0-alpha.57 (2026-11-18): the settings page and sidebar, to the design 003 reference

With the vrex rice:
- **Settings in groups:** appearance reads COLOUR, FRAME, CORNERS, CODE, INTERFACE and WELCOME, and settings that depend on another sit indented under it (frame font, pane gap and pane buttons under rice; corner radius under corner style).
- **Short help under each label** instead of a long line across the page.
- **Theme** as palette cards (click one), with its name, its place in the list and an **all themes** link to the Alt+T tray.
- **Rice and corner style** as small previews of each choice.
- **Sliders** with tick marks, a blue thumb and their unit ("8 px").
- **Search settings** is a quiet row at the top of the categories.
- **Notices** in a pane's message row get a ⚠, their subject in the code font, and a × to dismiss them.
- **Footer:** the mode is a filled pill; errors and warnings read ×0 ▲0.
- **Sidebar:** the folder's name is a small heading, and folders have chevrons.

## VVIM 0.8.0-alpha.56 (2026-11-18): design 003, closer to its mockups; crash fixes

With the vrex rice:
- **Icons:** the sidebar, file tree, pane buttons, menus and settings categories use the Codicons set (installed with the package as a font). The default rice keeps its own icons.
- **The sidebar's logo** no longer has the palette stripes. The palette button is filled while the themes tray is open.
- **Every page** (find file, change folder, keys, run, tests, variables, settings) has its own icon and only its name in the header. Details such as the folder or the exit code moved into the page and its footer.
- **Search fields** are slimmer, say what to type, and show the count inside on the right ("4 of 4 files", "74 actions").
- **Find file:** each file's folder follows its name, with its git letter at the right end.
- **Change folder:** "for workspace 1 … only" under the field; recent folders and "in <folder>" as groups; the chosen folder's contents with **open here** and **new workspace** buttons.
- **Keys:** a **change keys in settings** button; function keys read F5, F8…; Enter and Esc by name.
- **Run:** the command and folder at the top with the status (✓ exited 0 / × exited 1, the time) and **run again** (or **stop**); stderr lines get a red bar; the footer has the file and line counts.
- **Tests:** the counts and **run again** at the top; the selected test's report beside the list, with **open line N**.
- **Settings:** categories have icons; changing a key opens its row and moves the rows under it down instead of covering them.
- **Python menu:** a heading names the project; each Python's version sits on the right.
- **Unsaved changes:** each file shows its icon, name and folder.

Fixes:
- A notebook whose Python has no Jupyter kernel installed no longer crashes VVIM when the kernel menu opens; it says to install ipykernel.
- Run, tests and the debugger keep reading a program's output after a line that isn't UTF-8 (before, the output stopped and the program could hang).
- A window event that arrives while VVIM is busy with another is skipped instead of closing VVIM.
- Page titles and footers show with animations off ("change folder", not "folder").
- "1 line", "1 item" instead of "1 lines".

## VVIM 0.8.0-alpha.55 (2026-11-18): the vrex sidebar, design 003

- **The vrex sidebar's logo** now has the theme's colours as five small stripes after the VVIM wordmark; they change with the theme.
- **Sidebar headings** ("WORKSPACES", a notebook's "OUTLINE") are small uppercase labels, like the settings page's categories.
- This follows the vrex rice; there is no setting for it.

## VVIM 0.8.0-alpha.54 (2026-11-18): the settings page and every popup redesigned (vrex)

With the vrex rice and **popup style** set to `vrex` (the default):
- **Settings page:**
  - categories have small tinted tiles under LOOK / WORK / SYSTEM headings, and the selected category names the page (the "appearance · 26 settings" block is gone);
  - every control sits in one column right after its label, with the help under it;
  - choices with 2–5 options show them all as a segmented control (corner style, popup style…) when they fit;
  - sliders have a thicker track with their number in a box beside it;
  - an off switch keeps a visible edge;
  - a font row shows its font in that font.
- **Changing a key** (Settings › keybinds) opens under its row instead of a box over the page.
- **Find file:** the info box is gone; the preview's header shows the name, lines, size and git state.
- **Tests:** grouped under their file, with ✓ ✗ ⊘ marks and each test's time.
- **Variables:** a table with column names; sizes right-aligned.
- **Right-click menus:** line icons beside the items; the Python and launch menus mark the chosen row with a dot.
- **Themes (Alt+T):** palette cards with their names, the chosen one large.
- **Unsaved changes:** a centred dialog over the dimmed window. Discard sits on the left, cancel and save (focused) on the right.

`popup style` = `default` keeps all of these as they were.

## VVIM 0.8.0-alpha.53 (2026-11-18): redesigned popups in the vrex rice

- **New: the vrex rice's popups follow design 003.** Find file, change folder, keys, run, tests, unsaved changes and the keybind dialog now share:
  - an outlined search field with a magnifier, the query in the code font and a thin caret;
  - small uppercase group headings on a hairline instead of boxes;
  - plain buttons: one filled, the rest outlined, each with its key dimmed inside.
- **The keys page** fills the tile in columns, each action with its keys right beside it.
- **Page footers** name the page (FILES, KEYS, RUN, TESTS…) and show its folder instead of "PICKER [no file]".
- **New setting "popup style"** (`rice.popups`, vrex only): `vrex` (the default) or `default` to keep the earlier vrex popups exactly as they were. The default rice's popups don't change.

## VVIM 0.8.0-alpha.52 (2026-11-17): move the bars and panels; crash and freeze fixes

- **New: put the bars and panels where you want them** (Settings, or `vvim.lua`):
  - **top bar place** (`topbar.edge`): top or bottom (above the statusline there);
  - **statusline place** (`statusline.edge`): bottom or top (under the top bar);
  - **tree place** (`tree.side`): left or right of the tiles. The browser's tab list and vrex's sidebar follow it, and its edge still drags to resize;
  - **debug panel place** (`debug.side`): the right or left edge, or under the tiles, where its call stack, variables and output sit side by side (**debug panel height**, `debug.height`).
  The defaults keep today's layout exactly. Dragging parts to an edge (an edit mode, like KDE Plasma's) comes next.
- **Fixed: find file could freeze VVIM for good** when the selected entry was a named pipe (some tools leave them in project folders). Its preview now reads regular files only.
- **Fixed: a click landing just as a menu or the themes list changed could crash VVIM.**
- **Fixed: the new window buttons' maximize and close crashed VVIM** (caught in testing before release).
- Smaller: hover highlights no longer stick when leaving a right-side tree; closed windows leave nothing behind in memory.

## VVIM 0.8.0-alpha.51 (2026-11-17): window buttons in the top bar

- **New: on desktops with title bars (Ubuntu, GNOME, KDE…), the window's minimize, maximize and close buttons move into VVIM's top bar**, and the desktop's own title bar goes away, as Windows apps do. Drag the top bar's empty space to move the window; double-click it to maximize. The buttons follow your desktop's button layout (Ubuntu: all three; GNOME's default: close only). Close still asks about unsaved files.
- Tiling window managers (Hyprland, Sway, niri, i3…) draw no title bars, so nothing changes there. Setting "window buttons" (`topbar.window_controls`): auto (the default), on or off. In the vrex rice, and whenever the top bar is hidden (zen), the desktop's title bar stays.

## VVIM 0.8.0-alpha.50 (2026-11-17): find file opens at once

- **Fixed: find file (Alt+P / Alt+F / Alt+E) froze the window in big folders** while it listed the files. It now opens at once, says "reading …" in the statusline, and the list fills in a moment later. While it reads, Enter doesn't create a new file (the file may exist and not be listed yet); Ctrl+N still does.
- **Fixed: ad-blocking lists downloaded through a Wi-Fi login page** (hotel, train, campus) replaced the real list with that page. A download that is a web page is now thrown away and the last good copy kept.
- **Fixed:** closed PDF tiles kept their opened document in memory until VVIM quit.

## VVIM 0.8.0-alpha.49 (2026-11-17): no more frozen keys after a preview

- **Fixed: every key stopped working after closing a preview** (most often after clicking in it). The preview no longer takes the keyboard, and if the keyboard focus is ever lost (a closed preview or browser page), VVIM takes it back by itself.
- **Fixed: the Markdown preview reloaded on every cursor move.** Moving now only scrolls it; it reloads when the text changes.
- **Fixed:** closing a previewed file with `:bwipe` could leave its preview tile open.
- **Changed:** Alt+R on a Markdown or HTML file without WebKitGTK no longer starts an install; it says what is missing (Alt+W installs it).

## VVIM 0.8.0-alpha.48 (2026-11-17): previews, places kept, wide tables

- **New: Markdown and HTML previews.** Alt+R on a `.md` or `.html` file opens a preview tile beside it (Alt+R there again, or on the preview, closes it); in vrex the pane header also gets a preview button (an eye, setting "preview button"). Markdown is drawn in the theme's colours and follows as you type and move the cursor; HTML reloads when you save. Alt+R still runs every other file. Needs WebKitGTK, as the browser does.
- **Files keep their place.** Going back to a file shows it where you left it (cursor and scroll), in any tile, even after its tile was closed. A PDF comes back at the same page and spot, also after reading another PDF in the same tile.
- **Wide notebook tables scroll sideways.** A table (a pandas DataFrame) wider than the tile gets a bar under it; the sideways wheel or Shift+wheel over the cell scrolls it, and the bar follows the tile's width. New setting "wide tables scroll" (`notebook.table_scroll`). A sideways wheel or touchpad swipe now also scrolls text sideways and pans zoomed PDFs.
- **Corners match everywhere.** Selected rows (tree, lists, menus) and dialog buttons follow "corner style" like the panes do: round in vrex, square in the default rice, smooth with macOS.
- **Fixed:** the buttons of the unsaved-changes, Neovim and keybind dialogs in vrex sat on the footer, with its text showing behind them; they now sit above the `❯` row.

## VVIM 0.8.0-alpha.47 (2026-11-17): see-through backgrounds

- **New: "transparency"** (`window.transparency`, appearance, 0 to 0.9; 0 = off, the default). The backgrounds become see-through, with the compositor's blur behind: tiles, gaps, top bar, statusline, tree, vrex's sidebar and cards, popups, menus and the debug panel. **Text, icons, plots, PDF pages and web pages stay solid**, and so do coloured blocks (mode, workspace, selected rows, the cursor line).
- On Hyprland the blur comes back by itself while transparency is on; "opaque window" still keeps Omarchy's whole-window fade away, so only the backgrounds are see-through.
- Neovim's own floats (completion, hover, lazy.nvim) keep their solid colour.
- With transparency at 0 nothing changes: the window draws exactly as before.

## VVIM 0.8.0-alpha.46 (2026-11-17): debug notebook cells

- **F5 in a notebook debugs the cell under the cursor, in the notebook's own kernel.** Set breakpoints with F9 on any cell's lines (also inside functions defined in other cells), press F5: the kernel starts if it was off, the cell runs and pauses at the first breakpoint. The usual panel shows the call stack and variables (without IPython's own names), and F10 / F11 / Shift+F11 step, F5 continues.
- The kernel keeps running after the cell: its variables stay, and **F5 again runs the cell under the cursor** with the cells as they are now. **Shift+F5 detaches** and leaves the kernel alone.
- Cells run by F5 need what they use to exist: run the earlier cells first, as always in a notebook.
- Needs `debugpy` in the kernel's Python (it comes with ipykernel); the panel says so when it is missing.

## VVIM 0.8.0-alpha.45 (2026-11-17): logo switches, display math, HTML outputs

- **The VVIM name can be hidden in vrex:** "wordmark" (bars) now also hides the name at the top of the sidebar, and it shows on vrex's settings page.
- **New: "welcome logo"** (`welcome.logo`, both rices): off hides the VVIM art on the welcome and leaves the quote (and the hint).
- **Notebooks: display math.** A formula between two `$$` lines, or alone on a line as `$$ … $$`, is drawn centred on its own lines; the `$$` lines hide. As with other Markdown, the cell shows as typed while you edit it.
- **Notebooks: HTML outputs that are no table show as text** (headings, paragraphs and list items on their own lines) instead of `<IPython.core.display.HTML object>`. Outputs that are only scripts (widgets, interactive charts) still show their plain form.

## VVIM 0.8.0-alpha.44 (2026-11-17): settings follow the rice, pages minimize

- **The settings page lists only what the current rice uses.** In vrex the top bar, statusline, name tag, tile gap and popup dim settings are gone (vrex has none of those); in the default rice the vrex-only ones (frame font, pane gap, pane buttons, message row, pane footer) are gone. Switch the rice and the list follows. `vvim.lua` still accepts every setting.
- **vrex's pane footer obeys the bars' switches:** branch, git changes and diagnostics can each be turned off.
- **Fixed (vrex): opening a file from the tree while settings (or another page) had the focus closed the page.** It is minimized now: its row stays in the sidebar, and a click brings it back.
- **vrex: notices** ("saved to state.lua") use the frame font at the footer's size, so the message row and the footer under it match.

## VVIM 0.8.0-alpha.43 (2026-11-17): polish for vrex, crashes leave a log

- **Crashes are written down:** if VVIM crashes, what went wrong and where is appended to `~/.local/state/vvim/crash.log`.
- **vrex looks calmer:**
  - Titles, selected rows and headings are semibold instead of bold.
  - Settings: toggles are a filled switch (no "on"/"off" word), numbers are a thin slider with a round knob, and a setting's help wraps onto a second line instead of being cut.
  - The pane footer is one line: mode and file on the left, git and diagnostics on the right. It uses the frame font, like the notebook toolbar, the outline and the clock.
  - Menus, dropdowns and popups float on a soft shadow; dropdowns have round corners.
- **Popups fade in** (both rices): `motion.popup_fade`, 140 ms; 0 turns it off, and it is off when the system asks for reduced motion.
- **Icons** share one line weight.
- **Fixed: dotted, dashed and double underlines** were all drawn as a curly line; each has its own look now.
- **Fixed: the audio visualizer's bars** barely showed over the dark part of the bottom bar; they carry a wash of the accent colour.
- Settings no longer mention internal design numbers. Exporting a rice writes `settings.lua` whole or not at all.

## VVIM 0.8.0-alpha.42 (2026-11-17): a new README

- **The README shows instead of tells:** both rices up top, then one picture each for settings, agent mode, browser mode, notebooks and the PDF viewer, and the theme picker for themes. The old grid of layout and theme pictures is gone.
- Agent mode is now in the README's key table (Alt+Shift+A).

## VVIM 0.8.0-alpha.41 (2026-11-17): browser mode owns its workspace again, settings fit narrow tiles

- **Browser mode closes the workspace's folders again** (as in alpha.35): Alt+Shift+M asks about unsaved files only when there are some, closes that workspace's folders and tiles, names it ◎ browser and opens the browser there. Pressed again with the browser focused, it closes it and the workspace is an ordinary empty one. The browser stays a tile, so settings and other pages still open beside it.
- **Settings work in a narrow tile:** the `❯` before the section's name opens a dropdown of every section (▾ while open), since the sections column doesn't fit. Rows stack there: the name on top, its control underneath, so every control can be read and clicked (the help line is left out until the tile is wider).
- **Fixed: colour fields** (theme editor) were wider than a narrow tile and covered their names; **the keys page** ran its keys and descriptions past its box in a small tile (they are cut with … now).

## VVIM 0.8.0-alpha.40 (2026-11-17): the browser is a tile

- **The browser is a tile now.** Alt+Shift+M opens it beside your files in the current workspace; nothing is closed first. Pressed again it goes to the browser's tile, and pressed in that tile it closes it (its tabs are kept for next time). Opening it in another workspace moves it there.
- **Its keys follow the focus:** while its tile has the focus, the browser's keys (Ctrl+L, Ctrl+T, Ctrl+W…), its address and its tabs in the sidebar apply; move to another tile (Alt+arrows or a click) and your editor keys and file tree are back. A click in the page or its header focuses it.
- Settings, find file and other pages open as tiles beside the browser too, and an unfocused browser fades like other tiles.
- The browser can't be minimized: Alt+W closes it, Alt+Shift+M brings it back with its tabs.

## VVIM 0.8.0-alpha.39 (2026-11-17): agent mode finished, narrow pages fixed

- **The agent's file tile jumps to what changed:** each time the agent edits a file, its tile scrolls to the first changed line (centred). For a file not shown before, git tells where the change is.
- **Your own saves stay yours:** saving a file in another tile no longer shows it in the agent's file tile; only the agent's writes do.
- **Folders the agent makes are followed:** files written into folders created after the agent started (or deleted and made again, or renamed) open in its tile too, and the sidebar shows them as they appear.
- **`:q` in an agent's tile ends it** at once, without the "end agent?" question (that stays for Alt+W, its × and its row's ×).
- **Fixed: find file and change folder in a narrow tile** (vrex) drew their side column's titles over the list.
- **Fixed: the keys dialog** (Settings › keybinds › press keys) dimmed where it covered its settings page once another tile had the focus.

## VVIM 0.8.0-alpha.38 (2026-11-17): unfocused tiles dim, pages answer the first click

- **Unfocused tiles dim** (design 002): every tile but the focused one fades toward the window colour, pages included, so the one you type in stands out. Settings › tiles › **dim unfocused** (`tiles.unfocused_dim`, 0–1, default 0.25; 0 turns it off).
- **A click on a page in another tile acts at once** (vrex): clicking a setting's toggle, a row or a button on a page whose tile isn't focused both focuses it and does what you clicked, instead of only focusing it first.

## VVIM 0.8.0-alpha.37 (2026-11-16): agents and workspaces fixes, macOS corners on highlights

- **Scrolling a full-screen agent works.** An agent that runs full screen scrolls its own history; the wheel over its tile now always reaches it, even after you clicked another tile.
- **Closing an agent asks first.** Its tile's ×, Alt+W or its sidebar row's × asks before ending it, since a closed agent can't be brought back (Settings › warnings › closing an agent). Once it ends, its folder row goes too.
- **Closing a workspace's last tile keeps the workspace:** it shows the welcome instead. A workspace closes with Alt+Shift+W, its × in the sidebar, or, when it has no folder and nothing open, as you leave it.
- **Fixed: minimize on a page that was the workspace's only tile** didn't minimize and added another sidebar row on each click. Pages and tiles minimized in a workspace without a folder are listed in the sidebar too.
- **Fixed: Alt+B in an agent workspace** opened change folder; it shows and focuses the agents' rows.
- **Fixed: a page's bottom ran under the `❯` command row** (vrex) when a notice or command showed.
- **Fixed: your home folder** showed as a blank row in the recent folders.
- **macOS corners reach the highlights:** selected rows in the sidebar tree, popups, settings, the debugger and right-click menus (and the menus themselves) are rounded with the macOS corner style.

## VVIM 0.8.0-alpha.36 (2026-11-16): audit fixes

- **Fixed: a closed agent kept running.** Closing an agent's tile (its ×, its row's ×, closing its workspace) left the agent program running unseen, still able to edit your files. It is now stopped.
- **Fixed: minimizing an agent ended it** as an instance (its row and its file watching went). Agents can't be minimized now: fold their row in the sidebar instead.
- **Fixed: a workspace switched from agents to the browser** forgot it was in browser mode once its agents closed.
- **A mode no longer hides running terminals:** when agent or browser mode takes a workspace over, its terminals keep running and are listed in the sidebar as minimized, so you can bring them back or close them (× stops them).
- **Fixed: "Invalid window handle: N"** could show in the command row when a tile closed while VVIM was resizing it.

## VVIM 0.8.0-alpha.35 (2026-11-16): several folders, minimize, modes own their workspace

- **Several folders in one workspace.** Alt+Shift+D adds a folder to the workspace (Alt+D still replaces or opens one). In the sidebar each folder is a parent row that folds open and shut (▾ / ▸); hover it for its ×, or right-click → remove from workspace. Find file (Alt+P) searches every folder. Terminals and Alt+R start in the focused file's folder.
- **Pages stay with your files:** settings, find file and the other popup tiles are listed in the sidebar under the folders, instead of replacing the file tree.
- **New: minimize** (the – button in a pane's header, or bind `minimize`). The tile leaves the layout and stays listed in the sidebar, muted, until you click it back or close it with its ×. A file with unsaved changes isn't closed from there.
- **Agent mode owns its workspace.** Alt+Shift+A asks about that workspace's unsaved files, closes its tiles and folders, then asks which agent and which folder. The workspace is named ✳ agents (its number stays). Each agent instance is a parent row in the sidebar (its command and folder) that folds to show or hide the folder. Alt+Enter there starts another instance. An instance's header buttons show only while the pointer is on it. With no agent set up, nothing is closed.
- **Browser mode owns its workspace too** (Alt+Shift+M): the workspace's files close first (unsaved ones asked about), and it is named ◎ browser.
- **Unsaved changes are grouped by workspace** in the unsaved popup (`workspace 1 · code`, then its files); files no tile shows come last.
- **Workspaces close from the sidebar:** hover a workspace row for its ×.
- **Quieter panes (vrex):** the welcome has no header or footer, and the `❯` command row shows only while you type a command or search, or for a few seconds after a message.

## VVIM 0.8.0-alpha.34 (2026-11-16): agent mode, several pages at once, hover info, macOS corners

- **New: agent mode (Alt+Shift+A).** Pick one of your coding-agent programs: it runs in a terminal tile, one per workspace. Every file it writes opens live in a tile on its right, and the tile follows it to the next file. After 10 s without a change the tile closes; the next change opens it again. It stays open while you're in it. Pressing Alt+Shift+A again goes back to the agent's tile. List your agents' commands in Settings › editor › **agent commands** (`agent.commands`, comma separated); the installed ones are offered.
- New settings in Settings › editor: **agent's files** (`agent.live_tile`) and **agent idle** (`agent.idle`, 2–300 s).
- **vrex: several pages at once.** Settings, find file, change folder, keys, run, tests and the variables view each keep their own tile. Opening one no longer closes the other. The focused one gets the keys (move with Alt+arrows or click it), and opening a kind that's already open goes back to its tile. The sidebar's panes list names each one.
- **vrex: unfocused terminals say TERMINAL** in their footer (other unfocused panes say NORMAL, which is their real mode).
- **Browser pages follow VVIM's zoom** (Alt+Ctrl+= / -), times the page's own zoom (Ctrl+=).
- **Tree guides off keeps the indent:** with Settings › tree › tree guides off, files still sit indented under their folder, without the lines.
- **New: hover info.** Rest the mouse on a function, class, variable or library name and its type and docs show beside it (from the language server, as in other IDEs). Alt+I still shows them at the cursor. Setting: Settings › editor › hover info (`editor.hover`).
- **Completion and signature help can be turned off:** Settings › editor › completion (`editor.completion`, suggestions while typing with their docs, applies at once) and signature help (`editor.signature`, a function's parameters while you type its arguments, applies on restart). Both were already on in VVIM's default config.
- **New: macOS corners.** Settings › appearance › corner style (`rice.corners`): `rice` (each rice's own, as before), `macos` (smooth continuous corners, as macOS draws its windows) or `square`. **Corner radius** (`rice.radius`, was "pane corners") now goes up to 24 px.
- **Fixed: HTML had no colours inside PHP files** (and CSS / JavaScript inside HTML): only the file's own language was installed for syntax colours, not the languages inside it. Now those install with it. The first time, VVIM says to restart for them to colour.
- **Fixed: files lost their line numbers** after a notebook had been open in two tiles: the file opened next in one of them had no numbers. Restart VVIM to fix windows already affected.

## VVIM 0.8.0-alpha.33 (2026-11-16): fixes from your screenshots, workspace numbers

- **Fixed: files lost their line numbers** after a settings or picker tile had been open in their tile. The tile's own options (no numbers, no signs) now go back to yours when it closes.
- **Fixed: clicking a heading in the notebook outline** turned that Markdown cell raw and shifted the rows. In vrex a Markdown cell stays rendered while the cursor is in it, and shows its Markdown only while you type in it.
- **Workspace numbers follow the key:** Alt+5 goes to workspace 5, or makes it with the number 5 (not "the next one"). `+` takes the smallest free number. Numbers stay while the workspace lives; the sidebar and top bar list workspaces by number.
- **New icons:** the browser's back, forward and reload, and the file tree's new file, new folder, refresh and collapse, are now line icons like the pane buttons.
- The tree's guide lines (├ └ │) can be turned off in Settings › tree › tree guides.

## VVIM 0.8.0-alpha.32 (2026-11-16): zoom, the rex theme, settings as a tile

- **New: zoom** (Settings › appearance › zoom, `ui.scale`): 50–300 % for the whole window, code included, like a browser's zoom. Alt+Ctrl+= / Alt+Ctrl+- / Alt+Ctrl+0. Text stays sharp at any zoom. (Browser pages keep their own zoom, Ctrl+= in browser mode.)
- **New theme: rex**, design 002's look: the panes are cards a shade lighter than the window behind them, code words aren't bold, headings are rose, `~` marks the lines past a file's end. New colour setting: window (behind the cards).
- **vrex: settings and pickers are tiles.** Settings, find file, change folder, keys, run, tests and the variables view open in a tile beside your files (or in the empty tile you're on). You can split, maximize, move and close it like any tile, keep working in another tile while it stays open, and Alt+arrows move in and out of it. A file you pick opens in the tile you came from.
- **vrex sidebar:** with settings focused it lists the workspace's panes (`panes · <workspace>`, click to go there); with a notebook focused it adds the notebook's headings (`outline · N cells`).
- **vrex settings:** sections grouped as look / work / system; a narrow tile shows the settings alone (Tab goes through the sections).
- **vrex notebook:** a toolbar under the header (▶ run all, ■ interrupt, ↻ restart, clear outputs, + code, + markdown, and the kernel, which opens the kernel picker), and the focused cell's row has ↑ ↓ + above + below, `code ⌄` (code ↔ markdown) and ×.
- **vrex frame font** (`rice.font`, Inter by default): the sidebar, pane titles and settings labels, as design 002. Install Inter with `sudo pacman -S inter-font`; without it the default sans is used.
- The settings sections' order is now appearance, bars, motion, theme editor, editor, layout, tree, keybinds, plugins, share, debug (both rices).

## VVIM 0.8.0-alpha.31 (2026-11-16): vrex, every screen; crash fixes

- **vrex: settings, pickers, keys, run and tests open as a pane** over your tiles (no dimmed backdrop), with a header (title, ×), a `❯` message row and a footer (`▸▸ SETTINGS`, `▸▸ PICKER`). The settings button in the sidebar lights up while settings is open.
- **vrex settings controls:** switches (`on ●`), `‹ value ›` steppers, slider cells, outlined dropdowns, a `❯ appearance · 21 settings` line and dashed lines between rows.
- **vrex browser:** back, forward, reload and the address (`❯` in teal, `private` in rose) sit in the browser pane's header; the footer says `▸▸ BROWSER`. No top bar.
- **vrex notebook:** cells are a transcript: code in `❯` blocks, `cell [n]` with ▶ run / + below / × over the focused cell, then `● Out[n] · time`, `⎿` output, `● Error[n] · NameError`, `✳ Running…`, or `Ran cell [n] · no output`.
- **New `.pdf` icon** in the tree and pane headers.
- **Fixed (vrex):** a PDF page, plot or the welcome art drew over the pane's header, message row and footer. Notices were hidden while settings or a picker was open. Zen mode with vrex drew popups half in each look. Dragging the sidebar's edge landed 8 px off.
- **Fixed crashes:** Alt+K crashed when a `vvim.bind` modifier had a non-English letter; importing a VS Code theme with a broken colour value could crash.
- Key hints aren't shown in vrex (Alt+K lists the keys), as design 002 asks.

## VVIM 0.8.0-alpha.30 (2026-11-16): the vrex rice

- **New: Settings › appearance › rice.** `default` is VVIM's look as before (top bar, statusline, name tags). **`vrex`** is design 002: a sidebar on the left (VVIM, file search, `+` workspace, your workspaces with their number and pane count, the file tree, theme, settings and the clock) and every tile as a card with its own header, `❯` message row and footer. The rice is saved in state.lua, so an exported rice carries it.
- **vrex pane header:** the file's icon, its name (in the mode's colour when focused), its folder, and five buttons: split right, split below, pop out (to a new workspace), maximize and close.
- **vrex message row:** the command line, search and notices show in the focused pane's `❯` row.
- **vrex footer:** `▸▸ MODE` and the file's path, then the branch, `+ ~ -` lines and `✗ ⚠` counts.
- **New keys:** Alt+M maximizes the focused tile (again: restore). `pop_out` moves a tile to a new workspace (no default key; bind it in Settings › keybinds).
- vrex settings: pane corners (0–14 px), pane gap, pane buttons, message row and pane footer.
- **Not in vrex yet:** settings, pickers and the browser's address bar still open as before (popups, top bar); the notebook keeps its current cells; the statusline's visualizer and Python segment have no place in vrex yet.

## VVIM 0.8.0-alpha.29 (2026-11-15): VVIM gets Neovim for you

- **New: no Neovim, or one that's too old? VVIM offers to download it.** Before, VVIM closed without a word when it couldn't find Neovim 0.10 or newer. Now a window asks: **download Neovim** (the default, Enter) or **I'll install it myself** (m). The download is Neovim 0.12.6 from Neovim's releases, about 11 MB, checked against its published checksum, kept in `~/.local/share/vvim/nvim`. No password, and your system's packages aren't touched. This fixes Ubuntu 24.04, whose own Neovim is 0.9.
- **New setting: Settings › editor › Neovim** (`neovim.source`): `auto` (your `nvim` when it's 0.10 or newer, else VVIM's own), `system`, or `vvim`. It applies on restart.
- VVIM's own Neovim is for VVIM only: typing `nvim` in a terminal still runs your system's.

## VVIM 0.8.0-alpha.28 (2026-11-15): apt on Debian and Ubuntu

- **Debian and Ubuntu:** Settings › plugins › browser now installs WebKit and the video codecs with apt, in a terminal tile, as it does with pacman on Arch.
- Every "install it with" message (running, debugging, a missing Python module, video codecs) gives the apt command and Debian's package names on Debian and Ubuntu.

## VVIM 0.8.0-alpha.27 (2026-11-15): a .deb for Debian and Ubuntu

- **New: install on Debian and Ubuntu (24.04 or newer).** `packaging/debian/build-deb.sh` builds a `.deb` for the release it runs on; install it with `sudo apt install ./packaging/debian/vvim_*.deb`. See the README. Ubuntu 24.04's own Neovim is too old (0.9): install Neovim 0.10 or newer from its releases first.
- **Known limit:** on Debian and Ubuntu, Settings › plugins › browser can't install WebKit for you (it uses pacman); install `libwebkitgtk-6.0-4` with apt.

## VVIM 0.8.0-alpha.26 (2026-11-15): Python environments

- **New: the environment menu** (Alt+Shift+E, or click the Python in the bottom bar). It lists the Pythons found for the file's project (its virtualenvs, the one on your PATH, the system one) with their versions, the active one marked. Pick one and everything in that folder uses it: running (Alt+R), tests, debugging and notebook kernels. It can also go back to automatic (the nearest virtualenv), create a `.venv` (with uv when it is installed) and install `requirements.txt` or `pyproject.toml`, install any package, or install Jupyter for notebooks. Installs run in a terminal tile, so you see them.
- **New: the project's Python in the bottom bar** on Python files and notebooks (Settings › bars › "Python").

## VVIM 0.8.0-alpha.25 (2026-11-15): huge notebook outputs stay fast

- **Fixed: notebooks froze with very large outputs.** A DataFrame shown with all its rows (say 100,000 rows × 10 columns) was read in full, twice, every time the notebook redrew, so VVIM stopped responding for seconds after each edit and could run out of memory. Now only the rows shown are read (the rest are counted), and each table is read once. Very long printed outputs work the same way, and lines over 4000 characters are cut.
- **Fixed: the run popup (Alt+R) could fill the memory** with a program that prints millions of lines. It keeps the newest 100,000 lines and counts the rest.
- **Changed: "visualizer height" goes up to 64 px.**

## VVIM 0.8.0-alpha.24 (2026-11-15): the visualizer is the bottom bar's top row

- **Changed: the audio visualizer is the bottom bar's own top row.** The bar's parts (mode, folder, position…) reach up into it, and each bar shows the colour of the part under it, so the bar's top edge moves with the sound. The beats are in the middle, mirrored out to both sides.
- **New: "visualizer bars"** (Settings › bars) sets how many bars there are; they always fill the bar's width, so fewer bars are wider.
- **New: "visualizer background"** (on by default): a dimmed bar behind the bars; off shows the editor's background there instead.

## VVIM 0.8.0-alpha.23 (2026-11-15): the visualizer is the bottom bar's edge

- **Changed: the audio visualizer is now part of the bottom bar.** Its top edge is a thin line across the whole window that rises into bars with the sound playing. "visualizer height" (Settings › bars) sets how high the bars can rise; the room stays reserved while the visualizer is on, so your code doesn't jump when music starts or stops. "visualizer bars" is gone: the bars fill the bar's width.

## VVIM 0.8.0-alpha.22 (2026-11-15): audio visualizer

- **New: an audio visualizer in the bottom bar.** Bars that move with whatever your computer plays, shown only while something plays and fading out when it stops. Off by default: Settings › bars › "audio visualizer", and "visualizer bars" sets how many. It needs `pactl` and `parec` (PipeWire's or PulseAudio's tools) and records nothing while nothing plays.

## VVIM 0.8.0-alpha.21 (2026-11-15): notebooks as in the design

- **New: code cells are boxed**, as in design 004's notebook mock: a border round each cell's code, lit on the current cell, with its outputs, tables and plots underneath. Settings › editor › "cell boxes" turns it off (a line between cells, as before).
- **New: images in Markdown cells.** `![alt](picture.png)` shows the picture under the line (PNG, JPEG or GIF beside the notebook, or a PNG pasted into the notebook). Web images aren't downloaded; their alt text shows.
- **New: more math in Markdown:** square roots (`\sqrt{x+1}` → √(x+1)), matrices inline (`\begin{pmatrix} a & b \\ c & d \end{pmatrix}` → ( a b ; c d )), number sets (`\mathbb{R}` → ℝ), function names (`\sin`, `\log`), fractions of symbols (`\frac{\pi}{2}` → π/2) and many more symbols.
- **New: pandas tables with several header or index levels** (MultiIndex) keep their columns lined up.

## VVIM 0.8.0-alpha.20 (2026-11-15): notebook completion and variables

- **New: completion from the notebook's kernel.** While you type in a code cell, the completion menu offers what the running kernel knows: your variables, DataFrame columns and methods (`df.he` → `head`), module members after a dot. It needs a running kernel (run any cell first).
- **New: variables view** (CELL mode, then v). Every variable in the kernel with its type, size (`50×2` for a table, the length of a list) and a short value; type to filter. Enter or a click shows that variable in full in a new cell below.

## VVIM 0.8.0-alpha.19 (2026-11-15): settings dropdowns, notebook round 2, peek tags

- **New: settings you used to type are dropdowns of real choices.** The code and interface fonts list the fonts installed on your computer (each shown in its own font), the theme row lists every theme, filter lists list well-known lists to tick, "plugins off" ticks your plugins, and the notebook Python lists the Pythons found for your folder. Type in a dropdown to filter it, or to use a value of your own.
- **New: folders and files open the file manager** (downloads folder, rice import and export, theme import, VS Code folder), and colours in the theme editor open a colour picker.
- **Changed: the palette button in the top bar opens the themes tray** (the same as Alt+T). Following Omarchy's theme is still in Settings › appearance.
- **Fixed: notebooks couldn't start their kernel** in recent builds, so Shift+Enter left cells waiting.
- **New: notebook buttons.** The current cell shows ▶ run, + below and ×, and you can click them.
- **New: restart the kernel** (CELL mode, then 00) **and switch kernels** (CELL mode, then K: a menu of the kernels your Python has; the choice is saved in the notebook).
- **New: tables in notebooks.** pandas tables are drawn as tables, with a header line, instead of plain text.
- **New: Markdown cells are rendered** when the cursor isn't in them: **bold**, *italic*, `code`, links, bullets, and math such as `$\frac{1}{2} g t^2$` shown as 1/2 g t², with Greek letters and symbols.
- **New: peek tags** (Settings › layout, off by default). In the niri and vertical layouts, tiles scrolled out of view show as a strip at the edge with their name and how many more there are; click it to go there.

## VVIM 0.8.0-alpha.18 (2026-11-15): no more frozen new workspaces

- **Fixed: typing and Alt+B stopped working in a new workspace.** If the file tree had the keyboard when you made a new workspace (or switched to one without a folder yet), your keys went to a tree that wasn't on screen. The keyboard now goes back to the tiles when you switch workspace, and keys reach the tree only while it is shown.
- **Changed: Alt+B in a workspace without a folder opens the change-folder popup**, since there is no tree to show until the workspace has a folder.
- **Fixed: a long file path in the statusline ran under the right-hand parts** (after changing a workspace's folder). It is now shortened, like `…/folder/file.py`.
- **Fixed: Neovim error messages in the statusline are one readable line**, e.g. `E472: Command failed` when a folder can't be opened, instead of a Lua traceback.
- **Fixed: no cursor after Alt+B and then zen mode** (Alt+Shift+Z).

## VVIM 0.8.0-alpha.17 (2026-11-15): workspace keys in popups, keystroke settings

- **Fixed: Ctrl+T in the change-folder popup (Alt+D) did nothing**, so no new workspace opened and the file tree stayed on workspace 1. It now opens the folder in a new workspace, and the tree follows. Ctrl+W, Ctrl+R and Ctrl+L also work again in popup search boxes (they were taken by the browser's keys).
- **Fixed: Alt+1…9 and Alt+0 did nothing while a popup was open.** They now close the popup and switch workspace (and the tree switches with it).
- **New: keystroke settings** (Settings › bars). "Keys pressed" is now **show keystrokes**, with: how many keys are shown (1–32), how long they stay, the corner (bottom/top, left/right/middle), text size, colour (a theme colour, so it follows theme changes) and the background box on or off.
- **Fixed: keys such as Alt+, show as `Alt+,`** (not `Alt+comma`) in the keystrokes box and the keys list.

## VVIM 0.8.0-alpha.16 (2026-11-15): closing VVIM always works; keys box in browser mode

- **Fixed: VVIM sometimes wouldn't close** (Super+W in Omarchy, the window's close button, Alt+Q). It happened while Neovim showed a prompt such as "Press ENTER or type command to continue", `-- More --` or a question. VVIM now dismisses the prompt and closes, and still asks first about unsaved files.
- **Fixed: the keys-pressed box (Alt+Shift+K) stayed empty in browser mode.** Keys you press there now show too.

## VVIM 0.8.0-alpha.15 (2026-11-14): keys on screen, tree width by mouse, settings sections scroll

- **New: see the keys you press** (Alt+Shift+K, or Settings › bars › "keys pressed"; off by default). They show in a box at the bottom right, for screencasts and teaching, and go away 2 seconds after the last key.
- **New: drag the file tree's right edge to resize it.** The width is kept, like Settings › tree › "tree width".
- **Changed: a terminal opened on the welcome page takes its place** instead of opening beside it.
- **Fixed: the sections list in the settings scrolls with the mouse wheel.** Before, the wheel over it scrolled the settings on the right, and sections below the bottom couldn't be reached on small windows.
- **Fixed: a workspace closed after you opened and closed a terminal in it**, when its folder was the same as the first workspace's. Closing a workspace's last terminal (Alt+W) now brings back the welcome page instead of closing the workspace.

## VVIM 0.8.0-alpha.14 (2026-11-12): one bottom bar by default; new workspaces keep the browser

- **Changed: the command line is in the statusline by default** (one bottom bar). For two bars as before, turn off Settings › bars › "command line in the statusline". A setting you already saved keeps its value.
- **Fixed: a new workspace with the browser open closed when you left it**, as if it were empty. Workspaces without a folder still close when left, but not while the browser is open on them.

## VVIM 0.8.0-alpha.13 (2026-11-12): command line in the statusline

- **New: one bottom bar, if you like** (Settings › bars › "command line in the statusline", off by default). Commands you type, Neovim's messages and VVIM's notices show in the middle of the statusline, and the line under it goes away. A long command slides left so the cursor stays in view. Messages longer than one line (and "Press ENTER") still open above the bar, as in Neovim. Off: two bars, as before. Works with VVIM's own statusline (not with "nvim" or "off").

## VVIM 0.8.0-alpha.12 (2026-11-12): select, zoom and a scrollbar in PDFs; browser per workspace

- **New: select text in a PDF by dragging with the left button**, across pages too. Alt+C copies it; it is also in the middle-click selection. Dragging past the top or bottom edge scrolls.
- **New: Alt+= and Alt+- zoom a PDF** (from a quarter to three times the tile's width) while it is the focused window; elsewhere they still change the code size. Shift+wheel moves a zoomed page sideways.
- **New: a scrollbar on PDF tiles.** Drag its thumb, or click the bar to jump there.
- **Changed: browser mode belongs to the workspace you opened it on.** Other workspaces show their own tiles; going back shows the browser again with its tabs. Alt+W on another workspace moves the browser there.

## VVIM 0.8.0-alpha.11 (2026-11-12): safer saves, no freeze on Alt+P

- **Fixed: a crash while saving could wipe your settings.** `state.lua`, the recent folders list and the browser's saved tabs are now written to a temporary file first and then swapped in, so they are either the old version or the new one, never half-written. If one of them is a symlink (a dotfiles setup), it stays a symlink.
- **Fixed: Alt+P could freeze VVIM for seconds in a very large git repository** in another folder. The file list opens at once; the git marks appear a moment later.

## VVIM 0.8.0-alpha.10 (2026-11-12): PDF wheel, clicks and dark pages; sign-in pop-ups

- **New: the mouse wheel scrolls a PDF's pages** without moving the cursor; `j`, `k`, `n` bring the view back to it. A green mark in the left margin shows where the cursor is.
- **New: a click on a page puts the cursor there** (near the line you clicked), e.g. to copy with `y`.
- **New: dark PDF pages** (Settings › editor › dark PDF pages): light text on dark paper. Pictures come out as negatives.
- **New: regex searches light their matches on the pages** (`/Hand.ing`, `/ijs_\w\+`), not only plain words. A search with more than 30 different matches (like `/\w\+`) moves the cursor but lights nothing, so scrolling stays fast.
- **New: a PDF with no text (scanned pages) says so** when it opens: `/` can't find words in it. `ocrmypdf` can add a text layer.
- **Fixed: sign-in pop-ups and school tools in the browser.** A window a page opens is still a tab, but it now stays linked to the page that opened it, so "Sign in with Google/Microsoft" pop-ups and tools in Canvas and similar sites can send their answer back. When the pop-up closes itself, its tab closes and you are back on the page that opened it. That page stays loaded while its pop-up is open, even with "loaded tabs" at 1.

## VVIM 0.8.0-alpha.9 (2026-11-12): copy and paste in the browser

- **Fixed: Alt+C and Alt+V did nothing useful in browser mode** (they copied from Neovim). They now copy the page's selection and paste into the page, or copy / paste the address while you type in the search bar. Ctrl+C, Ctrl+V and Ctrl+A keep working as in any browser.

## VVIM 0.8.0-alpha.8 (2026-11-12): unloaded tabs keep their history

- **Fixed: a tab that unloaded** (beyond "loaded tabs", or idle) **lost its Back and Forward history.** It now comes back where it was, with its history. Text typed into a form and not sent is still lost.
- The settings help for "loaded tabs" says so.

## VVIM 0.8.0-alpha.7 (2026-11-12): private and normal mode, browser keybinds, search bar cursor

- **New: Ctrl+Shift+P** switches between private mode (nothing kept on disk, as LibreWolf) and normal mode (logins, site data and your tabs are kept between starts). Open pages reload in the new mode. Also in browser settings › privacy › private mode.
- **New: "private" mark** beside the search bar while private mode is on (browser settings › look › private mark).
- **New: browser settings › keybinds**: the browser's keys, changed the same way as in the main settings.
- **New: a cursor in the search bar**: ←/→, Home and End move it; typing, Backspace, Delete and Ctrl+W work where it is. With the address selected (Ctrl+L), ← or Home starts at its beginning, → or End at its end.
- Key names read better in the keybinds lists (Ctrl+Shift+Tab, Ctrl+[).

## VVIM 0.8.0-alpha.6 (2026-11-12): permission prompts

- **New: pages ask before using your camera, location or notifications.** A menu offers: allow once, always allow on this site, deny once, never allow on this site. Esc (or a click outside) denies.
- **New: "ask me" switch** (browser settings › permissions, on by default). Off: no prompts, and the camera / location / notifications switches answer, as before (all off: denied).
- **New: "answers per site"**: what you chose with "always" / "never", e.g. `meet.example.com camera=allow`. Edit it there, or empty it to forget them all.

## VVIM 0.8.0-alpha.5 (2026-11-12): PDF viewer

- **New: PDFs open as their pages.** Open a `.pdf` like any file (Alt+F, the tree, `:e`). Vim's keys move through it: `j`/`k`, `gg`/`G`, `Ctrl+D`/`Ctrl+U`, and `/word` in the bottom bar finds a word, jumps to its page and highlights it there; `n`/`N` go to the next and previous match. Needs `poppler-glib` (already installed with most PDF readers). Settings › editor › PDF pages turns it off to read the PDF as plain text.
- The PDF's text is a read-only buffer, so you can also copy from it (`y`).

## VVIM 0.8.0-alpha.4 (2026-11-12): ad blocking per site

- **New: Ctrl+Shift+B** turns ad blocking off for the current site (or back on), and reloads it. The sites are kept in browser settings › privacy › "ads allowed on" (`browser.adblock_off`). Rebindable in Settings › keybinds.
- **Removed: the "link pings" setting** from alpha.30: WebKit no longer has that switch (its setting does nothing), so it was a row with no effect.

## VVIM 0.8.0-alpha.3 (2026-11-12): ads on the first page

- **Fixed: the first pages after starting the browser showed ads.** Ad blocking takes a moment to get ready, and pages loaded before it was ready weren't filtered. Pages now wait for it, for at most 5 seconds (the very first start, which downloads the lists, can take longer: those first pages aren't filtered).
- **Fixed: every VVIM update left a 45 MB copy of the compiled filter lists** in `~/.cache/vvim/web/filters`. Old copies are now deleted.
- Still not blocked: ads that need uBlock Origin's scripts (YouTube and Twitch video ads, some anti-adblock walls). Network ads and ad boxes are.

## VVIM 0.8.0-alpha.2 (2026-11-12): user scripts and styles

- **New: user scripts and styles** in the browser. Put Greasemonkey-style `*.user.js` files and `*.css` files in `~/.config/vvim/web/`. Scripts follow their header's `@match`, `@include`, `@exclude`, `@run-at` and `@noframes`; styles apply to every site, or to the `@match` lines in a `==UserStyle==` header. Each file gets an on/off switch in browser settings › scripts, the same way plugins do (`browser.scripts_off` in `vvim.lua`). Reload a page to apply.
- Not yet: scripts that use Greasemonkey's `GM_*` functions, and Stylus's `@-moz-document` site blocks.
- **Changed:** privacy switches that work through page scripts (GPC, fingerprinting, canvas, link cleaning) now apply when you reload a page, not only in new tabs.

## VVIM 0.8.0-alpha.1 (2026-11-12): less memory

0.8.0 is the browser's release: 0.7.0 was the editor. It is final once the browser has been checked on a real desktop.

- **New: loaded tabs** (browser › memory, default 2): only your most recent tabs keep their page in memory; older ones reload when you open them. Each loaded tab is a WebKit process of 60 MB or more.
- **New: page memory limit** (default 1024 MB): WebKit frees a page's caches early, and stops a page that reaches twice the limit (you get a notice; Ctrl+R reloads it).
- **New: back/forward cache** (off): pages you leave no longer stay in memory; Back reloads them.
- **Resist fingerprinting** now also sets the UTC time zone for pages.
- **Less memory in the editor:** Neovim's outer grid keeps only the rows VVIM shows, and windows on other workspaces drop their pictures until you come back (about 8 MB each on a 1080p screen).

## VVIM 0.7.0-alpha.30 (2026-11-12): LibreWolf's privacy defaults in the browser

- **New: resist fingerprinting** (on, as in LibreWolf): pages see the most common WebKit browser (Safari on a Mac), 2 CPU cores and a screen the size of the window. Your time zone, language and fonts still show.
- **New: canvas readback** (off, as in LibreWolf): pages that read back what they drew get a blank image, so drawings can't fingerprint you. Turn it on if a site's image editor or upload cropper gives blank results.
- **New: WebGL** (off, as in LibreWolf): some 3D maps and games need it.
- **New: DNS prefetching and link pings** settings (both off, as before).
- All five are in browser settings › privacy and in `vvim.lua`. Fingerprinting and canvas apply to new tabs.

## VVIM 0.7.0-alpha.29 (2026-11-12): Ctrl+L keeps the address

- **Fixed: Ctrl+L (or a click on the search bar) emptied it.** It now fills in the page's address, selected, as browsers do: typing replaces it, and ←, →, Home or End keep it so you can edit the end (Backspace, Ctrl+W).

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
