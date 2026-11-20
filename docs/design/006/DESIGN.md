---
version: alpha
name: VVIM · Lattice rice
description: Welcome window rice for VVIM (vim-based tiling IDE). One continuous near-black space, gold accent, a heavy wordmark carrying two image exposures (nebula + gold streaks).
colors:
  primary: "#d9b25c"
  on-primary: "#1c1408"
  background: "#07070a"
  surface-selected: "#201c14"
  line: "#241f16"
  on-surface: "#ece3cf"
  on-surface-muted: "#a89c84"
  label: "#9a8e76"
  icon: "#c2b593"
  quote: "#c2b593"
  file-pdf: "#d9826e"
typography:
  wordmark:
    fontFamily: Unbounded
    fontSize: 250px
    fontWeight: 900
    lineHeight: 1
    letterSpacing: -0.02em
  logo-small:
    fontFamily: Unbounded
    fontSize: 16px
    fontWeight: 800
    letterSpacing: 0.04em
  quote:
    fontFamily: JetBrains Mono
    fontSize: 18px
    fontWeight: 400
  workspace:
    fontFamily: Inter
    fontSize: 17px
    fontWeight: 700
  tree-item:
    fontFamily: Inter
    fontSize: 15px
    fontWeight: 500
  tree-item-strong:
    fontFamily: Inter
    fontSize: 15px
    fontWeight: 700
  section-label:
    fontFamily: Inter
    fontSize: 12px
    fontWeight: 600
    letterSpacing: 0.1em
  clock:
    fontFamily: Inter
    fontSize: 14px
    fontWeight: 500
rounded:
  sm: 4px
  md: 6px
  lg: 8px
spacing:
  sidebar-width: 272px
  sidebar-padding: 10px
  row-height: 31px
  tree-indent: 18px
  icon-button: 28px
  icon: 16px
  workspace-row: 36px
  wordmark-to-quote: 34px
  welcome-inset: 150px
components:
  workspace-badge:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.on-primary}"
    rounded: "{rounded.sm}"
    size: 21px
  workspace-row:
    backgroundColor: "{colors.surface-selected}"
    textColor: "{colors.on-surface}"
    typography: "{typography.workspace}"
    rounded: "{rounded.lg}"
    height: 36px
  tree-row:
    textColor: "{colors.on-surface-muted}"
    typography: "{typography.tree-item}"
    rounded: "{rounded.md}"
    height: 31px
  tree-row-selected:
    backgroundColor: "{colors.surface-selected}"
    textColor: "{colors.on-surface}"
    typography: "{typography.tree-item-strong}"
    rounded: "{rounded.md}"
    height: 31px
  icon-button:
    textColor: "{colors.icon}"
    rounded: "{rounded.md}"
    size: 28px
---

## Overview

VVIM is a vim-based tiling IDE for Linux (Rust, Lua config). This file describes one rice, **Lattice**, for the welcome window shown when no file is open: sidebar (app bar, workspaces, file tree, rice/settings/clock) plus the welcome area (wordmark + rotating quote). Users: Jasper and keyboard-first developers. Tone: dark, quiet, deep space with one warm metal.

What every design must be, in order:
1. Works: every sidebar control is reachable and its result visible.
2. Never cut: text 4.5:1, visible focus, 24px+ targets, icon-only buttons named.
3. Lean: each element has one job, said once.
4. Consistent: one row anatomy, one button anatomy, one accent.
5. Pragmatic: the smallest thing that fully works; motion planned, not added.

## Colors

- **One space, one metal.** The window, sidebar and welcome area share `background` (#07070a). There is no card or panel fill; the sidebar is separated from the welcome area by one hairline (`line`, gold at 14% on black).
- **Gold (`primary`) is the only accent**: the workspace badge, the small logo, selection tints (`surface-selected`, gold at 12% on black). Nothing else is gold, so gold always means "you are here".
- Text levels: `on-surface` for names and selected rows (15.8:1 on background), `on-surface-muted` for unselected tree rows, `label` for section labels (6.2:1 on background, about 5.75:1 where the ambient image is brightest; do not go darker), `icon`/`quote` #c2b593.
- `file-pdf` is the only file-type colour in the tree; other file types stay `on-surface-muted`.
- **Ambient image:** the gold-streak image covers the whole window at 16% opacity, under a radial vignette (transparent at 62%/48%, `background` at 85% at the edges). It gives depth; it never sits behind text at more than 16%.

## Typography

- Wordmark: Unbounded 900, 250px, line-height 1, tracking −0.02em. Only the welcome area uses it.
- Small logo (app bar): Unbounded 800, 16px, gold. Same face as the wordmark so the two read as one brand.
- Chrome: Inter. Workspace name 17/700; top-level tree items 15/700; nested items 15/500; section labels 12/600 uppercase, 0.1em tracking; clock 14 with tabular figures.
- Quote: JetBrains Mono italic 18px in `quote`. The quote rotates (Aristotle, Marie Curie…); the layout must hold the longest one on one line at 1647px wide or wrap under the wordmark, never truncate.

## Layout

- Window 1920×1080. Sidebar 272px, padding 14/10/18px, stacked: app bar (logo, search, new workspace) → 26px → Workspaces → 40px → folder header with its four actions → 12px → tree → bottom bar (rice, settings, clock) pinned with `margin-top: auto`.
- Tree rows 31px; each level indents 18px; top-level rows carry a 16px chevron column so their icons align.
- **Welcome block:** wordmark and quote stacked, left-aligned, vertically centred, 34px apart. The block starts 150px inside the welcome area. **Given (Jasper's hand edit):** the welcome area's left edge was moved from 273px to 453px, so the wordmark starts 603px from the window's left edge, about a third of the way across. Keep that position.

## Elevation & Depth

No shadows and no raised surfaces. Depth comes only from the ambient image and the vignette (see Colors). The double exposure in the wordmark is the one layered element.

## Shapes

- Radii: 4px badge, 6px tree rows and icon buttons, 8px workspace row. Nothing else is rounded; the window and the welcome area have no border or radius.
- **Wordmark double exposure:** two copies of the word in the same box. Bottom copy filled with the nebula image (`background-clip: text`, image at 1300px wide, positioned 40%/30%, saturate 1.2, brightness 1.2). Top copy filled with the gold-streak image (1400px wide, 60%/20%, brightness 1.6, contrast 1.3) with `mix-blend-mode: screen` at 90% opacity. The bottom copy is the real `<h1>`; the top copy is `aria-hidden`.

## Components

- **Workspace row:** 21px gold badge with the workspace number + name; selected state = `surface-selected` fill. One row per workspace.
- **Folder header:** uppercase label + New file, New folder, Refresh, Collapse all as 28px icon buttons, each with an `aria-label`.
- **Tree row:** chevron (top level only) + 15px type icon + name, truncated with an ellipsis. Selected = `surface-selected` fill + `on-surface` bold text.
- **Icon button:** 28×28, transparent, 6px radius, 16px icon in `icon`, focus ring 2px currentColor with a 1px offset.
- **Bottom bar:** Rice and Settings buttons left, clock right.

## Do's and Don'ts

Do:
- Keep the double exposure inside the wordmark; the rest of the window stays one flat black space.
- Keep gold for "selected / here" only.
- Re-derive every colour from this rice's images and tokens; never recolour the default (kanagawa-dragon) rice.
- Keep the welcome block left-aligned at the hand-set position (wordmark at about 603px).

Don't:
- No rice stripes in this rice. They were removed from beside the quote (Jasper, F-20261120-6).
- No background scenes behind the logo or full-bleed artwork in the welcome area. The effect lives in the logo itself (F-20261120-4).
- No panel cards, borders or shadows around the welcome area or the sidebar beyond the one hairline.
- No keybind hints on screen (earlier VVIM decision).
- No second accent colour; no gold on text that isn't selected or the logo.
- Don't show the workspace name again in the welcome area; the sidebar already shows it.

## Motion

No motion has been designed or judged yet. Proposed default, not a rule: the wordmark fades in once when the welcome area opens (opacity 0→1, 260ms, ease-out); no looping or drifting images. Reduced motion: shown instantly. Hover on rows and buttons: `surface-selected` fill in 140ms.

## Iconography

Stand-in icons are hand-set Lucide-style 24-grid strokes at 1.6px (search, plus, file-plus, folder-plus, refresh, collapse, chevrons, folder, file, palette, settings), marked as a shortcut. VVIM's own set has not been named; the earlier working assumption is Codicons (CC BY 4.0, attribution needed). Swap the set once, at the root, when it's named. One family only; icons always paired with an `aria-label` when they have no visible word.

Image assets: nebula and gold-streak images come from wallhaven.cc. Their licences are unverified, so check them before shipping this rice with VVIM.

## refine-me

- Generated 2026-11-20 by `/refine-me export` from canvas "VVIM welcome · double exposure", artboard R3-Lattice (version 1795161149-d7d1).
- Evidence: F-20261118-3 (VVIM context), F-20261120-4, F-20261120-5, F-20261120-6. Preferences P-1…P-5 left out (e-commerce/landing only). R3 itself is unjudged apart from the stripe removal and the moved welcome block.
- Separate from the 2026-11-18 DESIGN.md for the default rice (vrex, kanagawa-dragon); that file stays in force for the default.
- Designs made from this file: bring them back with `/refine-me save` so the skill keeps learning.
- Hand edits to this file are read back as judgments.
