# design.md — VVIM (Versatile Vim)

The visual and interaction spec for VVIM, a vim-based tiling IDE with workspaces.
Style name: **BBS** — a retro terminal look (old bulletin-board / ANSI-art screens), kept calm and simple.

Use this file as the source of truth for look and layout. Where code and this file disagree, ask before changing either.

---

## 1. Principles

1. **Terminal first.** Monospace everywhere. Square corners. Text, blocks and thin lines do the work.
2. **Calm, not busy.** Few elements per screen. One idea per popup. Dim what is not in focus.
3. **Color means something.** Each fill color has one job (see §2). Do not use fills for decoration.
4. **Slanted edges.** Colored segments in bars end in a slant, borrowed from the slanted VVIM lettering. No `▓▒░` fades.
5. **Vim is the model.** Workspaces sit on top like vim tabpages. The mode and the focused tile's info sit at the bottom like the vim statusline. Under it is a message line, like vim's command line.
6. **Keyboard and mouse both work.** Every action has a key. Tiles can also be resized by dragging and moved with Alt+drag.

---

## 2. Color

Base palette (the "retro earthy" ANSI set):

| Name | Hex | Job |
|---|---|---|
| Light Sage | `#86A699` | box titles, tree folder names, subtitles |
| Moss Green | `#6B9E63` | **NORMAL mode**, active workspace, focused-tile marker, success |
| Muted Teal | `#4C827D` | **tree toggle**, line-info block (bottom right), open-folder icon shade |
| Dusty Red | `#99505F` | fill only (stripes in welcome art) |
| Dusty Rose | `#B06482` | **theme + settings block**, SETTINGS mode, .ipynb icon |
| Acid Olive | `#B1BB1C` | **search / picker accent**: match highlight, "find file" tag, search hits |
| Warm Sand | `#B9A05E` | cursor line number, `+` add workspace, `[+]` modified, git `M`, warnings, "change folder" tag |
| Near Black | `#000200` | top bar, bottom bar, text on every colored fill, hard shadows |

UI neutrals:

| Token | Hex | Use |
|---|---|---|
| `bg` | `#0b0d0b` | page and tile background |
| `bg-popup` | `#0e110e` | popup / picker background |
| `bg-raised` | `#171b17` | project segment in statusline |
| `bg-select` | `#1e231e` | selected row, cursor row in tree, control fill |
| `bg-cursorline` | `#151915` | editor cursor line |
| `line` | `#262b25` | 1px gaps between tiles, dividers |
| `box` | `#3d4842` | box borders, tree guides, empty slider cells |
| `fg` | `#dcd7c3` | main text |
| `fg-2` | `#a7a897` | secondary text, inactive files |
| `muted` | `#7f8477` | line numbers, hints, paths (secondary only) |

Text-safe tints (the raw palette is too dark for small text on `bg`):

| Token | Hex | Use |
|---|---|---|
| `rose-text` | `#c47a97` | keywords |
| `teal-text` | `#5e9a94` | numbers, folder icons, csv/lua icons, PICKER mode |
| `red-text` | `#b8697a` | errors, deletions |

Syntax: keyword `rose-text`, string Light Sage, function Warm Sand, number `teal-text`, comment `muted` italic, punctuation `fg-2`.

**Contrast rules**
- Text on any colored fill is **Near Black**, bold. Never light text on a fill.
- Teal, Dusty Red and Dusty Rose fail as small text on `bg` (about 4.3, 3.3 and 4.5:1). Use the text-safe tints instead.
- `muted` (`#7f8477`) is about 5:1 on `bg`. Use it for secondary text only.
- Never use color alone for state. Pair it with a word or shape (`[+]`, `M`, `✗ 1`, `[■ on ]`).

---

## 3. Type

- One font: **JetBrains Mono** (400, 700, italic). Fallback `ui-monospace, monospace`. It must have box-drawing (`─│├└╔═╗`) and block (`█▀▄■`) characters.
- Base UI size 14px, line height 22px. Editor lines are 24px tall.
- Bold (700) is used only for: mode, active workspace, text on fills, the selected tree row and the "VVIM" wordmark.
- Italic is used only for comments, the "VVIM" wordmark and the "versatile vim" subtitle.
- Lowercase labels in popups and settings ("search", "files", "interface font"). Modes are UPPERCASE (vim convention).

---

## 4. Screen layout (1440 × 900 reference)

```
┌ top bar 30px ─────────────────────────────────────────────────────┐
│ [tree▶ VVIM  1 code▰ 2 data 3 notes +        09:20        ◀theme ⚙]│
├──────────────┬────────────────────────────┬───────────────────────┤
│ file tree    │ tile (focused: 2px moss    │ tile                  │
│ 280px        │ line on top)               │                       │
│              │                            │                       │
├──────────────┴────────────────────────────┴───────────────────────┤
│ [NORMAL▶◀ main▶◀ numpy▶ path [+]   [2/3] ✗ ⚠ +~- LSP py ◀ 8:7 All]│ status 28px
│ /np                                                               │ message 24px
└───────────────────────────────────────────────────────────────────┘
```

- Tiles are separated by **1px `line` gaps** (draw it as a container with `background: line; gap: 1px`). No borders around tiles.
- The tree is a fixed panel on the left, toggled from the top bar. When hidden, tiles take the full width.
- No rounded corners anywhere.

### Layouts by tile count (default "grid" layout)

| Tiles | Arrangement |
|---|---|
| 0 | One full-area welcome (§11) |
| 1 | One tile, full area |
| 2 | Two equal columns |
| 3 | Three equal columns |
| 4 | 2 × 2 |
| 5–6 | 3 columns × 2 rows (with 5, the last tile spans two cells) |

- Everything stays in one equal grid; users resize by drag or Alt+Shift+arrows.
- Other layouts (e.g. master-stack) can be chosen in vvim.lua (`layout = "grid"`).

### Tree closed
- The tree toggle has no fill and teal text (`aria-pressed=false`).
- The tile area starts at the left edge with a 1px `line` under the top bar.
- With 0 tiles, the welcome fills the whole width.

---

## 5. Slanted segments

Colored segments in the top and bottom bars use a 10px slant made with `clip-path`:

```css
.sr { clip-path: polygon(0 0, 100% 0, calc(100% - 10px) 100%, 0 100%); }   /* slant on right  */
.sl { clip-path: polygon(10px 0, 100% 0, 100% 100%, 0 100%); }             /* slant on left   */
.sb { clip-path: polygon(10px 0, 100% 0, calc(100% - 10px) 100%, 0 100%); } /* both sides     */
```

- Left-edge segments use `.sr`, right-edge segments use `.sl`, and chained or floating ones use `.sb`.
- Chained segments overlap by `margin-left: -10px` so the slants nest.
- Add about 12px of extra padding on the slanted side so text doesn't touch the cut.

---

## 6. Top bar (30px, Near Black)

Left to right:

1. **Tree toggle**: Teal fill `.sr`, tree icon + "tree". When the tree is hidden, there is no fill and the text is teal (`aria-pressed=false`).
2. **Wordmark**: "VVIM", Moss, bold italic.
3. **Workspaces**: `1 code`, `2 data`, `3 notes`… The active one is a Moss `.sb` parallelogram with Near Black bold text. Others are plain `fg`. An empty workspace shows its number or "new".
4. **Add workspace**: `+` in Warm Sand.
5. **Clock**: `HH:MM`, pushed right by an auto margin.
6. **Theme + settings**: one Dusty Rose `.sl` block with two 28px icon buttons (palette, gear) in Near Black. While settings is open, the gear inverts (Near Black fill, rose icon).

---

## 7. Bottom statusline (28px) + message line (24px)

The statusline always describes the **focused tile**. Tiles do not have their own statuslines.

Left (chained slants):

| Segment | Look | Content |
|---|---|---|
| Mode | Mode color fill, `.sr`, bold | `NORMAL` |
| Branch | `#262b25` fill, `.sb` | branch icon + `main` |
| Project | `bg-raised` fill, `.sb` | folder icon + folder name (`numpy`) |
| File | plain | relative path + `[+]` in Sand when unsaved, or `[no file]` |

Right (plain text, then one block):

| Item | Look | Example |
|---|---|---|
| Search count | Olive | `[2/3]` (only while a search is active) |
| Diagnostics | red-text / Sand | `✗ 0  ⚠ 1` |
| Git diff | Moss / Sand / red-text | `+4 ~2 -1` |
| LSP | `fg-2` | `LSP pyright` or `LSP off` |
| File type | file icon + name | `python` |
| Position | Teal fill `.sl`, bold | `8:7  All` (line:col and Top/Bot/All/xx%) |

**Mode colors**

| Mode | Fill |
|---|---|
| NORMAL | Moss `#6B9E63` |
| INSERT | Warm Sand `#B9A05E` |
| VISUAL | Dusty Rose `#B06482` |
| COMMAND | Acid Olive `#B1BB1C` |
| PICKER (file and folder pickers) | `teal-text` `#5e9a94` |
| SETTINGS | Dusty Rose `#B06482` |

(INSERT, VISUAL and COMMAND are not drawn yet. They follow the same rule.)

**Message line** (under the statusline, `bg`, `fg-2`): shows what you type in command or search (`/np`, `:cd …`) and short notices (`saved to state.lua`, `5 matches in numpy`, `vvim 0.3 · :help or Alt+K for keys`).

---

## 8. Tiles

- Background `bg`, 10px top padding, no border.
- **Focused tile**: a 2px Moss line along its top edge (`box-shadow: inset 0 2px 0 #6B9E63`).
- **Name tag**: a small label in each tile's top-right corner (6px from the top, 12px from the right). It shows only the file name, or `zsh` for a terminal. Unfocused tiles show it in `muted`; the focused tile shows it in Moss bold, with `[+]` when unsaved. It is not a statusline: no mode, path or position. It exists so you can tell 3+ tiles apart.
- Line numbers: right-aligned, 48px column, `muted`. The cursor line number is Warm Sand on a `bg-cursorline` row.
- Cursor: a block in `fg` with `bg`-colored text.
- Search hits: `#3a3a1a` background with `#e8ec9a` text. The current hit is an Acid Olive fill with Near Black text.
- Empty lines after the end of the file: `~` in the `line` color.
- **Mouse**: drag the 1px gap to resize; Alt+drag a tile to move it.
- **Peek (planned)**: a tile pushed off-screen by its layout must never be invisible. In niri, the next and previous columns show a 32px strip at the window's edge, dimmed, with their name tag turned sideways; a small `+N` badge counts the tiles further out. Clicking the strip (or Alt+←/→) scrolls to it. vertical already peeks the next tile at the bottom; grid fits every tile and needs none. Why: users opened a terminal or file, it overflowed off-screen, and they didn't know it existed.

---

## 9. File tree (280px)

Header row: folder name (bold) on the left, four 28px icon buttons on the right: **new file, new folder, refresh, collapse all** (outline icons, 1.8 stroke, `fg-2`).

Rows (26px each, 12px left padding, left to right):

1. **Guides**: `├ `, `└ `, `│ ` in `box` color. One level of indent equals `│ ` plus the branch.
2. **Icon** (16px, filled; see §10).
3. **Name**: folders and the selected row in `fg`, files in `fg-2`.
4. **Git mark**, right-aligned: `M` in Sand (`A` in Moss, `?` in `muted`).

- The tree has **no line numbers**.
- Selected/cursor row: `bg-select` fill, bold.
- Open vs closed folders are shown by the icon, not by a chevron.

---

## 10. File icons (16px, filled, original — do not copy language logos)

All icons use a 24 × 24 viewBox. Marks inside are Near Black.

| Type | Shape | Fill |
|---|---|---|
| Folder (closed) | solid folder | `#5e9a94` |
| Folder (open) | back flap `#4C827D` + front `#5e9a94` | teal pair |
| `.py` | rounded square with "py" | Moss `#6B9E63` |
| `.ipynb` | notebook with spine line + 2 dots | Rose `#B06482` |
| `.csv` | grid | `#5e9a94` |
| `.md` | wide rect with "M↓" mark | Sage `#86A699` |
| `.lua` | moon: circle + bite + small orbit dot | `#a7a897` |

```html
<!-- folder closed -->
<svg viewBox="0 0 24 24"><path d="M2 5.5A1.5 1.5 0 0 1 3.5 4H9l2 2.5h9.5A1.5 1.5 0 0 1 22 8v10.5a1.5 1.5 0 0 1-1.5 1.5h-17A1.5 1.5 0 0 1 2 18.5z" fill="#5e9a94"/></svg>
<!-- folder open -->
<svg viewBox="0 0 24 24"><path d="M2 5.5A1.5 1.5 0 0 1 3.5 4H9l2 2.5h8A1.5 1.5 0 0 1 20.5 8v2H6.5L3 19H2z" fill="#4C827D"/><path d="M6.5 10H23l-3.5 10H3z" fill="#5e9a94"/></svg>
<!-- .py -->
<svg viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" rx="4" fill="#6B9E63"/><text x="12" y="16.5" text-anchor="middle" font-family="JetBrains Mono" font-size="11" font-weight="700" fill="#000200">py</text></svg>
<!-- .ipynb -->
<svg viewBox="0 0 24 24"><rect x="4" y="2" width="16" height="20" rx="2" fill="#B06482"/><path d="M8.5 2v20" stroke="#000200" stroke-width="1.6"/><circle cx="14.5" cy="8.5" r="1.7" fill="#000200"/><circle cx="14.5" cy="15.5" r="1.7" fill="#000200"/></svg>
<!-- .csv -->
<svg viewBox="0 0 24 24"><rect x="2" y="3" width="20" height="18" rx="2" fill="#5e9a94"/><path d="M2 9h20M2 15h20M9 3v18" stroke="#000200" stroke-width="1.6"/></svg>
<!-- .md -->
<svg viewBox="0 0 24 24"><rect x="1" y="5" width="22" height="14" rx="2" fill="#86A699"/><path d="M5 15V9l2.5 3L10 9v6M16 9v5.5M13.5 12.5L16 15l2.5-2.5" fill="none" stroke="#000200" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>
<!-- .lua -->
<svg viewBox="0 0 24 24"><circle cx="11" cy="13" r="8" fill="#a7a897"/><circle cx="14" cy="10" r="2.4" fill="#000200"/><circle cx="20.5" cy="3.5" r="2.2" fill="#a7a897"/></svg>
```

New types follow the same rule: one filled shape in a palette color with a Near Black mark, readable at 16px. Unknown files get a plain file shape in `fg-2`.

---

## 11. Welcome (empty workspace)

Centered in the empty tile, top to bottom, 26px gaps:

1. **Title art**: VVIM in ANSI-shadow block letters, Moss, 34px, `line-height: 1`, `transform: skewX(-14deg)`, hard shadow `5px 5px 0 #1f2e1f`. To its left are 5 slanted stripes (11px tall, 7px gap, skewed −14°) in Rose, Teal, Sand, Dusty Red, Sage, with varied widths (78, 58, 78, 44, 66px).

```
██╗   ██╗██╗   ██╗██╗███╗   ███╗
██║   ██║██║   ██║██║████╗ ████║
██║   ██║██║   ██║██║██╔████╔██║
╚██╗ ██╔╝╚██╗ ██╔╝██║██║╚██╔╝██║
 ╚████╔╝  ╚████╔╝ ██║██║ ╚═╝ ██║
  ╚═══╝    ╚═══╝  ╚═╝╚═╝     ╚═╝
```

2. `versatile vim` in Sage italic, followed by a blinking block cursor.
3. One hint line in `fg-2`: `nothing open · Alt+P file · Alt+O folder · Alt+K keys`.

Keep it this minimal. Alt+K holds the full key list. Users can replace the art in settings (an image or an ANSI `.txt`).

---

## 12. Popup shell (pickers, settings, run, keybinds)

Every popup uses the same frame:

- Position: centered over the tiles (reference: 1220 × 730 at x 110, y 62). The tiles behind dim to 35% opacity.
- Background `bg-popup`. **Hard shadow** `12px 12px 0 #000200`. No blur, no border.
- **Header** (30px, Near Black): a colored `.sr` tag with the popup name (bold, Near Black text), then context in `fg-2`, then the key that opens it on the far right in `muted`.
- **Body**: boxes with **titles on the border**, like old TUIs:
  - Box: `1px solid #3d4842`.
  - Title: centered on the top border, `bg-popup` behind it, 8px padding, Sage.
  - Count: on the bottom border, right side, `muted` (`5 / 9`, `7 lines`).
- **Footer** (32px, top divider `line`): keys as `Key action` pairs (key in `fg`, action in `fg-2`); `Esc close` on the far right.
- Selected list row: `bg-select` + 2px inset left bar in the popup's tag color.
- While a popup is open, the statusline mode shows PICKER or SETTINGS.

### 12.1 File picker — Alt+P (tag: Olive "find file")
- Left (440px): **search** box (`>` prompt in Olive, input) and a **files** box (icon, name, folder path on the right in `muted`). Matched characters are Olive bold.
- Right: **info** box (path, size, changed, git state) and a **preview** box titled `file:line` showing the file with line numbers.
- Footer: `Enter open · Ctrl+V split right · Ctrl+S split below · Ctrl+T new workspace · Esc close`.

### 12.2 Change folder — Alt+O (tag: Sand "change folder" + Moss workspace tag)
- Changes the folder of **the current workspace only**.
- Left (520px): **search** box with the current parent path dimmed before the input (`~/…/lab/` + `pan`); a **folders** box with a `recent` group (with "2h ago" style times) and an `all` group.
- Right: a **workspace N · name** box (`now` path, `new` path in Sand, note: "open tiles stay open · tree and file search move"), and an **inside folder** box listing its contents with icons, plus a count (`2 folders · 4 files`).
- Footer: `Enter change here · Tab go inside · Backspace go up · Ctrl+T open in new workspace · Esc close`.
- Message line: `:cd only changes workspace 1`.

### 12.3 Settings — gear button (tag: Rose "settings")
- Left (300px): **search** box (`>` in Rose) and a **sections** box: appearance, editor, layout, motion, bars, alerts, keyboard, share, themes & background, theme editor, extensions, toolchains. The current section has a Rose left bar.
- Right: one box titled with the section name. Each row has a label, a description in `muted`, and a control on the right. Rows are separated by a 1px dashed `line`.
- Controls (all text-drawn):
  - Dropdown: `[ JetBrains Mono  ▾ ]` on a `bg-select` fill.
  - Slider: 20 `■` cells (filled cells Moss, empty `box`) plus a value (`92%`, `9 pt`). Use a real range input underneath so it stays draggable and keyboard-accessible.
  - Toggle: `[■ on ]` with a Moss fill and Near Black text, or `[  off ]` on `bg-select`.
  - Button: `[ choose… ]`, `[ use ]`.
  - **Locked** (set in vvim.lua): row at 60% opacity, dashed `box` border, lock icon, and the description says "set in vvim.lua, locked here".
- Appearance rows: interface font, interface size, code font, code size (Alt+= / Alt+-), welcome art (on/off), your own welcome art (picture or ANSI .txt, copied into `welcome/` in the config folder), built-in welcome art.
- Footer: `changes apply now · kept in state.lua · vvim.lua wins` and `Esc close`. Header right: `VVIM <version>`.

### 12.4 Run output — Alt+R (not drawn in BBS yet; build from this shell)
- Tag: Moss "run" + file name. Next to it: `exit 0` (Moss fill) or `exit 1` (red-text fill), then time in ms.
- Body: one box titled `output`, with stdout in `fg` and stderr in `red-text`.
- Footer: `Ctrl+C stop · Alt+R run again · Esc close`. Below it, in `muted`: the exact command and working folder.
- Run output stays a popup. Do not add a VS Code-style bottom panel.

### 12.5 Keybinds — Alt+K (not drawn in BBS yet; build from this shell)
- Tag: Sage "keys". A search box, then one box with rows of `key` (in `fg`) and `action` (in `fg-2`), grouped with `muted` sub-headings (workspaces, tiles, files, run).
- Group repeated keys into one row (`Alt+1 … Alt+0  workspace 1–0`).
- Footer: `rebind in vvim.lua: vvim.bind(mods, key, action, arg) · Esc close`.

---

## 13. Keys (current set)

| Key | Action |
|---|---|
| Alt+1 … Alt+0 | go to workspace 1–10 |
| Alt+← ↓ ↑ → | focus tile |
| Alt+Shift+arrows | resize tile |
| Ctrl+Alt+Shift+arrows | move tile |
| Alt+Return | new terminal tile |
| Alt+P | file picker |
| Alt+O | change folder (this workspace) |
| Alt+K | keybinds popup |
| Alt+R | run file / run again |
| Ctrl+C | stop run |
| Alt+= / Alt+- | code size |
| Esc | close any popup |
| `/` `:` | vim search / command (shown in the message line) |

Mouse: click a workspace to switch, click `+` to add one, drag tile gaps to resize, Alt+drag a tile to move it.

---

## 14. Motion

- Popups appear instantly (keyboard-triggered). No slide, no fade.
- The only animation is a blinking block cursor (about 1s).
- Respect reduced-motion: no blinking when it is on.

---

## 15. Never

- Rounded corners, soft blurred shadows, gradients, glows, or `▓▒░` fades.
- Light text on a colored fill, or Teal/Red/Rose as small text on `bg`.
- More than one colored tag in a popup header (except the folder picker's workspace tag).
- Per-tile statuslines. The bottom bar is the only one. (The small name tag in §8 is allowed.)
- Line numbers in the file tree.
- Copied language or brand logos as file icons.
- A VS Code-style output panel for run results.

---

## 16. Open decisions

1. Focus marker: the 2px top line plus the Moss name tag is the current answer. Check it with 6 tiles; if focus is still hard to see, dim unfocused tiles.
2. Narrow windows: which statusline items hide first? Suggested order: LSP → git diff → diagnostics → file type → branch.
3. Change folder: tiles holding files from the old folder currently stay open. Confirm.
4. Icon size: the "py" text is tiny at 16px. Consider 18px.
5. Old keys Alt+E (open file) and Alt+D (open folder) were replaced by Alt+P and Alt+O. Confirm, and update the keybind list in code.
