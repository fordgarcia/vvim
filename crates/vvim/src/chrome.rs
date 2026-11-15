// SPDX-License-Identifier: GPL-3.0-or-later
//! What VVIM draws around Neovim (design 004): the top bar, the statusline, tile name
//! tags and the welcome. Every colour and part comes from a setting.

use crate::render::rgb;
use crate::settings::Settings;
use gtk4::cairo::Context;
use gtk4::pango;
use std::f64::consts::PI;
use vvim_core::tiles::Rect;

/// Slant of coloured segments' cut edges (design 004 §5).
const SLANT: f64 = 10.0;

/// Something clickable in the chrome.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    /// Index into the workspace list.
    Workspace(usize),
    NewWorkspace,
    Palette,
    Settings,
    TreeToggle,
    /// A title bar's ×: close that tile (its grid).
    CloseTile(u64),
    /// A peek strip (`tiles.peek_tags`): go to that tile (its grid).
    Peek(u64),
    /// The statusline's Python: opens the environment menu.
    Python,
    Tree(crate::tree::Hit),
    Debug(crate::debug::Hit),
    Web(crate::browser::Hit),
}

/// The interface font at the size setting `size` (see `Settings::ui_px`).
fn ui_font(s: &Settings, size: &str, bold: bool) -> pango::FontDescription {
    let mut f = pango::FontDescription::from_string(&format!("{} {}px", s.text("ui.font"), s.ui_px(size)));
    if bold {
        f.set_weight(pango::Weight::Bold);
    }
    f
}

/// Draws `text` vertically centred in the band `y..y+h`; returns its width.
fn label(cr: &Context, layout: &pango::Layout, font: &pango::FontDescription, text: &str, colour: u32, x: f64, (y, h): (f64, f64)) -> f64 {
    layout.set_font_description(Some(font));
    layout.set_text(text);
    let (w, th) = layout.pixel_size();
    rgb(cr, colour);
    cr.move_to(x, y + (h - th as f64) / 2.0);
    pangocairo::functions::show_layout(cr, layout);
    w as f64
}

fn width(layout: &pango::Layout, font: &pango::FontDescription, text: &str) -> f64 {
    layout.set_font_description(Some(font));
    layout.set_text(text);
    layout.pixel_size().0 as f64
}

/// A filled segment whose left and/or right edge is cut on a slant.
fn segment(cr: &Context, (x, y, w, h): (f64, f64, f64, f64), left: bool, right: bool, colour: u32) {
    rgb(cr, colour);
    cr.move_to(x + if left { SLANT } else { 0.0 }, y);
    cr.line_to(x + w, y);
    cr.line_to(x + w - if right { SLANT } else { 0.0 }, y + h);
    cr.line_to(x, y + h);
    cr.close_path();
    let _ = cr.fill();
}

pub struct TopBar<'a> {
    pub workspaces: &'a [String],
    pub current: usize,
    pub clock: String,
    pub tree_open: bool,
    /// Browser mode's search bar.
    pub address: Option<Address<'a>>,
}

pub struct Address<'a> {
    pub text: &'a str,
    pub editing: bool,
    pub selected: bool,
    /// The caret's byte index in `text` while editing.
    pub caret: usize,
    /// Private mode's mark beside the field (`browser.private_mark`).
    pub private: bool,
    /// The page loading, 0…1.
    pub progress: f64,
}

/// Design 004 §6: wordmark, workspaces (the active one a slanted Moss block), `+`, the
/// clock, and the theme + settings block. Returns the clickable parts.
pub fn topbar(cr: &Context, s: &Settings, bar: &TopBar, w: f64) -> Vec<(Rect, Hit)> {
    let h = s.num("topbar.height");
    let mut hits = Vec::new();
    rgb(cr, s.color("colors.bar"));
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.fill();
    let layout = pangocairo::functions::create_layout(cr);
    let (font, bold) = (ui_font(s, "topbar.font_size", false), ui_font(s, "topbar.font_size", true));
    let k = s.num("topbar.icon_size") / 16.0;
    let mut x = 12.0;
    if s.flag("topbar.tree_toggle") {
        // Design 004 §6.1: a teal block while the tree shows, teal text while hidden.
        let tw = width(&layout, &bold, "tree") + 14.0 * k + 6.0;
        let seg = tw + 2.0 * 12.0 + SLANT;
        let ink = if bar.tree_open {
            segment(cr, (0.0, 0.0, seg, h), false, true, s.color("colors.tree_toggle"));
            s.color("colors.on_fill")
        } else {
            s.color("colors.tree_toggle_text")
        };
        scaled(cr, k, (12.0, h / 2.0), || tree_icon(cr, 12.0, h / 2.0, ink));
        label(cr, &layout, &bold, "tree", ink, 12.0 + 14.0 * k + 6.0, (0.0, h));
        hits.push((Rect { x: 0.0, y: 0.0, w: seg, h }, Hit::TreeToggle));
        x = seg + 8.0;
    }
    if s.flag("topbar.wordmark") {
        let mut mark = bold.clone();
        mark.set_style(pango::Style::Italic);
        x += label(cr, &layout, &mark, "VVIM", s.color("colors.wordmark"), x, (0.0, h)) + 16.0;
    }
    for (i, name) in bar.workspaces.iter().enumerate() {
        let text = format!("{} {}", i + 1, name);
        let active = i == bar.current;
        let tw = width(&layout, if active { &bold } else { &font }, &text);
        let seg = tw + 24.0 + if active { 2.0 * SLANT } else { 0.0 };
        if active {
            segment(cr, (x, 0.0, seg, h), true, true, s.color("colors.workspace_active"));
            label(cr, &layout, &bold, &text, s.color("colors.on_fill"), x + SLANT + 12.0, (0.0, h));
        } else {
            label(cr, &layout, &font, &text, s.color("colors.workspace"), x + 12.0, (0.0, h));
        }
        hits.push((Rect { x, y: 0.0, w: seg, h }, Hit::Workspace(i)));
        x += seg;
    }
    let plus = label(cr, &layout, &bold, "+", s.color("colors.add"), x + 12.0, (0.0, h));
    hits.push((Rect { x, y: 0.0, w: plus + 24.0, h }, Hit::NewWorkspace));
    x += plus + 24.0 + 12.0;

    let mut right = w;
    if s.flag("topbar.tools") {
        let button = 28.0_f64.max(16.0 * k + 12.0);
        let block = 2.0 * button + SLANT + 12.0;
        right -= block;
        segment(cr, (right, 0.0, block, h), true, false, s.color("colors.tools"));
        let ink = s.color("colors.on_fill");
        let palette = Rect { x: right + SLANT + 4.0, y: (h - button) / 2.0, w: button, h: button };
        let gear = Rect { x: palette.x + button, ..palette };
        scaled(cr, k, centre(palette), || palette_icon(cr, palette, ink));
        scaled(cr, k, centre(gear), || gear_icon(cr, gear, ink));
        hits.push((palette, Hit::Palette));
        hits.push((gear, Hit::Settings));
    }
    if s.flag("topbar.clock") {
        let cw = width(&layout, &font, &bar.clock);
        right -= cw + 16.0;
        label(cr, &layout, &font, &bar.clock, s.color("colors.clock"), right, (0.0, h));
    }
    if let Some(a) = &bar.address {
        hits.extend(address(cr, s, &layout, &font, a, (x, right - 16.0), h));
    }
    hits
}

/// Back, forward, reload and the address or search, from `x0` to `x1`.
fn address(cr: &Context, s: &Settings, layout: &pango::Layout, font: &pango::FontDescription, a: &Address, (x0, x1): (f64, f64), h: f64) -> Vec<(Rect, Hit)> {
    use crate::browser::Hit as Web;
    let mut hits = Vec::new();
    let mut x = x0;
    for (glyph, hit) in [("←", Web::Back), ("→", Web::Forward), ("↻", Web::Reload)] {
        let w = label(cr, layout, font, glyph, s.color("colors.bar_text"), x + 6.0, (0.0, h)) + 12.0;
        hits.push((Rect { x, y: 0.0, w, h }, Hit::Web(hit)));
        x += w;
    }
    let mut field = Rect { x: x + 6.0, y: 5.0, w: x1 - x - 6.0, h: h - 10.0 };
    if field.w < 60.0 {
        return hits;
    }
    if a.private {
        let tw = width(layout, font, "private") + 16.0;
        field.w -= tw + 6.0;
        rgb(cr, s.color("colors.select"));
        cr.rectangle(field.x + field.w + 6.0, field.y, tw, field.h);
        let _ = cr.fill();
        label(cr, layout, font, "private", s.color("colors.fg"), field.x + field.w + 14.0, (field.y, field.h));
    }
    rgb(cr, s.color("colors.bg"));
    cr.rectangle(field.x, field.y, field.w, field.h);
    let _ = cr.fill();
    if a.editing {
        rgb(cr, s.color("colors.focus"));
        cr.set_line_width(1.0);
        cr.rectangle(field.x + 0.5, field.y + 0.5, field.w - 1.0, field.h - 1.0);
        let _ = cr.stroke();
    }
    if a.progress > 0.0 && a.progress < 1.0 {
        rgb(cr, s.color("colors.focus"));
        cr.rectangle(field.x, field.y + field.h - 2.0, field.w * a.progress, 2.0);
        let _ = cr.fill();
    }
    let (text, colour) = if a.text.is_empty() { ("search or type an address", s.color("colors.bar_text")) } else { (a.text, s.color("colors.fg")) };
    let _ = cr.save();
    cr.rectangle(field.x, field.y, field.w - 8.0, field.h);
    cr.clip();
    // While typing, the caret stays in view.
    let tw = width(layout, font, text);
    let cw = if a.text.is_empty() { 0.0 } else { width(layout, font, a.text.get(..a.caret).unwrap_or(a.text)) };
    let tx = if a.editing { (field.x + 8.0).min(field.x + field.w - 12.0 - cw) } else { field.x + 8.0 };
    if a.editing && a.selected && !a.text.is_empty() {
        rgb(cr, s.color("colors.select"));
        cr.rectangle(tx - 2.0, field.y + 5.0, tw + 4.0, field.h - 10.0);
        let _ = cr.fill();
    }
    label(cr, layout, font, text, colour, tx, (field.y, field.h));
    if a.editing {
        let cx = if a.text.is_empty() { field.x + 8.0 } else { tx + cw + 1.0 };
        rgb(cr, s.color("colors.fg"));
        cr.rectangle(cx, field.y + 6.0, 1.5, field.h - 12.0);
        let _ = cr.fill();
    }
    let _ = cr.restore();
    hits.push((field, Hit::Web(Web::Address)));
    hits
}

fn centre(r: Rect) -> (f64, f64) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// Runs `draw` scaled by `k` about `at`: the icons are drawn at 16 px.
pub fn scaled(cr: &Context, k: f64, at: (f64, f64), draw: impl FnOnce()) {
    let _ = cr.save();
    cr.translate(at.0, at.1);
    cr.scale(k, k);
    cr.translate(-at.0, -at.1);
    draw();
    let _ = cr.restore();
}

fn tree_icon(cr: &Context, x: f64, cy: f64, ink: u32) {
    rgb(cr, ink);
    cr.rectangle(x, cy - 6.0, 6.0, 4.0);
    cr.rectangle(x + 8.0, cy - 2.0, 6.0, 4.0);
    cr.rectangle(x + 8.0, cy + 4.0, 6.0, 4.0);
    let _ = cr.fill();
    cr.set_line_width(1.4);
    cr.move_to(x + 2.5, cy - 2.0);
    cr.line_to(x + 2.5, cy + 6.0);
    cr.line_to(x + 8.0, cy + 6.0);
    cr.move_to(x + 2.5, cy);
    cr.line_to(x + 8.0, cy);
    let _ = cr.stroke();
}

fn palette_icon(cr: &Context, r: Rect, ink: u32) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rgb(cr, ink);
    cr.set_line_width(1.6);
    cr.arc(cx, cy, 7.0, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    for (dx, dy) in [(-3.0, -2.5), (1.0, -3.5), (3.5, 0.5)] {
        cr.arc(cx + dx, cy + dy, 1.3, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

fn gear_icon(cr: &Context, r: Rect, ink: u32) {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    rgb(cr, ink);
    cr.set_line_width(1.6);
    cr.arc(cx, cy, 4.5, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.set_line_width(2.2);
    for i in 0..8 {
        let a = i as f64 * PI / 4.0;
        cr.move_to(cx + 5.0 * a.cos(), cy + 5.0 * a.sin());
        cr.line_to(cx + 7.5 * a.cos(), cy + 7.5 * a.sin());
    }
    let _ = cr.stroke();
}

/// What the statusline shows about the focused tile.
pub struct Status<'a> {
    pub mode: &'a str,
    pub branch: Option<&'a str>,
    pub project: &'a str,
    pub file: String,
    pub modified: bool,
    pub errors: u64,
    pub warnings: u64,
    /// Added, changed, removed lines (gitsigns).
    pub git: Option<(u64, u64, u64)>,
    pub lsp: &'a str,
    pub filetype: &'a str,
    /// A notebook's kernel and its state (`idle`, `busy`, `starting`, `off`).
    pub kernel: Option<(&'a str, &'a str)>,
    /// `8:7` and `Top`/`Bot`/`All`/`42%`.
    pub position: Option<(String, String)>,
    /// The project's Python (a virtualenv's name or `python3`), on Python files and notebooks.
    pub python: Option<String>,
}

/// The audio visualizer as the statusline's top row (the statusline is drawn `wave` px
/// taller first): `statusline.visualizer_bars` columns share the window's width, each
/// shows the bar under it up to its level, beats (low bands) in the middle mirrored
/// outward. Between them the editor's background, or a dimmed copy of the bar.
pub fn wave(cr: &Context, s: &Settings, y: f64, w: f64, wave: f64, levels: Option<(Vec<f64>, f64)>) {
    let (cells, background) = (s.num("statusline.visualizer_bars") as usize, s.flag("statusline.visualizer_background"));
    let cw = w / cells.max(1) as f64;
    cr.set_fill_rule(gtk4::cairo::FillRule::EvenOdd);
    cr.rectangle(0.0, y - wave, w, wave);
    if let Some((levels, alpha)) = levels.filter(|(l, _)| !l.is_empty()) {
        for i in 0..cells {
            let band = mirrored(i, cells);
            let bh = levels.get(band).copied().unwrap_or(0.0).clamp(0.0, 1.0) * alpha * wave;
            cr.rectangle(i as f64 * cw, y - bh, (cw - 1.0).max(1.0), bh);
        }
    }
    let bg = s.color("colors.bg");
    cr.set_source_rgba(((bg >> 16) & 0xff) as f64 / 255.0, ((bg >> 8) & 0xff) as f64 / 255.0, (bg & 0xff) as f64 / 255.0, if background { 0.65 } else { 1.0 });
    let _ = cr.fill();
    cr.set_fill_rule(gtk4::cairo::FillRule::Winding);
}

/// Which band cell `i` of `cells` shows: 0 (the beats) in the middle, higher outward.
fn mirrored(i: usize, cells: usize) -> usize {
    (2 * i + 1).abs_diff(cells) / 2
}

/// Mode name and fill colour key, as design 004 §7.
pub fn mode_label(mode: &str) -> (&'static str, &'static str) {
    match mode {
        m if m.starts_with("insert") => ("INSERT", "colors.mode_insert"),
        m if m.starts_with("visual") || m.starts_with("select") => ("VISUAL", "colors.mode_visual"),
        m if m.starts_with("cmdline") => ("COMMAND", "colors.mode_command"),
        m if m.starts_with("replace") => ("REPLACE", "colors.mode_insert"),
        "terminal" => ("TERMINAL", "colors.mode_terminal"),
        "picker" => ("PICKER", "colors.mode_picker"),
        "settings" => ("SETTINGS", "colors.tools"),
        "browser" => ("BROWSER", "colors.workspace_active"),
        "cell" => ("CELL", "colors.mode_cell"),
        _ => ("NORMAL", "colors.mode_normal"),
    }
}

/// Design 004 §7: chained slanted segments (mode, branch, project), the file, and on
/// the right diagnostics, git changes, language servers, file type and the position block.
/// Draws VVIM's statusline; returns its empty middle, from x to x (for the command line).
/// `wave` px above `y` are the visualizer's row: the fills reach up into it, the text stays below.
/// Also returns where the Python segment is, to click.
pub fn statusline(cr: &Context, s: &Settings, st: &Status, y: f64, w: f64, wave: f64) -> (f64, f64, Option<Rect>) {
    let h = s.num("statusline.height");
    rgb(cr, s.color("colors.bar"));
    cr.rectangle(0.0, y - wave, w, h + wave);
    let _ = cr.fill();
    let layout = pangocairo::functions::create_layout(cr);
    let (font, bold) = (ui_font(s, "statusline.font_size", false), ui_font(s, "statusline.font_size", true));
    let pad = 12.0;
    let k = s.num("statusline.icon_size") / 16.0;

    // Without Vim keys there are no modes to show.
    let mut x = if s.flag("editor.vim_keys") {
        let (mode, fill) = mode_label(st.mode);
        let seg = width(&layout, &bold, mode) + 2.0 * pad + SLANT;
        segment(cr, (0.0, y - wave, seg, h + wave), false, true, s.color(fill));
        label(cr, &layout, &bold, mode, s.color("colors.on_fill"), pad, (y, h));
        seg - SLANT
    } else {
        -SLANT
    };
    let chained = |cr: &Context, icon: fn(&Context, f64, f64, u32), text: &str, fill: u32, x: &mut f64| {
        let tw = width(&layout, &font, text);
        let iw = 14.0 * k + 4.0;
        let seg = tw + 2.0 * pad + 2.0 * SLANT + iw;
        segment(cr, (*x, y - wave, seg, h + wave), true, true, fill);
        let at = (*x + SLANT + pad, y + h / 2.0);
        scaled(cr, k, at, || icon(cr, at.0, at.1, s.color("colors.bar_text")));
        label(cr, &layout, &font, text, s.color("colors.bar_text"), *x + SLANT + pad + iw, (y, h));
        *x += seg - SLANT;
    };
    if s.flag("statusline.branch")
        && let Some(branch) = st.branch.filter(|b| !b.is_empty())
    {
        chained(cr, branch_icon, branch, s.color("colors.branch"), &mut x);
    }
    if s.flag("statusline.project") && !st.project.is_empty() {
        chained(cr, folder_icon, st.project, s.color("colors.project"), &mut x);
    }
    x += SLANT + pad;
    x += label(cr, &layout, &font, &st.file, s.color("colors.bar_text"), x, (y, h));
    if st.modified {
        x += 8.0 + label(cr, &layout, &font, "[+]", s.color("colors.modified"), x + 8.0, (y, h));
    }

    let mut right = w;
    if let Some((pos, scroll)) = &st.position {
        let text = format!("{pos}  {scroll}");
        let seg = width(&layout, &bold, &text) + 2.0 * pad + SLANT;
        right -= seg;
        segment(cr, (right, y - wave, seg, h + wave), true, false, s.color("colors.position"));
        label(cr, &layout, &bold, &text, s.color("colors.on_fill"), right + SLANT + pad, (y, h));
    }
    // Right to left; `gap` is the room after each item (smaller inside a group).
    let mut put = |text: &str, colour: u32, gap: f64| {
        right -= width(&layout, &font, text) + gap;
        (right, label(cr, &layout, &font, text, colour, right, (y, h)))
    };
    if s.flag("statusline.filetype") && !st.filetype.is_empty() {
        put(st.filetype, s.color("colors.bar_text"), pad);
    }
    let mut python = None;
    if s.flag("statusline.python")
        && let Some(name) = &st.python
    {
        let text = format!("py {name}");
        let (at, tw) = put(&text, s.color("colors.added"), pad);
        python = Some(Rect { x: at, y, w: tw, h });
    }
    if s.flag("statusline.notebook")
        && let Some((kernel, state)) = st.kernel
    {
        let colour = match state {
            "busy" | "starting" => s.color("colors.warning"),
            "idle" => s.color("colors.added"),
            _ => s.color("colors.name_tag"),
        };
        put(&format!("● {state}"), colour, pad);
        put(kernel, s.color("colors.bar_text"), 8.0);
    }
    if s.flag("statusline.lsp") && !st.lsp.is_empty() {
        put(&format!("LSP {}", st.lsp), s.color("colors.bar_text"), pad);
    }
    if s.flag("statusline.git")
        && let Some((added, changed, removed)) = st.git
    {
        put(&format!("-{removed}"), s.color("colors.error"), pad);
        put(&format!("~{changed}"), s.color("colors.warning"), 6.0);
        put(&format!("+{added}"), s.color("colors.added"), 6.0);
    }
    if s.flag("statusline.diagnostics") {
        put(&format!("⚠ {}", st.warnings), s.color("colors.warning"), pad);
        put(&format!("✗ {}", st.errors), s.color("colors.error"), 8.0);
    }
    (x + 2.0 * pad, right - 2.0 * pad, python)
}

fn branch_icon(cr: &Context, x: f64, cy: f64, ink: u32) {
    rgb(cr, ink);
    cr.set_line_width(1.5);
    cr.arc(x + 3.0, cy + 5.0, 2.0, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.arc(x + 3.0, cy - 5.0, 2.0, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.arc(x + 11.0, cy - 3.0, 2.0, 0.0, 2.0 * PI);
    let _ = cr.stroke();
    cr.move_to(x + 3.0, cy - 3.0);
    cr.line_to(x + 3.0, cy + 3.0);
    cr.move_to(x + 11.0, cy - 1.0);
    cr.curve_to(x + 11.0, cy + 2.0, x + 3.0, cy + 1.0, x + 3.0, cy + 3.0);
    let _ = cr.stroke();
}

fn folder_icon(cr: &Context, x: f64, cy: f64, ink: u32) {
    rgb(cr, ink);
    cr.move_to(x, cy - 5.0);
    cr.line_to(x + 5.0, cy - 5.0);
    cr.line_to(x + 7.0, cy - 3.0);
    cr.line_to(x + 14.0, cy - 3.0);
    cr.line_to(x + 14.0, cy + 5.0);
    cr.line_to(x, cy + 5.0);
    cr.close_path();
    let _ = cr.fill();
}

/// Design 004 §8: the file name in a tile's top-right corner; Moss bold with `[+]` on the
/// focused tile, muted on the others.
pub fn name_tag(cr: &Context, s: &Settings, r: Rect, name: &str, modified: bool, focused: bool) {
    if name.is_empty() {
        return;
    }
    let layout = pangocairo::functions::create_layout(cr);
    let font = ui_font(s, "tiles.name_tag_size", focused);
    let text = if focused && modified { format!("{name} [+]") } else { name.to_string() };
    let tw = width(&layout, &font, &text);
    let colour = if focused { s.color("colors.focus") } else { s.color("colors.name_tag") };
    label(cr, &layout, &font, &text, colour, r.x + r.w - 12.0 - tw, (r.y + 6.0, layout.pixel_size().1 as f64));
}

/// Design 004 §8 "Peek": a dimmed strip at the tiles' edge for the tiles scrolled out of
/// view there, with the nearest one's name (sideways in a tall strip) and `+N` for the rest.
pub fn peek(cr: &Context, s: &Settings, strip: Rect, name: &str, more: usize) {
    let _ = cr.save();
    cr.rectangle(strip.x, strip.y, strip.w, strip.h);
    cr.clip();
    rgb(cr, s.color("colors.bg"));
    let _ = cr.paint_with_alpha(0.85);
    rgb(cr, s.color("colors.box"));
    cr.set_line_width(1.0);
    cr.rectangle(strip.x + 0.5, strip.y + 0.5, strip.w - 1.0, strip.h - 1.0);
    let _ = cr.stroke();
    let layout = pangocairo::functions::create_layout(cr);
    let font = ui_font(s, "tiles.name_tag_size", false);
    let tall = strip.h > strip.w;
    let badge = if more > 0 { format!("+{more}") } else { String::new() };
    let bw = if badge.is_empty() { 0.0 } else { width(&layout, &font, &badge) };
    let long = if tall { strip.h } else { strip.w } - bw - 40.0;
    layout.set_width((long.max(1.0) * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::Middle);
    let (tw, th) = (width(&layout, &font, name), layout.pixel_size().1 as f64);
    cr.translate(strip.x + strip.w / 2.0, strip.y + strip.h / 2.0);
    if tall {
        cr.rotate(-std::f64::consts::FRAC_PI_2);
    }
    label(cr, &layout, &font, name, s.color("colors.name_tag"), -tw / 2.0, (-th / 2.0, th));
    let _ = cr.restore();
    if !badge.is_empty() {
        layout.set_width(-1);
        let (x, y) = if tall { (strip.x + (strip.w - bw) / 2.0, strip.y + 8.0) } else { (strip.x + strip.w - bw - 12.0, strip.y + (strip.h - th) / 2.0) };
        label(cr, &layout, &font, &badge, s.color("colors.focus"), x, (y, th));
    }
}

/// The keys just pressed (`keystrokes.*`), in a corner of `area`.
pub fn keystrokes(cr: &Context, s: &Settings, keys: &[String], area: Rect) {
    let layout = pangocairo::functions::create_layout(cr);
    let font = ui_font(s, "keystrokes.size", true);
    let text = keys.join("  ");
    let (tw, th) = (width(&layout, &font, &text), layout.pixel_size().1 as f64);
    let (w, h) = ((tw + 32.0).min(area.w), th + 20.0);
    let place = s.text("keystrokes.place");
    let x = if place.ends_with("left") { area.x + 16.0 } else if place.ends_with("right") { area.x + area.w - w - 16.0 } else { area.x + (area.w - w) / 2.0 };
    let y = if place.starts_with("top") { area.y + 16.0 } else { area.y + area.h - h - 16.0 };
    if s.flag("keystrokes.background") {
        rgb(cr, s.color("colors.popup_bg"));
        cr.rectangle(x, y, w, h);
        let _ = cr.fill();
        rgb(cr, s.color("colors.box"));
        cr.set_line_width(1.0);
        cr.rectangle(x + 0.5, y + 0.5, w - 1.0, h - 1.0);
        let _ = cr.stroke();
    }
    // The newest keys are on the right: a long run is cut on its left.
    let _ = cr.save();
    cr.rectangle(x + 1.0, y, w - 2.0, h);
    cr.clip();
    label(cr, &layout, &font, &text, s.color(&format!("colors.{}", s.text("keystrokes.color"))), x + w - 16.0 - tw, (y, h));
    let _ = cr.restore();
}

/// The vertical layout's title bar (design/001): a dot (focus colour when focused, the
/// modified colour when unsaved), the file name, "N of M" and ×. Returns the ×'s rect.
pub fn title_bar(cr: &Context, s: &Settings, r: Rect, name: &str, place: &str, modified: bool, focused: bool) -> Rect {
    rgb(cr, s.color("colors.bar"));
    cr.rectangle(r.x, r.y, r.w, r.h);
    let _ = cr.fill();
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x, r.y + r.h - 1.0, r.w, 1.0);
    let _ = cr.fill();
    let layout = pangocairo::functions::create_layout(cr);
    let font = ui_font(s, "tiles.name_tag_size", false);
    let band = (r.y, r.h);
    let dot = if modified { "colors.modified" } else if focused { "colors.focus" } else { "colors.name_tag" };
    rgb(cr, s.color(dot));
    cr.arc(r.x + 22.0, r.y + r.h / 2.0, 4.5, 0.0, 2.0 * PI);
    let _ = cr.fill();
    let text = if name.is_empty() { "Untitled" } else { name };
    label(cr, &layout, &font, text, s.color(if focused { "colors.fg" } else { "colors.name_tag" }), r.x + 38.0, band);
    let close = Rect { x: r.x + r.w - r.h, y: r.y, w: r.h, h: r.h };
    label(cr, &layout, &font, "×", s.color("colors.name_tag"), close.x + (close.w - width(&layout, &font, "×")) / 2.0, band);
    let pw = width(&layout, &font, place);
    label(cr, &layout, &font, place, s.color("colors.name_tag"), close.x - 8.0 - pw, band);
    close
}

const ART: [&str; 6] = [
    "██╗   ██╗██╗   ██╗██╗███╗   ███╗",
    "██║   ██║██║   ██║██║████╗ ████║",
    "██║   ██║██║   ██║██║██╔████╔██║",
    "╚██╗ ██╔╝╚██╗ ██╔╝██║██║╚██╔╝██║",
    " ╚████╔╝  ╚████╔╝ ██║██║ ╚═╝ ██║",
    "  ╚═══╝    ╚═══╝  ╚═╝╚═╝     ╚═╝",
];

/// Design 004 §11: slanted stripes, the VVIM art with a hard shadow, "versatile vim"
/// with a block cursor, and one hint line; scaled down to fit small tiles.
/// Quotes the welcome shows in turn: (words, who).
const QUOTES: &[(&str, &str)] = &[
    ("He who has a why to live can bear almost any how.", "Friedrich Nietzsche"),
    ("One must still have chaos in oneself to give birth to a dancing star.", "Friedrich Nietzsche"),
    ("That which does not kill us makes us stronger.", "Friedrich Nietzsche"),
    ("We suffer more often in imagination than in reality.", "Seneca"),
    ("It is not that we have a short time to live, but that we waste a lot of it.", "Seneca"),
    ("The impediment to action advances action. What stands in the way becomes the way.", "Marcus Aurelius"),
    ("Waste no more time arguing what a good man should be. Be one.", "Marcus Aurelius"),
    ("The unexamined life is not worth living.", "Socrates"),
    ("No man ever steps in the same river twice.", "Heraclitus"),
    ("Well begun is half done.", "Aristotle"),
    ("Nothing in life is to be feared, it is only to be understood.", "Marie Curie"),
    ("The best way to predict the future is to invent it.", "Alan Kay"),
    ("Simple things should be simple, complex things should be possible.", "Alan Kay"),
    ("Programs must be written for people to read, and only incidentally for machines to execute.", "Harold Abelson"),
    ("Premature optimization is the root of all evil.", "Donald Knuth"),
    ("Talk is cheap. Show me the code.", "Linus Torvalds"),
];

/// The quote showing now: the clock picks it, so every tile and redraw agree.
pub fn quote(s: &Settings) -> Option<(&'static str, &'static str)> {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    s.flag("welcome.quotes").then(|| QUOTES[(secs / s.num("welcome.quote_seconds").max(1.0) as u64) as usize % QUOTES.len()])
}

pub fn welcome(cr: &Context, s: &Settings, r: Rect, cursor_on: bool) {
    let layout = pangocairo::functions::create_layout(cr);
    let art_font = pango::FontDescription::from_string(&format!("{} 34px", s.text("code.font")));
    layout.set_font_description(Some(&art_font));
    layout.set_text(&ART.join("\n"));
    // Rows touch, as `line-height: 1` in the design.
    layout.set_line_spacing(0.86);
    let (aw, ah) = layout.pixel_size();
    let (aw, ah) = (aw as f64, ah as f64);
    let stripes = 90.0;
    let text_h = 26.0 * 2.0 + 44.0;
    let k = ((r.w * 0.9) / (aw + stripes)).min((r.h * 0.9) / (ah + text_h)).min(1.0);
    if k < 0.25 {
        return;
    }
    let (total_w, total_h) = ((aw + stripes) * k, (ah + text_h) * k);
    let (x0, y0) = (r.x + (r.w - total_w) / 2.0, r.y + (r.h - total_h) / 2.0);
    let _ = cr.save();
    cr.translate(x0, y0);
    cr.scale(k, k);
    let shear = |cr: &Context| cr.transform(gtk4::cairo::Matrix::new(1.0, 0.0, -(14.0f64.to_radians().tan()), 1.0, 0.0, 0.0));
    let _ = cr.save();
    cr.translate(0.0, ah / 2.0 - 45.0);
    shear(cr);
    let colours = ["colors.stripe_1", "colors.stripe_2", "colors.stripe_3", "colors.stripe_4", "colors.stripe_5"].map(|k| s.color(k));
    for (i, (w, c)) in [78.0, 58.0, 78.0, 44.0, 66.0].into_iter().zip(colours).enumerate() {
        rgb(cr, c);
        cr.rectangle(stripes - 12.0 - w, i as f64 * 18.0, w, 11.0);
        let _ = cr.fill();
    }
    let _ = cr.restore();
    let _ = cr.save();
    cr.translate(stripes + 20.0, 0.0);
    shear(cr);
    rgb(cr, s.color("colors.welcome_shadow"));
    cr.move_to(5.0, 5.0);
    pangocairo::functions::show_layout(cr, &layout);
    rgb(cr, s.color("colors.welcome_art"));
    cr.move_to(0.0, 0.0);
    pangocairo::functions::show_layout(cr, &layout);
    let _ = cr.restore();
    let mut italic = pango::FontDescription::from_string(&format!("{} 18px", s.text("code.font")));
    italic.set_style(pango::Style::Italic);
    let mid = (aw + stripes) / 2.0;
    let y = ah + 26.0;
    let quoted = quote(s);
    let line = match quoted {
        Some((words, who)) => {
            italic.set_absolute_size(15.0 * pango::SCALE as f64);
            format!("“{words}” — {who}")
        }
        None => "versatile vim".to_string(),
    };
    // A quote wider than the tile wraps onto more lines, centred; the hint moves down.
    let sw = width(&layout, &italic, &line).min(r.w / k - 32.0);
    layout.set_width((sw * pango::SCALE as f64) as i32);
    layout.set_wrap(pango::WrapMode::Word);
    layout.set_alignment(pango::Alignment::Center);
    layout.set_line_spacing(0.0);
    layout.set_font_description(Some(&italic));
    layout.set_text(&line);
    let th = layout.pixel_size().1 as f64;
    rgb(cr, s.color("colors.welcome_text"));
    cr.move_to(mid - sw / 2.0, y + ((26.0 - th) / 2.0).max(0.0));
    pangocairo::functions::show_layout(cr, &layout);
    layout.set_width(-1);
    layout.set_alignment(pango::Alignment::Left);
    let extra = (th - 26.0).max(0.0);
    if cursor_on && quoted.is_none() {
        rgb(cr, s.color("colors.welcome_text"));
        cr.rectangle(mid + sw / 2.0 + 6.0, y + 3.0, 10.0, 20.0);
        let _ = cr.fill();
    }
    let hint_font = pango::FontDescription::from_string(&format!("{} 15px", s.text("ui.font")));
    let hint = s.text("welcome.hint");
    let hw = width(&layout, &hint_font, hint);
    label(cr, &layout, &hint_font, hint, s.color("colors.welcome_hint"), mid - hw / 2.0, (y + 44.0 + extra, 26.0));
    let _ = cr.restore();
}

/// Neovim's ruler words: `All`, `Top`, `Bot` or the percentage through the file.
pub fn scroll_word(top: u64, bottom: u64, lines: u64) -> String {
    let shown = bottom.saturating_sub(top);
    match (top == 0, bottom >= lines) {
        (true, true) => "All".into(),
        (true, false) => "Top".into(),
        (false, true) => "Bot".into(),
        _ => format!("{}%", top * 100 / lines.saturating_sub(shown).max(1)),
    }
}

/// The clickable part under `(x, y)`.
pub fn hit_at(hits: &[(Rect, Hit)], x: f64, y: f64) -> Option<Hit> {
    hits.iter().rev().find(|(r, _)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|(_, h)| *h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visualizer_cells_mirror_from_the_middle() {
        assert_eq!((0..5).map(|i| mirrored(i, 5)).collect::<Vec<_>>(), [2, 1, 0, 1, 2]);
        assert_eq!((0..4).map(|i| mirrored(i, 4)).collect::<Vec<_>>(), [1, 0, 0, 1]);
    }

    #[test]
    fn ruler_words_follow_neovim() {
        assert_eq!(scroll_word(0, 10, 10), "All");
        assert_eq!(scroll_word(0, 10, 100), "Top");
        assert_eq!(scroll_word(90, 100, 100), "Bot");
        assert_eq!(scroll_word(45, 55, 100), "50%");
    }

    #[test]
    fn every_mode_has_a_colour_setting() {
        let s = Settings::default();
        for mode in ["normal", "insert", "visual", "select", "cmdline_normal", "replace", "terminal"] {
            s.color(mode_label(mode).1);
        }
    }

    #[test]
    fn the_top_bar_reports_what_is_clickable_in_order() {
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::Rgb24, 1200, 40).unwrap();
        let cr = Context::new(&surface).unwrap();
        let names = ["code".to_string(), "data".to_string()];
        let hits = topbar(&cr, &Settings::default(), &TopBar { workspaces: &names, current: 1, clock: "09:20".into(), tree_open: true, address: None }, 1200.0);
        let kinds: Vec<Hit> = hits.iter().map(|h| h.1).collect();
        assert_eq!(kinds, [Hit::TreeToggle, Hit::Workspace(0), Hit::Workspace(1), Hit::NewWorkspace, Hit::Palette, Hit::Settings]);
        let (r, _) = hits[2];
        assert_eq!(hit_at(&hits, r.x + 5.0, 10.0), Some(Hit::Workspace(1)));
        assert_eq!(hit_at(&hits, 1199.0, 39.0), None, "below the buttons");
    }
}
