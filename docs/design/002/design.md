# design.md — VVIM (Versatile Vim)

The visual and interaction spec for VVIM, a vim-based tiling IDE with workspaces.
Style name: **Rex** — panes as calm cards that read like a terminal transcript, on the
retro earthy VVIM palette. This replaces the older "BBS" spec (top bar, global
statusline, popups, slanted color blocks).

This file is the source of truth for look and layout. Where code and this file
disagree, ask before changing either. Reference mockups: the "VVIM — Rex-style
redesign" canvas (01 editor, 02 settings, 03 browser, 04 welcome, 05 notebook).

---

## 1. Principles

1. **Panes are cards.** Every tile is a bordered card with its own header, body,
   message row and footer. Cards sit on the window background with an 8px gap.
2. **Content reads like a transcript.** Inside a pane, things happen top to bottom:
   a highlighted `❯` block, then `●` result lines, `⎿` output, `✳` work in progress.
3. **Minimal.** Text and thin lines do the work. No fills on controls, no shadows,
   no gradients, no glows. Color is used on text and small marks, rarely as fills.
4. **Color means something.** Each palette color has one job (§2). Never decoration.
5. **No key hints on screen.** Keys exist (§16) but are not printed in footers,
   welcome screens or rows. Alt+K is the only place that lists them.
6. **The footer is fixed.** Each pane footer shows only: vim mode, file path and
   name, git status, errors and warnings. Nothing else.
7. **Keyboard and mouse both work.** Every action has a key and a clickable control.

---

## 2. Color

Palette ("retro earthy" ANSI set):

| Name | Hex | Job |
|---|---|---|
| Light Sage | `#86A699` | strings, markdown icon, welcome stripe |
| Moss Green | `#6B9E63` | **NORMAL mode**, focus line, active workspace badge, primary action text (`▶ run`), success `●`, git `+`, switch "on" |
| Muted Teal | `#4C827D` | open-folder back flap, welcome stripe |
| Dusty Red | `#99505F` | welcome stripe only |
| Dusty Rose | `#B06482` | .ipynb icon, welcome stripe |
| Acid Olive | `#B1BB1C` | search count `[2/7]`, search hits |
| Warm Sand | `#B9A05E` | **INSERT mode**, `[+]` unsaved, git `~` and `M`, warnings `⚠`, running `✳`, busy kernel dot, add-workspace `+`, cursor line number |
| Near Black | `#000200` | text on the few colored fills (workspace badges, settings button when open) |

UI neutrals:

| Token | Hex | Use |
|---|---|---|
| `bg` | `#0b0d0b` | window background (behind the cards and sidebar) |
| `bg-pane` | `#0e110e` | pane card background |
| `bg-block` | `#171b17` | `❯` prompt block, address/search fields |
| `bg-select` | `#1e231e` | selected sidebar row, **focused** prompt block |
| `bg-cursorline` | `#151915` | editor cursor line |
| `line` | `#262b25` | pane border, header/footer dividers, dashed row dividers |
| `box` | `#3d4842` | control borders, tree guides, output rails, empty slider cells |
| `fg` | `#dcd7c3` | main text |
| `fg-2` | `#a7a897` | secondary text, unfocused titles, file paths in footers |
| `muted` | `#7f8477` | labels, hints, icons at rest, summary lines |

Text-safe tints:

| Token | Hex | Use |
|---|---|---|
| `rose-text` | `#c47a97` | keywords, **SETTINGS mode** |
| `teal-text` | `#5e9a94` | numbers, folder icons, **BROWSER / PICKER mode** |
| `red-text` | `#b8697a` | errors `✗`, git `-`, stderr, .pdf icon |

Syntax: keyword `rose-text`, string Light Sage, function Warm Sand, number
`teal-text`, comment `muted` italic, punctuation `fg-2`.

**Contrast rules**
- Never use Teal (`#4C827D`), Dusty Red or Dusty Rose as small text on `bg`. Use the tints.
- `muted` is for secondary text only (about 5:1 on `bg`).
- Never use color alone for state. Pair it with a word or shape (`[+]`, `✗ 1`, `on`, `●`).

---

## 3. Type

Two fonts, each with one job:

| Font | Where |
|---|---|
| **Inter** (400, 500, 600, 700) | the frame: sidebar labels and rows, pane titles, settings labels and descriptions |
| **JetBrains Mono** (400, 700, italic) | everything inside: code, terminal, tree, transcript lines, footers, message rows, all controls, the VVIM wordmark |

- JetBrains Mono must have box-drawing (`─│├└`) and block (`█▀▄■`) characters.
- Fallbacks: `system-ui, sans-serif` and `ui-monospace, monospace`.
- Sizes: base 13px. Sidebar group labels 11.5px. Footer 12px, line height 1.7.
  Code 13px, editor lines 24px tall. Tree 12.5px, rows 26px.
- Bold only for: the mode word, the focused pane title (600), the selected sidebar row,
  the wordmark, markdown headings, table headers.
- Italic only for comments, the wordmark and the "versatile vim" subtitle.
- Labels are lowercase ("workspaces", "run all", "choose…"). Modes are UPPERCASE.

---

## 4. Window layout (1440 × 900 reference)

```
┌ bg #0b0d0b, padding 8, gap 8 ───────────────────────────────────────────────┐
│ sidebar 248px │ ┌ pane card ───────────────────┐ ┌ pane card ─────────────┐ │
│ VVIM      ⌕ + │ │ header 36                    │ │ header                 │ │
│ workspaces    │ │ (toolbar 34, optional)       │ │ body                   │ │
│ ▣1 personal   │ │ body (transcript / editor)   │ ├────────────────────────┤ │
│ ▣2 code       │ │                              │ ┌ pane card ─────────────┐ │
│ files · ~/... │ ├──────────────────────────────┤ │ ...                    │ │
│ ├ github      │ │ ❯ message row                │ │                        │ │
│ ...           │ ├──────────────────────────────┤ │                        │ │
│ ◐ ⚙     10:57 │ │ footer (2 lines)             │ │                        │ │
└───────────────┴─┴──────────────────────────────┴─┴────────────────────────┴─┘
```

- **No top bar. No global statusline.** Workspaces, theme, settings and the clock
  live in the sidebar. Mode and file info live in each pane footer.
- Pane card: `background: bg-pane; border: 1px solid line; border-radius: 8px; overflow: hidden`.
  The radius is a setting (0–14px, default 8). Set 0 for square corners.
- Panes tile in the same grid as before (1 full, 2 columns, 3 columns, 2×2,
  3×2), with an 8px gap instead of 1px lines. Resize by dragging the gap.
- When the sidebar is hidden, panes take the full width.

---

## 5. Sidebar (248px, no card, sits on `bg`)

Top to bottom, 20px between groups:

1. **Wordmark row** (30px): `VVIM` in Moss, JetBrains Mono 700 italic 15px. On the right, 28px icon buttons:
   file search (`muted`/`fg-2`) and `+` new workspace (Sand).
2. **workspaces** group: label `workspaces` (11.5px, `muted`). Each row is
   - an 18px number badge (radius 4, workspace color fill, Near Black bold mono 11px),
     with colors in order Moss, `teal-text`, Sand, then the rest of the palette
   - the name (Inter, `fg-2`; active: `fg` 600 on `bg-select`, row radius = pane radius)
   - the pane count on the right (mono 11px, `muted`).
3. **Context group**, which depends on the focused pane:
   - editor: `files · ~/path` file tree (§6)
   - browser: `tabs · private` with a `+` (Sand) and closable rows
   - settings: `panes · <workspace>` listing open panes, settings selected
   - notebook: the file tree plus an `outline · N cells` group of markdown headings
4. **Bottom row**: theme button, settings button (30px each, `fg-2`), and the clock
   `HH:MM` (mono 12px, `muted`) on the right. While settings is open, the settings
   button is filled `rose-text` with a Near Black icon.

---

## 6. File tree

- Header: group label `files · ~/folder` plus icon buttons (new file, collapse all), 24px, `muted`.
- Rows 26px, padding 0 10px, JetBrains Mono 12.5px:
  guides (`├ └ │` in `box`), a 15px filled icon (§14), the name, and a git mark on the right
  (`M` Sand, `A` Moss, `?` `muted`).
- Folders and the selected row are `fg`. Files are `fg-2`.
- Selected row: `bg-select`, bold, radius = pane radius.
- No line numbers in the tree. Open/closed folders are shown by the icon, not a chevron.
- Long names end in an ellipsis.

---

## 7. Pane anatomy

### 7.1 Header (36px, bottom border `line`, padding 0 8 0 14)
Left to right:
1. 14px type icon.
2. Title: file or pane name. Focused: Moss (or the mode color), Inter 600. Unfocused: `fg-2`.
   `[+]` in Sand when unsaved.
3. Context in `muted`, starting with `· ` (`· chapter 1`, `· ~/personal/studies`, `· lab/pandas`).
4. Flexible spacer.
5. **Pane actions**: five 26px buttons, 14px icons, stroke 1.6, `muted`, radius 4.
   On hover the icon turns `fg` and the button gets `bg-select`.

```html
<!-- split right -->  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="3.5" y="4.5" width="17" height="15"/><path d="M12 4.5v15"/></svg>
<!-- split below -->  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="3.5" y="4.5" width="17" height="15"/><path d="M3.5 12h17"/></svg>
<!-- pop out -->      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="3.5" y="8.5" width="12" height="12"/><path d="M8.5 8.5v-5h12v12h-5"/></svg>
<!-- maximize -->     <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M14 4h6v6M10 20H4v-6M20 4L4 20"/></svg>
<!-- close -->        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/></svg>
```

Every pane has all five, the welcome pane included. Settings uses the same set (close = close settings).

### 7.2 Toolbar row (optional, 34–40px, bottom border `line`)
Only for panes that need it: the notebook (§12) and the browser address bar (§11.4).

### 7.3 Body
Padding 14–16px. Transcript panes use the vocabulary in §8. Editor panes use §9.

### 7.4 Message row (top border `line`, padding 9–10px 16px, mono 13px)
- Starts with `❯` in `fg-2`.
- Shows what is being typed: `/acceleration`, `:cd …`, with a block cursor.
- Search count on the right in Olive: `[2/7]`.
- Short notices in `muted`: `saved to state.lua`, `kernel busy · 1 cell queued`.
- Empty (just `❯`) otherwise. **Never key hints.**
- A terminal in INSERT shows its cursor as a 1px `red-text` outlined block.

### 7.5 Footer (top border `line`, padding 8px 16px 10px, mono 12px / 1.7, `muted`)
Exactly two lines:

```
▸▸ NORMAL  studies/physics/Physics-v02.pdf [+]
⎇ main +4 ~2 -1 · ✗ 0 ⚠ 0
```

- Line 1: `▸▸ MODE` in the mode color, bold. Two spaces. The path relative to the
  workspace folder in `fg-2`. `[+]` in Sand when unsaved.
  - Non-file panes: terminal shows the shell name (`zsh`), settings shows
    `~/.config/vvim/state.lua`, browser and welcome show `[no file]`.
- Line 2: `⎇ branch`, then `+N` Moss, `~N` Sand, `-N` `red-text` (hide a part when 0),
  then `·`, then `✗ N` in `red-text` and `⚠ N` in Sand (always shown, even at 0).
- Nothing else: no position, encoding, LSP, file type, kernel, workspace name or key hints.
- Long paths end in an ellipsis on the left side of the line, so the file name stays visible.

### 7.6 Focus
- The focused pane gets a 2px line along its top edge in its **mode color**:
  `box-shadow: inset 0 2px 0 <mode color>`.
- Its title is Moss (or the mode color) at 600. Unfocused titles are `fg-2`.
- Every pane keeps its own mode. Unfocused panes still show theirs.

### 7.7 Mode colors

| Mode | Color |
|---|---|
| NORMAL | Moss `#6B9E63` |
| INSERT | Warm Sand `#B9A05E` |
| VISUAL | `rose-text` `#c47a97` |
| COMMAND | Acid Olive `#B1BB1C` |
| BROWSER | `teal-text` `#5e9a94` |
| PICKER | `teal-text` `#5e9a94` |
| SETTINGS | `rose-text` `#c47a97` |

---

## 8. Transcript vocabulary

The shared language of terminal, notebook, settings and PDF panes.

| Element | Look |
|---|---|
| **Prompt block** | `bg-block`, padding 10px 14px, mono 13px. `❯` in `fg-2`, then content; extra lines are indented to align after `❯`. Used for commands, code cells and "where am I" lines (`❯ 1.3 Throwing a ball straight up · page 4 of 38`). |
| **Focused prompt block** | `bg-select` background and `❯` in Moss bold. |
| **Event line** | `● ` + text in `fg`. The dot is Moss for success, `red-text` for failure, `fg` for neutral (`● Running 1 command…`). |
| **Child output** | under an event line, indented 12px with `⎿ ` in `muted`, or a 1px `box` left rail with 14px padding. Text in `fg-2`. Truncate long output with `… +38 rows` in `muted`. |
| **Work in progress** | `✳ Verb…` in Sand, then `(2.1 s · detail)` in `muted`. A `■ stop` button can sit next to it. |
| **Summary line** | one `muted` line (`Read 1 file · 38 pages · 4 figures`, `Ran cell [1] in 0.4 s · no output`). |

Gaps: 10–12px inside a group, 18px between groups.

---

## 9. Editor panes (code, markdown)

- Line-number column 44px, right-aligned, `muted`. Cursor line number Sand on a `bg-cursorline` row.
- Lines are 24px tall, mono 13px.
- Block cursor in `fg` with `bg`-colored text.
- Search hits: `#3a3a1a` background, `#e8ec9a` text. Current hit: Olive fill, Near Black text.
- Empty lines past the end of the file: `~` in `line` color.

---

## 10. Controls (text-minimal; every type is kept)

All controls are JetBrains Mono 13px, `border-radius: 4px`, with no fills or shadows.

| Control | Look |
|---|---|
| **Switch** | the word (`on`/`off`) then a 30×16 track: `1px solid` border, radius 9px, 10px knob. On: Moss border and knob, knob right, word `fg`. Off: `box` border and knob, knob left, word `muted`. Use `role="switch"` and `aria-checked`. |
| **Dropdown** | 26px tall, min-width 200px, `1px solid box`, padding 0 8 0 12. Value in `fg`, a ⌄ chevron in `muted` on the right. |
| **Stepper ‹ option ›** | 26px, `1px solid box`. 28px arrow buttons (`‹` `›` chevrons in `muted`), value centered (min-width 150px). |
| **Button (main)** | 26px, padding 0 12px, `1px solid box`, text `fg`: `choose…`. |
| **Button (secondary)** | the same, with no border and text `muted`: `reset`. |
| **Text action** | no border, 22–26px tall, padding 0 7–8px, `fg-2` (or Moss for run): `▶ run all`, `+ below`, `×`. Hover: `bg-select`. |
| **Slider** | 20 cells of 10×14px, gap 3px. Filled cells Moss, empty cells `box`. Value on the right (mono, 40px, right-aligned). Put a real range input underneath so it stays draggable and keyboard-accessible. |
| **Locked (set in vvim.lua)** | row at 60% opacity, a lock icon before the label, the description "set in vvim.lua, locked here", a dashed `box` border on the control, `cursor: not-allowed`. |
| **Text field** | `bg-block`, radius 4–8, padding 8px 12px, a prompt character first (`❯` colored by the pane's accent). |

---

## 11. Screens

### 11.1 Editor (PDF + split)
- PDF pane: a prompt block naming the section and page, a summary line, then the page
  centered (paper `#ecebe4`, ink `#1a1a17`).
- The message row shows the search with its `[2/7]` count.
- The right column holds a zsh pane (transcript) above a notes.md pane (editor).

### 11.2 Settings (a pane, not a popup)
- Opens as a pane in the current workspace with the full header. Header right side:
  `VVIM <version>` in `muted`, then the pane actions.
- Body: a 230px left column with a border-right of `line`.
  - Search field (`❯` in `rose-text`).
  - Section groups with `muted` labels:
    look (appearance, bars, motion) · work (editor, layout, tree, keybinds) ·
    system (plugins, share, debug).
  - Current section: `bg-select`, 600.
- Right side: a prompt block `❯ appearance · 15 settings · 1 locked by vvim.lua`,
  then rows separated by `1px dashed line`, padding 14px 4px. Each row has the label
  (Inter 500), the description (`muted`) and the control on the right.
- Appearance rows: theme (stepper), opaque window (switch), follow Omarchy (locked
  switch), code font (dropdown), code size (slider, px), line height (slider),
  welcome art (reset + choose…).
- Changes apply immediately and are saved to state.lua. vvim.lua wins over state.lua.
- Message row: `saved to state.lua`.

### 11.3 Welcome (empty workspace)
- One pane titled `1 personal · nothing open`, with all five pane actions.
- Centered with a 26px gap:
  1. The title art: VVIM in ANSI-shadow block letters, Moss, mono 700 34px,
     `line-height: 1`, `skewX(-14deg)`, hard shadow `5px 5px 0 #1f2e1f`. To its left,
     5 slanted stripes (11px tall, 7px gap, skew −14°) in Rose, Teal, Sand,
     Dusty Red and Sage, 78/58/78/44/66px wide.
  2. `versatile vim` in Sage italic, followed by a block cursor.
- Nothing else: no hint line, no key list. The message row is just `❯`.

```
██╗   ██╗██╗   ██╗██╗███╗   ███╗
██║   ██║██║   ██║██║████╗ ████║
██║   ██║██║   ██║██║██╔████╔██║
╚██╗ ██╔╝╚██╗ ██╔╝██║██║╚██╔╝██║
 ╚████╔╝  ╚████╔╝ ██║██║ ╚═╝ ██║
  ╚═══╝    ╚═══╝  ╚═╝╚═╝     ╚═╝
```

### 11.4 Browser pane
- Header (40px): back, forward (`box` when disabled), reload, then an address field
  (`bg-block`, `❯` in `teal-text`, URL in `fg`), a `private` tag in `rose-text`, then the pane actions.
- The body is the web page itself, with no VVIM styling inside.
- The sidebar shows the `tabs` group.
- Footer mode is BROWSER in teal, file `[no file]`. The focus line is teal.

---

## 12. Notebook (.ipynb)

### 12.1 Header and toolbar
- Header: the .ipynb icon, `practice.ipynb` (Moss when focused), `[+]` if unsaved,
  `· lab/pandas`, then the pane actions.
- Toolbar row (34px, bottom border `line`, mono 12.5px, `fg-2`) with text actions:
  `▶ run all` (Moss) · `■ interrupt` · `↻ restart` · `clear outputs` · a 1px divider ·
  `+ code` · `+ markdown` · spacer · **kernel dropdown** on the right:
  `● python3 · lab/.venv ⌄` (dot Moss when idle, Sand when busy, `red-text` when dead).

### 12.2 Cells (transcript style; no cell boxes, no number column)
- **Code cell** = a prompt block. Code is syntax-colored. Extra lines align after `❯`.
- **Focused cell**: `bg-select` block, Moss `❯`, block cursor. Directly above it is
  a cell action row (mono 12px, `muted`): `cell [2]` on the left, and on the right
  `▶ run` (Moss) · `↑` · `↓` · `+ above` · `+ below` · `code ⌄` (cell type dropdown) · `×` (delete).
  Only the focused cell shows this row.
- **Output** follows the block:
  - Result: `● Out[2] · 18 ms` (Moss dot), then `⎿` and the output in `fg-2`.
    Tables are plain monospace text with the header in `fg` and the index in `muted`,
    cut off with `… +N rows`.
  - No output: a summary line `Ran cell [1] in 0.4 s · no output`.
  - Error: a `red-text` dot `● Error[4] · NameError`, then `⎿` with the traceback in `red-text`.
  - Running: `✳ Plotting… (2.1 s · cell [3])` in Sand with a `■ stop` button
    (`1px solid box`, 22px).
- **Markdown cell** (rendered): a heading as bold `fg` text, paragraphs in `fg-2`,
  with no block. Editing a markdown cell turns it into a prompt block with raw markdown.

### 12.3 Notebook footer
`▸▸ INSERT  lab/pandas/practice.ipynb [+]` / `⎇ main +12 ~3 · ✗ 0 ⚠ 0`.
The message row shows kernel notices (`kernel busy · 1 cell queued`).

---

## 13. Sidebar badge and workspace colors

Workspace numbers 1–3 use Moss, `teal-text` and Sand. 4–10 cycle through Sage,
`rose-text`, Olive and `fg-2`. The badge text is always Near Black bold.

---

## 14. File icons (15–16px, filled, original; do not copy language logos)

All icons use a 24 × 24 viewBox. Marks inside are Near Black.

| Type | Shape | Fill |
|---|---|---|
| Folder (closed) | solid folder | `#5e9a94` |
| Folder (open) | back flap `#4C827D` + front `#5e9a94` | teal pair |
| `.py` | rounded square with "py" | Moss |
| `.ipynb` | notebook with a spine line + 2 dots | Rose `#B06482` |
| `.csv` | grid | `#5e9a94` |
| `.md` | wide rect with an "M↓" mark | Sage |
| `.lua` | moon with an orbit dot | `#a7a897` |
| `.pdf` | page with a folded corner + 2 lines | `red-text` |
| other | plain page | `fg-2` |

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
<!-- .pdf -->
<svg viewBox="0 0 24 24"><path d="M5 2h10l4 4v16H5z" fill="#b8697a"/><path d="M8 13h8M8 17h5" stroke="#000200" stroke-width="1.6"/></svg>
```

---

## 15. Motion

- Panes, settings and pickers appear instantly. No slide, no fade.
- The only animations are the blinking block cursor (about 1s) and the `✳` spinner glyph.
- Respect reduced-motion: no blinking and a static `✳` when it is on.

---

## 16. Keys (working set; never printed in the UI except in Alt+K)

| Key | Action |
|---|---|
| Alt+1 … Alt+0 | go to workspace 1–10 |
| Alt+← ↓ ↑ → | focus pane |
| Alt+Shift+arrows | resize pane |
| Ctrl+Alt+Shift+arrows | move pane |
| Alt+Return | new terminal pane |
| Alt+P | file picker |
| Alt+O | change folder (this workspace) |
| Alt+B | toggle sidebar |
| Alt+K | keys list |
| Alt+R | run file / run again |
| Ctrl+C | stop run / interrupt kernel |
| Alt+= / Alt+- | code size |
| Esc | leave the current mode / close settings or a picker |
| `/` `:` | vim search / command (shown in the message row) |
| Shift+Enter | notebook: run cell and move to the next |

The old Alt+E / Alt+D and Alt+F / Alt+D keys are replaced by Alt+P / Alt+O. Remove them from code.

Mouse: click a workspace to switch, `+` to add one, drag pane gaps to resize,
Alt+drag a pane to move it, and click any pane action or text action.

---

## 17. Never

- Shadows (soft or hard), gradients, glows, `▓▒░` fades, or filled/raised buttons.
- Key hints in footers, message rows, welcome screens or setting descriptions.
- Anything in a footer besides mode, path, git and diagnostics.
- A top bar or a global statusline.
- Popups with a dimmed backdrop (settings and pickers open as panes).
- Light text on a colored fill, or Teal/Red/Rose (raw palette) as small text on `bg`.
- Line numbers in the file tree.
- Copied language or brand logos as file icons.
- A VS Code-style bottom output panel. Run output goes in the transcript.

---

## 18. Open decisions

1. **Notebook modes:** Jupyter command/edit vs vim NORMAL/INSERT. `dd` must never
   delete a cell while the user is typing in a cell.
2. **Cell actions on hover:** right now only the focused cell shows its action row.
   Should it also show on hover, to save a click?
3. **Clear outputs:** ask for confirmation, or move it into a `•••` menu?
4. **Pop out:** does it move the pane to a new workspace (current label) or to a separate OS window?
5. **Git line repeats** in every pane of one workspace. Show it only on the focused
   pane, or switch to per-file status (`M`)?
6. **Sliders** are still 20 cells. Keep them, or switch to a thin track and thumb?
7. **Corner radius:** 8px is the default. Decide whether 0 (square, closer to the old BBS look) is the house style.
8. **Narrow windows:** when the sidebar collapses, where do workspaces go?

---

## 19. Tokens for implementation

```lua
-- vvim theme tokens (Rex)
return {
  bg = "#0b0d0b", bg_pane = "#0e110e", bg_block = "#171b17",
  bg_select = "#1e231e", bg_cursorline = "#151915",
  line = "#262b25", box = "#3d4842",
  fg = "#dcd7c3", fg2 = "#a7a897", muted = "#7f8477",
  sage = "#86A699", moss = "#6B9E63", teal = "#4C827D", dusty_red = "#99505F",
  rose = "#B06482", olive = "#B1BB1C", sand = "#B9A05E", near_black = "#000200",
  rose_text = "#c47a97", teal_text = "#5e9a94", red_text = "#b8697a",
  search_bg = "#3a3a1a", search_fg = "#e8ec9a",
  font_ui = "Inter", font_mono = "JetBrains Mono",
  size_base = 13, size_footer = 12, line_code = 24, row_tree = 26,
  pane_gap = 8, window_pad = 8, sidebar_w = 248,
  pane_radius = 8, control_radius = 4,
  header_h = 36, toolbar_h = 34, focus_line = 2,
}
```

```css
:root {
  --bg:#0b0d0b; --bg-pane:#0e110e; --bg-block:#171b17; --bg-select:#1e231e; --bg-cursorline:#151915;
  --line:#262b25; --box:#3d4842; --fg:#dcd7c3; --fg-2:#a7a897; --muted:#7f8477;
  --sage:#86A699; --moss:#6B9E63; --teal:#4C827D; --dusty-red:#99505F; --rose:#B06482;
  --olive:#B1BB1C; --sand:#B9A05E; --near-black:#000200;
  --rose-text:#c47a97; --teal-text:#5e9a94; --red-text:#b8697a;
  --font-ui: Inter, system-ui, sans-serif; --font-mono: "JetBrains Mono", ui-monospace, monospace;
  --pane-radius: 8px; --control-radius: 4px; --gap: 8px;
}
```
