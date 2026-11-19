# Popups, design 003

Mockups: `popups.html?s=<screen>`, rendered to `generated/<screen>.png` (1440×900, kanagawa-dragon, vrex rice). Tokens and rules: `DESIGN.md`.

## One shell for every popup
- **Pages** (each shown as the only tile in the mockups; in vrex they open as tiles: find file, change folder, keys, run, tests, variables, settings/rebind) use the pane card. It has a header (page icon in `secondary`, lowercase title, pane buttons) and a footer (mode in `primary`, then path, git, counts). The header shows no breadcrumb.
- **Overlays** (menu, themes tray, unsaved changes) use `surface-raised` with a hairline. Only modal ones (themes, unsaved) dim the window.
- One search field: a 34px field with a 3:1 border and a light focus ring (never the accent). The count of matches goes inside it on the right ("7 of 2,340 files").
- One list row: 28px, a file badge or line icon, the name, then the folder path in muted code font, with right-aligned extras (git letter, time, duration). The selected row gets a fill and a 2px `primary` bar, so it never relies on colour alone.
- Group headings: small uppercase `label` text. The gap between groups is twice the gap between rows.
- One primary button per view at most.

## Per popup
| Screen | Decisions |
|---|---|
| files | List and preview side by side. Matched letters are `primary` and semibold. Git letters: M `warning`, A `primary`, ? muted. The preview header shows the file's size and line count once. |
| folder | The scope ("for workspace 1 stargazer only") sits under the field. Rows are grouped as *recent* (with when) and *in ~/code…*. The preview lists what is inside the folder. "open here" is the primary button, "new workspace" the secondary. |
| keys | The real default binds, in 6 groups, in columns about 300px wide (3 at this width) so keys stay near their labels. Keys are plain code-font text, with no keycap boxes. One way out: "change keys in settings". |
| run | The command, folder and Python come first. The status is an icon plus a word ("exited 1"), not colour alone. stderr lines get a red bar in the gutter as well as red text. "run again" shows its key. |
| tests | Summary counts, then tests grouped by file and indented under it, with marks of different shapes (✓ × ⊘). The failure report sits beside the list, with one action: "open line 24". |
| variables | A real table (name, type, size, value). Size is right-aligned. Types are `tertiary`. |
| menu | The tree's file menu: line icons in a column, separators between groups, and delete in `error` with a trash icon. The same component, given a heading and radio dots, serves the Python menu (Alt+Shift+E) and the launch configs menu (Alt+L). |
| themes | A temporary mode: the window dims and VVIM's palette cards sit in a row. The selected card is large with a `primary` ring. The single hint line names what Esc returns to. |
| unsaved | The title says the count. Files are grouped by workspace, with +/− lines. Discard is on the far left in `error`. Save is primary and has focus. The y/n/c keys are on the buttons. |
| rebind | Edits the row in place: the row expands to show "now Alt+S", the capture field, and the conflict warning that VVIM already computes. Done is primary. The floating dialog covered the row it was editing, so it was dropped. |

## Motion
| Trigger | Element | Change | Duration / easing | Purpose |
|---|---|---|---|---|
| open (overlay) | menu, unsaved card | opacity 0→1, scale .98→1 from the pointer / centre | 160ms, `cubic-bezier(.2,.8,.2,1)` | continuity: where it came from |
| open (page) | tile | follows the layout's tile insert | 220ms | orientation |
| modal open | scrim | opacity 0→.55 | 160ms, ease | focus |
| selection moves | row fill and bar | translateY to the new row | 120ms | feedback, so you don't lose your place |
| themes ←/→ | palette cards | the selected card grows (transform), the window cross-fades to the new palette | 220ms / 160ms ease | orientation and live preview |
| rebind expands | row group | height reveal, field fades in | 220ms | continuity |
| close / Esc | any popup | the reverse of open | 120ms | feedback |

Reduced motion: everything is instant, and the scrim appears without a fade.

Skipped: hover states (not visible in a static PNG); the bbs rice versions of each popup; empty and loading states (find file still walking, run while running, no tests found).
