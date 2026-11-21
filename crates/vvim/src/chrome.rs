// SPDX-License-Identifier: GPL-3.0-or-later
//! What VVIM draws around Neovim (design 004): the top bar, the statusline, tile name
//! tags and the welcome. Every colour and part comes from a setting.

use crate::render::{back, rgb};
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
    /// A workspace: its number - 1 (the click runs `workspace_<number>`).
    Workspace(usize),
    /// A workspace row's × (shown while hovered): closes that workspace (its number - 1).
    CloseWorkspace(usize),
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
    /// A heading in the vrex sidebar's notebook outline: go to that row (0-based) in that grid's window.
    Outline(u64, u64),
    /// A vrex notebook toolbar action on that grid's notebook (`run_all`, `kernel`…).
    Notebook(u64, &'static str),
    /// A vrex pane button: the action (`vsplit`, `split`, `pop_out`, `maximize`, `close`) on that tile (its grid).
    Pane(u64, &'static str),
    /// The vrex sidebar's search button: the file picker.
    Files,
    /// The × at the end of a notice in a pane's message row: clears it.
    Dismiss,
    /// The contents panel of the PDF or document in that Neovim window.
    Contents(i64, crate::contents::Hit),
    /// The action link before that ×: runs the notice's action (`App::notice_link`).
    NoticeLink,
    /// A window button in the top bar (`topbar.window_controls`): `minimize`, `maximize` or `close`.
    Window(&'static str),
    Tree(crate::tree::Hit),
    Debug(crate::debug::Hit),
    Web(crate::browser::Hit),
}

/// The interface font at the size setting `size` (see `Settings::ui_px`).
fn ui_font(s: &Settings, size: &str, bold: bool) -> pango::FontDescription {
    frame(s, s.ui_px(size), bold)
}

/// The interface font at `px`. vrex's emphasis is Semibold: Bold reads heavy in a proportional face.
pub fn frame(s: &Settings, px: f64, bold: bool) -> pango::FontDescription {
    let mut f = pango::FontDescription::from_string(&format!("{} {px}px", s.ui_family()));
    if bold {
        f.set_weight(if vrex(s) { pango::Weight::Semibold } else { pango::Weight::Bold });
    }
    f
}

/// Draws `text` vertically centred in the band `y..y+h`; returns its width.
pub(crate) fn label(cr: &Context, layout: &pango::Layout, font: &pango::FontDescription, text: &str, colour: u32, x: f64, (y, h): (f64, f64)) -> f64 {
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
    /// Number and name, by number.
    pub workspaces: &'a [(usize, String)],
    /// The current workspace's number.
    pub current: usize,
    pub clock: String,
    pub tree_open: bool,
    /// Browser mode's search bar.
    pub address: Option<Address<'a>>,
    /// The window's buttons, in the desktop's order (empty: the desktop's title bar has them).
    pub controls: &'a [&'static str],
    pub maximized: bool,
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
    cr.rectangle(0.0, 0.0, w, h);
    back(cr, s.color("colors.bar"));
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
    for (n, name) in bar.workspaces {
        let text = format!("{n} {name}");
        let active = *n == bar.current;
        let tw = width(&layout, if active { &bold } else { &font }, &text);
        let seg = tw + 24.0 + if active { 2.0 * SLANT } else { 0.0 };
        if active {
            segment(cr, (x, 0.0, seg, h), true, true, s.color("colors.workspace_active"));
            label(cr, &layout, &bold, &text, s.color("colors.on_fill"), x + SLANT + 12.0, (0.0, h));
        } else {
            label(cr, &layout, &font, &text, s.color("colors.workspace"), x + 12.0, (0.0, h));
        }
        hits.push((Rect { x, y: 0.0, w: seg, h }, Hit::Workspace(n.saturating_sub(1))));
        x += seg;
    }
    let plus = label(cr, &layout, &bold, "+", s.color("colors.add"), x + 12.0, (0.0, h));
    hits.push((Rect { x, y: 0.0, w: plus + 24.0, h }, Hit::NewWorkspace));
    x += plus + 24.0 + 12.0;

    let mut right = w;
    let bw = (h * 1.5).round();
    for &name in bar.controls.iter().rev() {
        right -= bw;
        let b = Rect { x: right, y: 0.0, w: bw, h };
        let shape = match name {
            "maximize" if bar.maximized => "window_restore",
            "maximize" => "window",
            other => other,
        };
        if !bar_codicon(cr, shape, b, 14.0, s.color("colors.bar_text")) {
            icon(cr, shape, b, s.color("colors.bar_text"));
        }
        hits.push((b, Hit::Window(name)));
    }
    if s.flag("topbar.tools") {
        let button = 28.0_f64.max(16.0 * k + 12.0);
        let block = 2.0 * button + SLANT + 12.0;
        right -= block;
        segment(cr, (right, 0.0, block, h), true, false, s.color("colors.tools"));
        let ink = s.color("colors.on_fill");
        let palette = Rect { x: right + SLANT + 4.0, y: (h - button) / 2.0, w: button, h: button };
        let gear = Rect { x: palette.x + button, ..palette };
        scaled(cr, k, centre(palette), || {
            if !bar_codicon(cr, "palette", palette, 16.0, ink) {
                palette_icon(cr, palette, ink);
            }
        });
        scaled(cr, k, centre(gear), || {
            if !bar_codicon(cr, "settings", gear, 16.0, ink) {
                gear_icon(cr, gear, ink);
            }
        });
        hits.push((palette, Hit::Palette));
        hits.push((gear, Hit::Settings));
    }
    if s.flag("topbar.clock") {
        let cw = width(&layout, &font, &bar.clock);
        right -= cw + 16.0;
        label(cr, &layout, &font, &bar.clock, s.color("colors.clock"), right, (0.0, h));
    }
    if let Some(a) = &bar.address {
        hits.extend(address(cr, s, &layout, &font, a, (x, right - 16.0), (0.0, h)));
    }
    hits
}

/// The window buttons GTK's `gtk-decoration-layout` (the desktop's own, e.g. Ubuntu's
/// `appmenu:minimize,maximize,close`) lists, in Windows' order at the top bar's right end.
/// shortcut: a layout with its buttons on the left (elementary, macOS-like) still gets them on the right; mirror if asked.
pub fn window_buttons(layout: &str) -> Vec<&'static str> {
    let listed = |name: &str| layout.split([':', ',']).any(|n| n.trim() == name);
    let mut out: Vec<&'static str> = ["minimize", "maximize", "close"].into_iter().filter(|n| listed(n)).collect();
    if !out.contains(&"close") {
        out.push("close");
    }
    out
}

/// Back, forward, reload and the address or search, from `x0` to `x1`.
/// Back, forward, reload and the address field in the band `(y, h)`. vrex (design 002
/// §11.4): the field is a `bg-block` with a teal `❯`, and `private` is rose text.
fn address(cr: &Context, s: &Settings, layout: &pango::Layout, font: &pango::FontDescription, a: &Address, (x0, x1): (f64, f64), (y, h): (f64, f64)) -> Vec<(Rect, Hit)> {
    use crate::browser::Hit as Web;
    let vrex = vrex(s);
    let mut hits = Vec::new();
    let mut x = x0;
    for (name, hit) in [("back", Web::Back), ("forward", Web::Forward), ("reload", Web::Reload)] {
        let b = Rect { x, y, w: 28.0, h };
        icon(cr, name, b, s.color("colors.bar_text"));
        hits.push((b, Hit::Web(hit)));
        x += 28.0;
    }
    let mut field = Rect { x: x + 6.0, y: y + 5.0, w: x1 - x - 6.0, h: h - 10.0 };
    if field.w < 60.0 {
        return hits;
    }
    if a.private {
        let tw = width(layout, font, "private") + 16.0;
        field.w -= tw + 6.0;
        if !vrex {
            rgb(cr, s.color("colors.select"));
            cr.rectangle(field.x + field.w + 6.0, field.y, tw, field.h);
            let _ = cr.fill();
        }
        let ink = s.color(if vrex { "colors.mode_visual" } else { "colors.fg" });
        label(cr, layout, font, "private", ink, field.x + field.w + 14.0, (field.y, field.h));
    }
    if vrex {
        rgb(cr, s.color("colors.project"));
        rounded(cr, field, 4.0);
        let _ = cr.fill();
        if a.editing {
            rgb(cr, s.color("colors.mode_terminal"));
            cr.set_line_width(1.0);
            rounded(cr, Rect { x: field.x + 0.5, y: field.y + 0.5, w: field.w - 1.0, h: field.h - 1.0 }, 4.0);
            let _ = cr.stroke();
        }
        let pw = label(cr, layout, font, "❯", s.color("colors.mode_terminal"), field.x + 10.0, (field.y, field.h)) + 10.0;
        field.x += pw;
        field.w -= pw;
    } else {
        rgb(cr, s.color("colors.bg"));
        cr.rectangle(field.x, field.y, field.w, field.h);
        let _ = cr.fill();
    }
    if a.editing && !vrex {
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
    if bar_codicon(cr, "section:tree", Rect { x, y: cy - 7.0, w: 14.0, h: 14.0 }, 14.0, ink) {
        return;
    }
    rgb(cr, ink);
    cr.rectangle(x, cy - 6.0, 6.0, 4.0);
    cr.rectangle(x + 8.0, cy - 2.0, 6.0, 4.0);
    cr.rectangle(x + 8.0, cy + 4.0, 6.0, 4.0);
    let _ = cr.fill();
    cr.set_line_width(1.6);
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

/// A page's icon in 16 px at `at`, by its kind (`settings`, `files`, `run`…): its Codicon, else
/// the drawn gear (settings) or magnifier.
pub fn page_icon(cr: &Context, at: Rect, kind: &str, ink: u32) {
    if codicon(cr, kind, at, at.w, ink) {
        return;
    }
    // Text drawn before leaves its point behind: the icon would join it with a line.
    cr.new_path();
    if kind == "settings" || kind == "setup" {
        scaled(cr, 0.75, centre(at), || gear_icon(cr, at, ink));
        return;
    }
    rgb(cr, ink);
    cr.set_line_width(1.6);
    cr.new_path();
    cr.arc(at.x + 7.0, at.y + 7.0, 4.5, 0.0, 2.0 * PI);
    cr.move_to(at.x + 10.5, at.y + 10.5);
    cr.line_to(at.x + 14.0, at.y + 14.0);
    let _ = cr.stroke();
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
    let mut bars = Vec::new();
    if let Some((levels, alpha)) = levels.filter(|(l, _)| !l.is_empty()) {
        for i in 0..cells {
            let band = mirrored(i, cells);
            let bh = levels.get(band).copied().unwrap_or(0.0).clamp(0.0, 1.0) * alpha * wave;
            // Quiet noise would leave 1 px slivers that read as stray lines.
            if bh < 2.0 {
                continue;
            }
            bars.push((i as f64 * cw, y - bh, (cw - 1.0).max(1.0), bh));
            cr.rectangle(i as f64 * cw, y - bh, (cw - 1.0).max(1.0), bh);
        }
    }
    let rgba = |c: u32, a: f64| cr.set_source_rgba(((c >> 16) & 0xff) as f64 / 255.0, ((c >> 8) & 0xff) as f64 / 255.0, (c & 0xff) as f64 / 255.0, a);
    rgba(s.color("colors.bg"), if background { 0.65 } else { 1.0 });
    let _ = cr.fill();
    cr.set_fill_rule(gtk4::cairo::FillRule::Winding);
    // The plain bar is near-black in bbs: a wash of the accent keeps the bars visible over it.
    rgba(s.color("colors.focus"), 0.45);
    for (bx, by, bw, bh) in bars {
        cr.rectangle(bx, by, bw, bh);
    }
    let _ = cr.fill();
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
        "files" => ("FILES", "colors.mode_picker"),
        "folder" => ("FOLDER", "colors.mode_picker"),
        "keys" => ("KEYS", "colors.mode_picker"),
        "run" => ("RUN", "colors.mode_picker"),
        "tests" => ("TESTS", "colors.mode_picker"),
        "variables" => ("VARIABLES", "colors.mode_picker"),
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
    cr.rectangle(0.0, y - wave, w, h + wave);
    back(cr, s.color("colors.bar"));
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
    // `counts`: coloured marks after the text, inside the segment (the branch's git changes).
    let chained = |cr: &Context, icon: fn(&Context, f64, f64, u32), text: &str, counts: &[(String, u32)], fill: u32, x: &mut f64| {
        let tw = width(&layout, &font, text) + counts.iter().map(|(c, _)| 6.0 + width(&layout, &font, c)).sum::<f64>();
        let iw = 14.0 * k + 4.0;
        let seg = tw + 2.0 * pad + 2.0 * SLANT + iw;
        segment(cr, (*x, y - wave, seg, h + wave), true, true, fill);
        let at = (*x + SLANT + pad, y + h / 2.0);
        scaled(cr, k, at, || icon(cr, at.0, at.1, s.color("colors.bar_text")));
        let mut cx = *x + SLANT + pad + iw;
        cx += label(cr, &layout, &font, text, s.color("colors.bar_text"), cx, (y, h));
        for (c, colour) in counts {
            cx += 6.0 + label(cr, &layout, &font, c, *colour, cx + 6.0, (y, h));
        }
        *x += seg - SLANT;
    };
    // Design 006: the branch carries its changes (`main +1 ~2`); only non-zero counts show.
    let branch = st.branch.filter(|b| s.flag("statusline.branch") && !b.is_empty());
    let changes: Vec<(String, u32)> = match st.git.filter(|_| s.flag("statusline.git")) {
        Some((added, changed, removed)) => [(added, "+", "colors.added"), (changed, "~", "colors.warning"), (removed, "-", "colors.error")]
            .into_iter()
            .filter(|(n, _, _)| *n > 0)
            // 0.4 toward the text: on the branch's fill the raw red measured 3.75:1; mixed, 5.0:1 (kanagawa-dragon) and 5.6:1 (bbs).
            .map(|(n, sign, colour)| (format!("{sign}{n}"), if branch.is_some() { crate::themes::mix(s.color(colour), s.color("colors.fg"), 0.4) } else { s.color(colour) }))
            .collect(),
        None => Vec::new(),
    };
    if let Some(branch) = branch {
        chained(cr, branch_icon, branch, &changes, s.color("colors.branch"), &mut x);
    }
    if s.flag("statusline.project") && !st.project.is_empty() {
        chained(cr, folder_icon, st.project, &[], s.color("colors.project"), &mut x);
    }
    // Design 006: with the winbar naming the file, the command line starts after the last slant.
    if st.file.is_empty() {
        x += SLANT - 2.0 * pad;
    } else {
        x += SLANT + pad;
        x += label(cr, &layout, &font, &st.file, s.color("colors.bar_text"), x, (y, h));
        if st.modified {
            x += 8.0 + label(cr, &layout, &font, "[+]", s.color("colors.modified"), x + 8.0, (y, h));
        }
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
    // Design 006: only counts with something to report; a clean file shows none. Without a
    // branch segment the git changes stay here.
    let mut gap = pad;
    if branch.is_none() {
        for (c, colour) in changes.iter().rev() {
            put(c, *colour, gap);
            gap = 6.0;
        }
    }
    if s.flag("statusline.diagnostics") {
        gap = pad;
        for (n, sign, colour) in [(st.warnings, "⚠", "colors.warning"), (st.errors, "✗", "colors.error")] {
            if n > 0 {
                put(&format!("{sign} {n}"), s.color(colour), gap);
                gap = 8.0;
            }
        }
    }
    (x + 2.0 * pad, right - 2.0 * pad, python)
}

fn branch_icon(cr: &Context, x: f64, cy: f64, ink: u32) {
    if bar_codicon(cr, "branch", Rect { x, y: cy - 7.0, w: 12.0, h: 14.0 }, 13.0, ink) {
        return;
    }
    rgb(cr, ink);
    cr.set_line_width(1.6);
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
    if bar_codicon(cr, "folder", Rect { x, y: cy - 7.0, w: 12.0, h: 14.0 }, 13.0, ink) {
        return;
    }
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
    cr.rectangle(r.x, r.y, r.w, r.h);
    back(cr, s.color("colors.bar"));
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x, r.y + r.h - 1.0, r.w, 1.0);
    let _ = cr.fill();
    let layout = pangocairo::functions::create_layout(cr);
    let font = ui_font(s, "tiles.name_tag_size", false);
    let band = (r.y, r.h);
    // Design 006, a Neovim winbar: the focus is a square and bold, not a colour alone.
    if focused {
        rgb(cr, s.color("colors.focus"));
        cr.rectangle(r.x + 12.0, r.y + r.h / 2.0 - 3.0, 6.0, 6.0);
        let _ = cr.fill();
    }
    let text = if name.is_empty() { "[no name]" } else { name };
    let mut x = r.x + 26.0;
    x += label(cr, &layout, &ui_font(s, "tiles.name_tag_size", focused), text, s.color(if focused { "colors.fg" } else { "colors.name_tag" }), x, band);
    if modified {
        x += 8.0 + label(cr, &layout, &ui_font(s, "tiles.name_tag_size", true), "[+]", s.color("colors.modified"), x + 8.0, band);
    }
    let close = Rect { x: r.x + r.w - r.h, y: r.y, w: r.h, h: r.h };
    label(cr, &layout, &font, "×", s.color("colors.name_tag"), close.x + (close.w - width(&layout, &font, "×")) / 2.0, band);
    if !place.is_empty() {
        let _ = cr.save();
        cr.rectangle(x, r.y, (close.x - 8.0 - x).max(0.0), r.h);
        cr.clip();
        label(cr, &layout, &font, place, s.color("colors.name_tag"), x + 10.0, band);
        let _ = cr.restore();
    }
    close
}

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

/// Design 006: the VVIM wordmark with the quote centred under it, the block centred in the tile;
/// scaled down to fit small tiles. `exposures` (the logo's picture and the background's, both cut
/// to the window): the letters show the first with the second screen-blended over it, brightened
/// (the double exposure); without them the letters take `colors.welcome_art`.
pub fn welcome(cr: &Context, s: &Settings, r: Rect, cursor_on: bool, exposures: Option<(&gtk4::cairo::ImageSurface, &gtk4::cairo::ImageSurface)>) {
    let logo = s.flag("welcome.logo");
    let (mark, ink) = wordmark(cr, s);
    let (aw, ah) = if logo { (ink.width() as f64, ink.height() as f64) } else { (0.0, 0.0) };
    let gap = if logo { 34.0 } else { 0.0 };
    let quoted = quote(s);
    let line = match quoted {
        Some((words, who)) => format!("“{words}” — {who}"),
        None => "versatile vim".to_string(),
    };
    let mut italic = pango::FontDescription::from_string(&format!("{} 18px", s.text("code.font")));
    italic.set_style(pango::Style::Italic);
    let layout = pangocairo::functions::create_layout(cr);
    let qw = width(&layout, &italic, &line);
    let bw = if logo { aw } else { qw.min(r.w * 0.9) };
    let k = ((r.w * 0.9) / bw.max(1.0)).min((r.h * 0.9) / (ah + gap + 26.0)).min(1.0);
    if k < 0.25 {
        return;
    }
    // A quote wider than the tile wraps onto more lines, each centred.
    let sw = qw.min(r.w / k - 32.0).max(1.0);
    layout.set_width((sw * pango::SCALE as f64) as i32);
    layout.set_wrap(pango::WrapMode::Word);
    layout.set_alignment(pango::Alignment::Center);
    layout.set_text(&line);
    let qh = layout.pixel_size().1 as f64;
    let window = cr.matrix();
    let _ = cr.save();
    cr.translate(r.x + r.w / 2.0, r.y + (r.h - (ah + gap + qh) * k) / 2.0);
    cr.scale(k, k);
    if logo {
        cr.move_to(-aw / 2.0 - ink.x() as f64, -ink.y() as f64);
        pangocairo::functions::layout_path(cr, &mark);
        match exposures {
            Some((base, over)) => {
                let _ = cr.save();
                cr.clip();
                // The pictures are cut to the window: paint them where the window is.
                cr.set_matrix(window);
                let _ = cr.set_source_surface(base, 0.0, 0.0);
                let _ = cr.paint();
                // Design 006: the streaks screened over at 90 %, then lifted (brightness 1.6).
                let _ = cr.set_source_surface(over, 0.0, 0.0);
                cr.set_operator(gtk4::cairo::Operator::Screen);
                let _ = cr.paint_with_alpha(0.9);
                cr.set_operator(gtk4::cairo::Operator::Add);
                let _ = cr.paint_with_alpha(0.6);
                let _ = cr.restore();
            }
            None => {
                rgb(cr, s.color("colors.welcome_art"));
                let _ = cr.fill();
            }
        }
    }
    rgb(cr, s.color("colors.welcome_text"));
    cr.move_to(-sw / 2.0, ah + gap);
    pangocairo::functions::show_layout(cr, &layout);
    if cursor_on && quoted.is_none() {
        cr.rectangle(sw / 2.0 + 6.0, ah + gap + 3.0, 10.0, 20.0);
        let _ = cr.fill();
    }
    let _ = cr.restore();
}

/// The wordmark at the welcome's full size (250 px type) and its ink box: the
/// capitals' own edges, so it lines up with the quote and centres without the font's spacing.
fn wordmark(cr: &Context, s: &Settings) -> (pango::Layout, pango::Rectangle) {
    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::from_string(s.text("welcome.font"));
    font.set_weight(pango::Weight::Heavy);
    font.set_absolute_size(250.0 * pango::SCALE as f64);
    layout.set_font_description(Some(&font));
    layout.set_text("VVIM");
    let ink = layout.pixel_extents().0;
    (layout, ink)
}

/// The wordmark fitted in `r`, centred, in `colors.welcome_art`: the setup's first step.
pub fn logo(cr: &Context, s: &Settings, r: Rect) {
    let (mark, ink) = wordmark(cr, s);
    let (w, h) = (ink.width().max(1) as f64, ink.height().max(1) as f64);
    let k = (r.w / w).min(r.h / h).min(1.0);
    // No room: scale 0 would break the frame's drawing.
    if k <= 0.0 {
        return;
    }
    let _ = cr.save();
    cr.translate(r.x + (r.w - w * k) / 2.0, r.y + (r.h - h * k) / 2.0);
    cr.scale(k, k);
    rgb(cr, s.color("colors.welcome_art"));
    cr.move_to(-ink.x() as f64, -ink.y() as f64);
    pangocairo::functions::show_layout(cr, &mark);
    let _ = cr.restore();
}

/// The `vrex` rice (design 002) is chosen.
/// Zen keeps the old bare look in both rices.
pub fn vrex(s: &Settings) -> bool {
    s.text("rice") == "vrex" && !s.flag("zen")
}

/// vrex with `rice.popups` = vrex: popups drawn as design 003.
pub fn popups003(s: &Settings) -> bool {
    vrex(s) && s.text("rice.popups") == "vrex"
}

/// The code font at `px`: design 002 sets everything inside a pane in it.
fn mono(s: &Settings, px: f64, bold: bool) -> pango::FontDescription {
    let mut f = pango::FontDescription::from_string(&format!("{} {px}px", s.text("code.font")));
    if bold {
        f.set_weight(pango::Weight::Bold);
    }
    f
}

/// A rounded rectangle path.
pub fn rounded(cr: &Context, r: Rect, radius: f64) {
    let style = CORNERS.get();
    if style == "square" {
        cr.rectangle(r.x, r.y, r.w, r.h);
        return;
    }
    if style == "macos" {
        return smooth(cr, r, radius);
    }
    let k = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(r.x + r.w - k, r.y + k, k, -PI / 2.0, 0.0);
    cr.arc(r.x + r.w - k, r.y + r.h - k, k, 0.0, PI / 2.0);
    cr.arc(r.x + k, r.y + r.h - k, k, PI / 2.0, PI);
    cr.arc(r.x + k, r.y + k, k, PI, 1.5 * PI);
    cr.close_path();
}

/// A soft drop shadow under `r` (vrex's floating boxes): stacked translucent outlines
/// growing outward, since cairo has no blur. Drawn before the box.
pub fn soft_shadow(cr: &Context, r: Rect, radius: f64) {
    const LAYERS: usize = 10;
    for i in (1..=LAYERS).rev() {
        let g = i as f64 * 2.0;
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.028);
        rounded(cr, Rect { x: r.x - g, y: r.y - g + 6.0, w: r.w + 2.0 * g, h: r.h + 2.0 * g }, radius + g);
        let _ = cr.fill();
    }
}

/// The path of a box (a selected row, a button, a menu) in `rice.corners`' style, so every
/// focus fill matches the panes: square in the default rice, round in vrex, smooth with macOS.
pub fn shape(cr: &Context, r: Rect, radius: f64) {
    match CORNERS.get() {
        "macos" => rounded(cr, r, radius.min(r.h / 2.0)),
        "rice" if VREX.get() => rounded(cr, r, radius.min(r.h / 2.0)),
        _ => cr.rectangle(r.x, r.y, r.w, r.h),
    }
}

/// A selected row's highlight in `colour`, shaped as `shape`; no side bar (design 006).
pub fn select_fill(cr: &Context, r: Rect, radius: f64, colour: u32) {
    rgb(cr, colour);
    shape(cr, r, radius);
    let _ = cr.fill();
}

thread_local! {
    /// `rice.corners`, set by `apply_settings`: every rounded shape is drawn through `rounded`.
    pub static CORNERS: std::cell::Cell<&'static str> = const { std::cell::Cell::new("rice") };
    /// Whether the rice is vrex, set by `apply_settings`: the settings page lists the rice's own settings.
    pub static VREX: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// macOS-style continuous corners: a superellipse (|x|⁴ + |y|⁴ = 1) quarter per corner,
/// starting 1.5 × `radius` from the corner, so the curve eases out of the edge with no
/// visible join (a circular arc's curvature jumps there).
fn smooth(cr: &Context, r: Rect, radius: f64) {
    let e = (1.5 * radius).min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    const STEPS: usize = 12;
    // Each corner: its curve's centre and the signs pointing out of the shape.
    let corners = [(r.x + r.w - e, r.y + e, 1.0, -1.0), (r.x + r.w - e, r.y + r.h - e, 1.0, 1.0), (r.x + e, r.y + r.h - e, -1.0, 1.0), (r.x + e, r.y + e, -1.0, -1.0)];
    cr.new_sub_path();
    for (i, (cx, cy, sx, sy)) in corners.into_iter().enumerate() {
        for step in 0..=STEPS {
            // Clockwise: top-right runs from the top edge down to the right edge, and so on.
            let mut t = step as f64 / STEPS as f64 * PI / 2.0;
            if i % 2 == 0 {
                t = PI / 2.0 - t;
            }
            let (c, s) = (t.cos(), t.sin());
            let (x, y) = (cx + sx * e * c.abs().sqrt(), cy + sy * e * s.abs().sqrt());
            cr.line_to(x, y);
        }
    }
    cr.close_path();
}

fn footer_px(s: &Settings) -> f64 {
    s.ui_px("statusline.font_size").max(9.0)
}

/// The pane footer's height: one line (mode and file left, git and diagnostics right).
pub fn footer_h(s: &Settings) -> f64 {
    (footer_px(s) * 1.7 + 12.0).round()
}

const WORKSPACE_ROW: f64 = 32.0;

/// The vrex sidebar's middle (the tree or the browser's tabs), below the wordmark and
/// `workspaces` workspace rows and above the theme / settings / clock row.
pub fn sidebar_middle(r: Rect, workspaces: usize) -> Rect {
    let top = 30.0 + 20.0 + 24.0 + workspaces as f64 * WORKSPACE_ROW + 20.0;
    Rect { x: r.x, y: r.y + top, w: r.w, h: (r.h - top - 44.0).max(0.0) }
}

/// Design 002 §13: workspace badge fills, in order.
const BADGES: [&str; 7] = ["colors.workspace_active", "colors.mode_terminal", "colors.add", "colors.stripe_5", "colors.tools", "colors.mode_command", "colors.bar_text"];

/// Design 002 §5: the wordmark with search and `+`, the workspaces (number badge, name,
/// pane count), and at the bottom theme, settings and the clock. The middle is the
/// caller's (`sidebar_middle`). Returns the clickable parts.
/// `settings_open` fills the settings button (design 002 §5.4).
/// `workspaces`: number, name and pane count, by number; `current` is a number.
/// What the vrex sidebar shows: workspaces (number, name, panes), the current one's
/// number, the clock, whether settings is open, and the pointer (rows' ×).
pub struct SideBar<'a> {
    pub workspaces: &'a [(usize, String, usize)],
    pub current: usize,
    pub clock: &'a str,
    pub settings_open: bool,
    /// The themes tray is open: its button is filled, as the gear is for settings.
    pub themes_open: bool,
    pub hover: Option<(f64, f64)>,
}

pub fn sidebar(cr: &Context, s: &Settings, r: Rect, bar: &SideBar) -> Vec<(Rect, Hit)> {
    let SideBar { workspaces, current, clock, settings_open, themes_open, hover } = *bar;
    let mut hits = Vec::new();
    cr.rectangle(r.x, r.y, r.w, r.h);
    back(cr, s.color("colors.window"));
    let layout = pangocairo::functions::create_layout(cr);
    let (muted, fg2, fg) = (s.color("colors.name_tag"), s.color("colors.bar_text"), s.color("colors.fg"));
    let mut mark = mono(s, 15.0, true);
    mark.set_style(pango::Style::Italic);
    if s.flag("topbar.wordmark") {
        label(cr, &layout, &mark, "VVIM", s.color("colors.wordmark"), r.x + 10.0, (r.y, 30.0));
    }
    let plus = Rect { x: r.x + r.w - 32.0, y: r.y + 1.0, w: 28.0, h: 28.0 };
    let search = Rect { x: plus.x - 32.0, ..plus };
    if !codicon(cr, "add", plus, 16.0, s.color("colors.add")) {
        let big = mono(s, 18.0, false);
        label(cr, &layout, &big, "+", s.color("colors.add"), plus.x + (28.0 - width(&layout, &big, "+")) / 2.0, (plus.y, plus.h));
    }
    if !codicon(cr, "search", search, 16.0, muted) {
        rgb(cr, muted);
        cr.set_line_width(1.6);
        // A label leaves its point behind: an arc would join it with a line.
        cr.new_path();
        cr.arc(search.x + 13.0, search.y + 13.0, 5.5, 0.0, 2.0 * PI);
        cr.move_to(search.x + 17.0, search.y + 17.0);
        cr.line_to(search.x + 21.0, search.y + 21.0);
        let _ = cr.stroke();
    }
    hits.push((search, Hit::Files));
    hits.push((plus, Hit::NewWorkspace));

    let mut y = r.y + 50.0;
    crate::popup::caps(cr, s, &layout, "workspaces", r.x + 10.0, (y, 24.0));
    y += 24.0;
    let radius = s.num("rice.radius");
    let small = mono(s, 11.0, false);
    for (number, name, panes) in workspaces {
        let (number, i) = (*number, number.saturating_sub(1));
        let row = Rect { x: r.x, y, w: r.w, h: WORKSPACE_ROW - 2.0 };
        let active = number == current;
        if active {
            rgb(cr, s.color("colors.select"));
            rounded(cr, row, radius);
            let _ = cr.fill();
        }
        let badge = Rect { x: r.x + 10.0, y: row.y + (row.h - 18.0) / 2.0, w: 18.0, h: 18.0 };
        rgb(cr, s.color(BADGES[i % BADGES.len()]));
        rounded(cr, badge, 4.0);
        let _ = cr.fill();
        let n = number.to_string();
        let bold = mono(s, 11.0, true);
        label(cr, &layout, &bold, &n, s.color("colors.on_fill"), badge.x + (18.0 - width(&layout, &bold, &n)) / 2.0, (badge.y, 18.0));
        let hovered = hover.is_some_and(|(x, y)| x >= row.x && x < row.x + row.w && y >= row.y && y < row.y + row.h);
        let close = Rect { x: row.x + row.w - 31.0, y: row.y + (row.h - 24.0) / 2.0, w: 24.0, h: 24.0 };
        // With its unit: a bare "2" after the name said nothing.
        let count = match *panes {
            _ if !s.flag("tree.workspace_tiles") => String::new(),
            1 => "1 tile".to_string(),
            n => format!("{n} tiles"),
        };
        let cw = width(&layout, &small, &count);
        if hovered {
            icon(cr, "close", close, muted);
        } else {
            label(cr, &layout, &small, &count, muted, row.x + row.w - 12.0 - cw, (row.y, row.h));
        }
        let _ = cr.save();
        cr.rectangle(badge.x + 26.0, row.y, (row.w - 26.0 - 24.0 - cw.max(30.0)).max(0.0), row.h);
        cr.clip();
        label(cr, &layout, &ui_font(s, "tree.font_size", active), name, if active { fg } else { fg2 }, badge.x + 28.0, (row.y, row.h));
        let _ = cr.restore();
        hits.push((row, Hit::Workspace(i)));
        if hovered {
            hits.push((close, Hit::CloseWorkspace(i)));
        }
        y += WORKSPACE_ROW;
    }

    let bottom = Rect { x: r.x + 6.0, y: r.y + r.h - 36.0, w: 30.0, h: 30.0 };
    let gear = Rect { x: bottom.x + 36.0, ..bottom };
    cr.new_path();
    if themes_open {
        rgb(cr, s.color("colors.tools"));
        rounded(cr, bottom, 4.0);
        let _ = cr.fill();
    }
    let ink = if themes_open { s.color("colors.on_fill") } else { fg2 };
    if !codicon(cr, "palette", bottom, 16.0, ink) {
        palette_icon(cr, bottom, ink);
    }
    if settings_open {
        rgb(cr, s.color("colors.tools"));
        rounded(cr, gear, 4.0);
        let _ = cr.fill();
    }
    let ink = if settings_open { s.color("colors.on_fill") } else { fg2 };
    if !codicon(cr, "settings", gear, 16.0, ink) {
        gear_icon(cr, gear, ink);
    }
    hits.push((bottom, Hit::Palette));
    hits.push((gear, Hit::Settings));
    let cw = width(&layout, &frame(s, 12.0, false), clock);
    label(cr, &layout, &frame(s, 12.0, false), clock, muted, r.x + r.w - 10.0 - cw, (bottom.y, bottom.h));
    hits
}

/// Design 002 §5.3: a notebook's Markdown headings under `outline · N cells`; a click goes there.
pub fn sidebar_outline(cr: &Context, s: &Settings, r: Rect, grid: u64, cells: u64, outline: &[(u64, String)]) -> Vec<(Rect, Hit)> {
    let mut hits = Vec::new();
    cr.rectangle(r.x, r.y, r.w, r.h);
    back(cr, s.color("colors.window"));
    let layout = pangocairo::functions::create_layout(cr);
    crate::popup::caps(cr, s, &layout, &format!("outline · {cells} cells"), r.x + 10.0, (r.y, 24.0));
    let row_h = s.num("tree.row_height");
    let font = frame(s, s.ui_px("tree.font_size") - 1.0, false);
    let mut y = r.y + 30.0;
    for (row, heading) in outline {
        if y + row_h > r.y + r.h {
            break;
        }
        let _ = cr.save();
        cr.rectangle(r.x, y, r.w - 8.0, row_h);
        cr.clip();
        label(cr, &layout, &font, heading, s.color("colors.bar_text"), r.x + 16.0, (y, row_h));
        let _ = cr.restore();
        hits.push((Rect { x: r.x, y, w: r.w, h: row_h }, Hit::Outline(grid, *row)));
        y += row_h;
    }
    hits
}

/// Design 002 §12.1: a notebook's toolbar row: run all, interrupt, restart, clear outputs,
/// `+ code`, `+ markdown`, and the kernel on the right (its dot Moss idle, Sand busy, red off).
pub fn toolbar(cr: &Context, s: &Settings, r: Rect, grid: u64, kernel: &str, state: &str) -> Vec<(Rect, Hit)> {
    let mut hits = Vec::new();
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x, r.y + r.h - 1.0, r.w, 1.0);
    let _ = cr.fill();
    let layout = pangocairo::functions::create_layout(cr);
    let font = frame(s, 12.5, false);
    let band = (r.y, r.h - 1.0);
    let fg2 = s.color("colors.bar_text");
    let dot = match state {
        "idle" => s.color("colors.added"),
        "busy" | "starting" => s.color("colors.warning"),
        _ => s.color("colors.error"),
    };
    // The kernel first, from the right, so the actions know their room.
    let kw = width(&layout, &font, &format!("● {kernel} ⌄"));
    let kx = r.x + r.w - 14.0 - kw;
    let dw = label(cr, &layout, &font, "● ", dot, kx, band);
    label(cr, &layout, &font, &format!("{kernel} ⌄"), fg2, kx + dw, band);
    hits.push((Rect { x: kx - 6.0, y: r.y, w: kw + 12.0, h: r.h }, Hit::Notebook(grid, "kernel")));
    let mut x = r.x + 10.0;
    for (i, (text, action)) in [("▶ run all", "run_all"), ("■ interrupt", "interrupt"), ("↻ restart", "restart"), ("clear outputs", "clear"), ("+ code", "code"), ("+ markdown", "markdown")].into_iter().enumerate() {
        let w = width(&layout, &font, text) + 14.0;
        if x + w > kx - 8.0 {
            break;
        }
        if i == 4 {
            rgb(cr, s.color("colors.gap"));
            cr.rectangle(x + 2.0, r.y + 9.0, 1.0, r.h - 18.0);
            let _ = cr.fill();
            x += 8.0;
        }
        label(cr, &layout, &font, text, if i == 0 { s.color("colors.focus") } else { fg2 }, x + 7.0, band);
        hits.push((Rect { x, y: r.y, w, h: r.h }, Hit::Notebook(grid, action)));
        x += w;
    }
    hits
}

/// What a vrex pane card shows around Neovim's text.
pub struct Pane<'a> {
    pub title: &'a str,
    /// After the title in muted: the folder, the terminal's directory.
    pub context: &'a str,
    /// Browser mode: the header holds the address field instead of a title and buttons.
    pub address: Option<&'a Address<'a>>,
    /// The file (for its icon); none for a terminal or an empty pane.
    pub file: Option<&'a std::path::Path>,
    pub terminal: bool,
    pub focused: bool,
    pub status: &'a Status<'a>,
    /// Muted text before the buttons (settings: VVIM's version).
    pub aside: &'a str,
    /// A popup's tile: its kind (`settings`, `files`, `run`…), for its icon instead of a file's.
    pub page: Option<&'a str>,
    /// The welcome: no header or footer, only the message row when it shows.
    pub bare: bool,
    /// The `❯` row shows (a command or search being typed, or a message): drawn over the
    /// pane's bottom in `bg`, so the text above doesn't move.
    pub row: bool,
    /// The row holds a notice (not a command being typed): ⚠ instead of ❯ (design 003).
    pub warn: bool,
    pub bg: u32,
    /// The header's buttons show (an agent instance shows them only under the pointer).
    pub buttons: bool,
    /// A PDF, Markdown file or notebook: the header leads with the contents button (Alt+Shift+O).
    pub contents: bool,
}

/// The pane buttons (design 002 §7.1), drawn from its 24-unit icons.
const PANE_ACTIONS: [&str; 6] = ["vsplit", "split", "pop_out", "minimize", "maximize", "close"];

/// Design 003's icon set: the Codicons font (`codicon`, CC BY 4.0), installed with the package.
/// The code point for each of VVIM's icon names; None keeps the drawn icon.
fn codicon_point(name: &str) -> Option<char> {
    let point = match name {
        "vsplit" => 0xEB56,
        "split" => 0xEB57,
        "pop_out" => 0xEAE4,
        "minimize" => 0xEABA,
        "maximize" => 0xEB4C,
        "preview" => 0xEB2F,
        "contents" => 0xEB86,
        "window" => 0xEAB9,
        "window_restore" => 0xEABB,
        "close" => 0xEA76,
        "back" => 0xEA9B,
        "forward" => 0xEA9C,
        "reload" => 0xEB37,
        "new_file" => 0xEA7F,
        "new_folder" => 0xEA80,
        "collapse" => 0xEAC5,
        "trash" => 0xEA81,
        "copy" => 0xEBCC,
        "terminal" => 0xEA85,
        "rename" => 0xEA73,
        "move" => 0xEA9C,
        "open" => 0xEAF7,
        "duplicate" => 0xEAF0,
        "external" => 0xEB14,
        "search" | "files" => 0xEA6D,
        "add" => 0xEA60,
        "folder" => 0xEA83,
        "file" => 0xEA7B,
        "settings" | "setup" => 0xEB51,
        "palette" => 0xEB5C,
        "keys" => 0xEA65,
        "run" => 0xEB2C,
        "tests" => 0xEA79,
        "variables" => 0xEA88,
        "browser" => 0xEB01,
        "pass" => 0xEAB2,
        "fail" => 0xEA76,
        "skip" => 0xEABD,
        "warning" => 0xEA6C,
        "branch" => 0xEA68,
        "chevron_down" => 0xEAB4,
        "chevron_right" => 0xEAB6,
        "section:appearance" => 0xEB2A,
        "section:bars" => 0xEBEB,
        "section:motion" => 0xEC10,
        "section:theme editor" => 0xEB5C,
        "section:editor" => 0xEAE9,
        "section:layout" => 0xEB56,
        "section:tree" => 0xEB86,
        "section:sidebar / tree" => 0xEB86,
        "section:keybinds" => 0xEA65,
        "section:plugins" => 0xEB2D,
        "section:share" => 0xEC25,
        "section:warnings" => 0xEA6C,
        "section:debug" => 0xEAAF,
        "section:nvim view" => 0xEA70,
        "section:nvim editing" => 0xEA73,
        "section:nvim files" => 0xEA7B,
        "section:nvim search" => 0xEA6D,
        "section:nvim other" => 0xEB51,
        "section:nvim keymaps" => 0xEA65,
        "section:look" => 0xEB2A,
        "section:parts" => 0xEBEB,
        "section:general" => 0xEB51,
        "section:search" => 0xEA6D,
        "section:privacy" => 0xEB11,
        "section:permissions" => 0xEB11,
        "section:scripts" => 0xEAE9,
        "section:memory" => 0xEB2D,
        _ => return None,
    };
    char::from_u32(point)
}

thread_local! {
    static CODICONS: std::cell::OnceCell<bool> = const { std::cell::OnceCell::new() };
    static NERD_FAMILY: std::cell::OnceCell<Option<&'static str>> = const { std::cell::OnceCell::new() };
    /// The Nerd Font every icon is drawn in (`icons` = nerd, with one installed); `None`: VVIM's own.
    pub static NERD: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// An installed Nerd Font's family, looked up once (a full-width one before Mono and Propo).
pub fn nerd_family() -> Option<&'static str> {
    NERD_FAMILY.with(|f| {
        *f.get_or_init(|| {
            use pangocairo::prelude::{FontFamilyExt, FontMapExt};
            let mut names: Vec<String> = pangocairo::FontMap::default().list_families().iter().map(|f| f.name().to_string()).filter(|n| n.contains("Nerd Font")).collect();
            names.sort_by_key(|n| (n.contains("Mono") || n.contains("Propo"), n.clone()));
            names.into_iter().next().map(|n| &*Box::leak(n.into_boxed_str()))
        })
    })
}

/// The `icons` setting: nerd uses an installed Nerd Font, else VVIM's own icons.
pub fn set_icons(mode: &str) {
    NERD.set(if mode == "nerd" { nerd_family() } else { None });
}

/// Nerd Font glyphs (Font Awesome and Material Design sets) for VVIM's main symbols.
fn nerd_point(name: &str) -> Option<char> {
    let point = match name {
        "folder" => 0xF07B,
        "open" => 0xF07C,
        "file" => 0xF15B,
        "settings" | "setup" | "section:general" => 0xF013,
        "palette" | "section:theme editor" => 0xF03D8,
        "branch" => 0xE725,
        "section:tree" | "section:sidebar / tree" => 0xF0645,
        "search" => 0xF002,
        "add" => 0xF067,
        "close" => 0xF00D,
        "window" | "maximize" => 0xF05AF,
        "minimize" => 0xF05B0,
        "window_restore" => 0xF05B2,
        "chevron_right" => 0xF054,
        "chevron_down" => 0xF078,
        _ => return None,
    };
    char::from_u32(point)
}

/// nvim-web-devicons' glyph and colour for a file type; `None` for the rest.
pub fn devicon(ext: &str) -> Option<(char, u32)> {
    let (point, colour) = match ext {
        "py" | "pyi" => (0xE606, 0xFFBC03),
        "ipynb" => (0xE80F, 0xF57D01),
        "rs" => (0xE7A8, 0xDEA584),
        "lua" => (0xE620, 0x51A0CF),
        "md" | "markdown" => (0xE609, 0xDDDDDD),
        "js" | "mjs" | "cjs" => (0xE74E, 0xCBCB41),
        "ts" | "tsx" => (0xE628, 0x519ABA),
        "json" => (0xE60B, 0xCBCB41),
        "html" => (0xE736, 0xE44D26),
        "css" => (0xE749, 0x42A5F5),
        "c" | "h" => (0xE61E, 0x599EFF),
        "cpp" | "cc" | "hpp" => (0xE61D, 0x519ABA),
        "go" => (0xE627, 0x519ABA),
        "java" => (0xE738, 0xCC3E44),
        "sh" | "bash" | "zsh" => (0xF489, 0x89E051),
        "toml" => (0xE6B2, 0x9C4221),
        "yml" | "yaml" => (0xE6A8, 0x6D8086),
        "vim" => (0xE62B, 0x019833),
        "pdf" => (0xF1C1, 0xB30B00),
        "csv" | "tsv" => (0xF1C3, 0x89E051),
        "txt" => (0xF0219, 0x89E051),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "ico" => (0xF1C5, 0xA074C4),
        _ => return None,
    };
    char::from_u32(point).map(|c| (c, colour))
}

/// A file tree icon in the Nerd Font, when the `icons` setting draws them: folders in the
/// theme's folder colour, files in their devicon colour. `false`: VVIM's own icon draws.
pub fn nerd_file_icon(cr: &Context, s: &Settings, ext: &str, dir: bool, open: bool, r: Rect) -> bool {
    let Some(family) = NERD.get() else { return false };
    let (ch, ink) = if dir {
        (if open { '\u{F07C}' } else { '\u{F07B}' }, s.color("colors.icon_folder"))
    } else {
        devicon(ext).unwrap_or(('\u{F15B}', s.color("colors.icon_file")))
    };
    glyph(cr, family, ch, r, r.h, ink)
}

/// Whether the `codicon` font is installed (the package puts it in /usr/share/fonts).
fn codicons() -> bool {
    CODICONS.with(|c| {
        *c.get_or_init(|| {
            use pangocairo::prelude::{FontFamilyExt, FontMapExt};
            pangocairo::FontMap::default().list_families().iter().any(|f| f.name() == "codicon")
        })
    })
}

/// Draws the Codicon `name` centred in `r`, `px` tall. False when the font or the icon is missing,
/// so the caller draws its own (a build run from the source tree has no font installed).
/// vrex only; the default rice's bars draw theirs with `bar_codicon`, its popups keep drawn ones.
pub fn codicon(cr: &Context, name: &str, r: Rect, px: f64, ink: u32) -> bool {
    if NERD.get().is_some() {
        return bar_codicon(cr, name, r, px, ink);
    }
    VREX.get() && bar_codicon(cr, name, r, px, ink)
}

/// A Codicon in either rice: the default rice's bars draw the same set as vrex (user,
/// 2026-11-21: one icon family). `false` without the font: the caller draws its own lines.
fn bar_codicon(cr: &Context, name: &str, r: Rect, px: f64, ink: u32) -> bool {
    if let Some(family) = NERD.get() {
        // Nerd Fonts carry the Codicons at their own points: every name has a glyph.
        return nerd_point(name).or_else(|| codicon_point(name)).is_some_and(|ch| glyph(cr, family, ch, r, px, ink));
    }
    codicon_point(name).filter(|_| codicons()).is_some_and(|ch| glyph(cr, "codicon", ch, r, px, ink))
}

/// Draws `ch` from font `family`, `px` tall, centred on its ink in `r`.
fn glyph(cr: &Context, family: &str, ch: char, r: Rect, px: f64, ink: u32) -> bool {
    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::from_string(family);
    font.set_absolute_size(px * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    layout.set_text(&ch.to_string());
    let (_, ink_rect) = layout.pixel_extents();
    cr.new_path();
    rgb(cr, ink);
    cr.move_to(r.x + (r.w - f64::from(ink_rect.width())) / 2.0 - f64::from(ink_rect.x()), r.y + (r.h - f64::from(ink_rect.height())) / 2.0 - f64::from(ink_rect.y()));
    pangocairo::functions::show_layout(cr, &layout);
    cr.new_path();
    true
}

/// VVIM's line icons (design 002 §7.1): 1.6 px strokes on a 24-unit grid, drawn 14 px
/// wide in the middle of `r`. Pane buttons, the browser's back / forward / reload and the
/// tree's buttons.
pub fn icon(cr: &Context, name: &str, r: Rect, ink: u32) {
    if codicon(cr, name, r, 16.0, ink) {
        return;
    }
    let _ = cr.save();
    cr.new_path();
    cr.translate(r.x + (r.w - 14.0) / 2.0, r.y + (r.h - 14.0) / 2.0);
    cr.scale(14.0 / 24.0, 14.0 / 24.0);
    rgb(cr, ink);
    cr.set_line_width(1.6 * 24.0 / 14.0 * 0.6);
    cr.set_line_cap(gtk4::cairo::LineCap::Round);
    cr.set_line_join(gtk4::cairo::LineJoin::Round);
    let line = |cr: &Context, pts: &[(f64, f64)]| {
        cr.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            cr.line_to(p.0, p.1);
        }
    };
    let plus = |cr: &Context, cx: f64, cy: f64| {
        line(cr, &[(cx, cy - 3.0), (cx, cy + 3.0)]);
        line(cr, &[(cx - 3.0, cy), (cx + 3.0, cy)]);
    };
    match name {
        "vsplit" | "split" => {
            cr.rectangle(3.5, 4.5, 17.0, 15.0);
            if name == "vsplit" { line(cr, &[(12.0, 4.5), (12.0, 19.5)]) } else { line(cr, &[(3.5, 12.0), (20.5, 12.0)]) }
        }
        "pop_out" => {
            cr.rectangle(3.5, 8.5, 12.0, 12.0);
            line(cr, &[(8.5, 8.5), (8.5, 3.5), (20.5, 3.5), (20.5, 15.5), (15.5, 15.5)]);
        }
        "minimize" => line(cr, &[(6.0, 17.0), (18.0, 17.0)]),
        "preview" => {
            // An eye.
            cr.move_to(2.5, 12.0);
            cr.curve_to(6.0, 5.5, 18.0, 5.5, 21.5, 12.0);
            cr.curve_to(18.0, 18.5, 6.0, 18.5, 2.5, 12.0);
            cr.close_path();
            cr.new_sub_path();
            cr.arc(12.0, 12.0, 3.0, 0.0, 2.0 * PI);
        }
        "contents" => {
            // A list of headings, the second level indented.
            line(cr, &[(4.0, 6.0), (20.0, 6.0)]);
            line(cr, &[(8.0, 12.0), (20.0, 12.0)]);
            line(cr, &[(8.0, 18.0), (20.0, 18.0)]);
        }
        "maximize" => {
            line(cr, &[(14.0, 4.0), (20.0, 4.0), (20.0, 10.0)]);
            line(cr, &[(10.0, 20.0), (4.0, 20.0), (4.0, 14.0)]);
            line(cr, &[(20.0, 4.0), (4.0, 20.0)]);
        }
        // The window's own maximize / restore: squares, as desktops draw them ("maximize" zooms a pane).
        "window" => cr.rectangle(5.5, 5.5, 13.0, 13.0),
        "window_restore" => {
            cr.rectangle(4.5, 8.5, 11.0, 11.0);
            line(cr, &[(8.5, 8.5), (8.5, 4.5), (19.5, 4.5), (19.5, 15.5), (15.5, 15.5)]);
        }
        "back" => {
            line(cr, &[(19.0, 12.0), (5.0, 12.0)]);
            line(cr, &[(11.0, 6.0), (5.0, 12.0), (11.0, 18.0)]);
        }
        "forward" => {
            line(cr, &[(5.0, 12.0), (19.0, 12.0)]);
            line(cr, &[(13.0, 6.0), (19.0, 12.0), (13.0, 18.0)]);
        }
        "reload" => {
            // A circle open at the top right, its arrow at the open end.
            cr.arc(12.0, 12.0, 7.5, -PI / 2.0 + 0.9, 1.5 * PI);
            line(cr, &[(9.5, 1.8), (12.5, 4.5), (9.5, 7.2)]);
        }
        "new_file" => {
            line(cr, &[(6.0, 3.0), (14.0, 3.0), (18.0, 7.0), (18.0, 21.0), (6.0, 21.0), (6.0, 3.0)]);
            plus(cr, 12.0, 13.5);
        }
        "new_folder" => {
            line(cr, &[(3.0, 5.5), (9.0, 5.5), (11.0, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0), (3.0, 5.5)]);
            plus(cr, 12.0, 13.5);
        }
        "collapse" => {
            line(cr, &[(7.0, 4.0), (12.0, 9.0), (17.0, 4.0)]);
            line(cr, &[(7.0, 20.0), (12.0, 15.0), (17.0, 20.0)]);
        }
        // Design 003's menu icons, on the same grid and stroke.
        "trash" => {
            line(cr, &[(4.5, 7.0), (19.5, 7.0)]);
            line(cr, &[(9.5, 7.0), (9.5, 4.5), (14.5, 4.5), (14.5, 7.0)]);
            line(cr, &[(6.5, 7.0), (7.5, 19.5), (16.5, 19.5), (17.5, 7.0)]);
        }
        "copy" => {
            cr.rectangle(8.5, 8.5, 11.0, 11.0);
            line(cr, &[(15.5, 8.5), (15.5, 4.5), (4.5, 4.5), (4.5, 15.5), (8.5, 15.5)]);
        }
        "terminal" => {
            cr.rectangle(3.5, 4.5, 17.0, 15.0);
            line(cr, &[(7.5, 9.5), (10.5, 12.0), (7.5, 14.5)]);
            line(cr, &[(12.5, 15.0), (16.5, 15.0)]);
        }
        "rename" => {
            line(cr, &[(4.5, 19.5), (5.5, 15.0), (15.5, 5.0), (19.0, 8.5), (9.0, 18.5), (4.5, 19.5)]);
        }
        "move" => {
            line(cr, &[(4.5, 12.0), (19.5, 12.0)]);
            line(cr, &[(15.5, 8.0), (19.5, 12.0), (15.5, 16.0)]);
        }
        _ => {
            line(cr, &[(6.5, 6.5), (17.5, 17.5)]);
            line(cr, &[(17.5, 6.5), (6.5, 17.5)]);
        }
    }
    let _ = cr.stroke();
    let _ = cr.restore();
}

/// Design 002 §7: a pane card's header (icon, title, context, buttons), its message row
/// (`❯`, `row_h` tall) and footer (mode, file; branch, git, diagnostics), inside `r` (already
/// clipped to the card). `grid` is the tile's, for the buttons. Returns the buttons and the message
/// row's free part (where the focused pane shows the command line).
pub fn pane(cr: &Context, s: &Settings, r: Rect, (header, row_h): (f64, f64), grid: u64, p: &Pane) -> (Vec<(Rect, Hit)>, Option<Rect>) {
    let mut hits = Vec::new();
    let layout = pangocairo::functions::create_layout(cr);
    let (line, muted, fg2) = (s.color("colors.gap"), s.color("colors.name_tag"), s.color("colors.bar_text"));
    let (mode, mode_key) = match mode_label(p.status.mode) {
        // Design 002 §7.7: BROWSER is teal.
        ("BROWSER", _) => ("BROWSER", "colors.mode_picker"),
        m => m,
    };
    let accent = if p.focused { s.color(mode_key) } else { fg2 };
    let rule = |cr: &Context, y: f64| {
        rgb(cr, line);
        cr.rectangle(r.x, y, r.w, 1.0);
        let _ = cr.fill();
    };

    let mut bottom = r.y + r.h;
    if p.bare {
        return (hits, message_row(cr, s, &layout, r, &mut bottom, row_h, p));
    }
    rule(cr, r.y + header - 1.0);
    let band = (r.y, header - 1.0);
    let mut x = r.x + 14.0;
    if let Some(a) = p.address {
        hits.extend(address(cr, s, &layout, &ui_font(s, "tiles.name_tag_size", false), a, (r.x + 8.0, r.x + r.w - 12.0), band));
    }
    match p.file {
        _ if p.address.is_some() => {}
        _ if let Some(kind) = p.page => {
            let at = Rect { x, y: r.y + (header - 16.0) / 2.0, w: 16.0, h: 16.0 };
            page_icon(cr, at, kind, accent);
            x += 22.0;
        }
        Some(file) => {
            crate::tree::icon(cr, s, file, false, false, x, r.y + header / 2.0);
            x += 22.0;
        }
        None if p.terminal => x += label(cr, &layout, &mono(s, 12.0, false), ">_", muted, x, band) + 8.0,
        None => {}
    }
    // A Markdown or HTML file's pane leads its buttons with the preview (Alt+R).
    let previewable = s.flag("rice.preview_button") && p.address.is_none() && p.file.and_then(|f| f.to_str()).and_then(crate::preview::kind_of).is_some();
    let contents = (p.contents && s.flag("rice.contents_button")).then_some("contents");
    let actions: Vec<&str> = contents.into_iter().chain(previewable.then_some("preview")).chain(PANE_ACTIONS.iter().copied().filter(|_| s.flag("rice.pane_actions"))).collect();
    let buttons = if p.buttons { actions.len() as f64 * 28.0 + 8.0 } else { 8.0 };
    // The aside gives way to the title in a narrow pane.
    let aside_w = if p.aside.is_empty() { 0.0 } else { width(&layout, &mono(s, 12.0, false), p.aside) + 16.0 };
    let aside_w = if r.w - buttons - aside_w > 260.0 { aside_w } else { 0.0 };
    let _ = cr.save();
    cr.rectangle(r.x, r.y, if p.address.is_some() { 0.0 } else { (r.w - buttons - aside_w).max(0.0) }, header);
    cr.clip();
    let title = if p.title.is_empty() { "untitled" } else { p.title };
    x += label(cr, &layout, &ui_font(s, "tiles.name_tag_size", p.focused), title, accent, x, band);
    if p.status.modified {
        x += 6.0 + label(cr, &layout, &mono(s, 12.0, false), "[+]", s.color("colors.modified"), x + 6.0, band);
    }
    if !p.context.is_empty() {
        label(cr, &layout, &ui_font(s, "tiles.name_tag_size", false), &format!("· {}", p.context), muted, x + 8.0, band);
    }
    let _ = cr.restore();
    if aside_w > 0.0 {
        label(cr, &layout, &mono(s, 12.0, false), p.aside, muted, r.x + r.w - buttons - aside_w + 8.0, band);
    }
    if p.address.is_none() && p.buttons {
        for (i, action) in actions.iter().enumerate() {
            let b = Rect { x: r.x + r.w - 8.0 - (actions.len() - i) as f64 * 28.0, y: r.y + (header - 26.0) / 2.0, w: 26.0, h: 26.0 };
            icon(cr, action, b, muted);
            hits.push((b, Hit::Pane(grid, action)));
        }
    }

    if s.flag("rice.footer") {
        let fh = footer_h(s);
        bottom -= fh;
        rule(cr, bottom);
        let px = footer_px(s);
        let font = frame(s, px, false);
        let band = (bottom + 1.0, fh - 1.0);
        // The right side first, so the path knows its room.
        let mut right: Vec<(String, u32, f64)> = Vec::new();
        if let Some(branch) = p.status.branch.filter(|b| !b.is_empty() && s.flag("statusline.branch")) {
            right.push((format!("⎇ {branch}"), muted, 8.0));
            if let Some((added, changed, removed)) = p.status.git.filter(|_| s.flag("statusline.git")) {
                for (n, sign, key) in [(added, "+", "colors.added"), (changed, "~", "colors.warning"), (removed, "-", "colors.error")] {
                    if n > 0 {
                        right.push((format!("{sign}{n}"), s.color(key), 6.0));
                    }
                }
            }
            right.push(("·".into(), muted, 8.0));
        }
        if s.flag("statusline.diagnostics") {
            right.push((format!("×{}", p.status.errors), s.color("colors.error"), 8.0));
            right.push((format!("▲{}", p.status.warnings), s.color("colors.warning"), 0.0));
        }
        let right_w: f64 = right.iter().map(|(t, _, gap)| width(&layout, &font, t) + gap).sum();
        // A narrow pane keeps the file and drops the right side.
        let right_w = if r.w - right_w > 220.0 { right_w } else { 0.0 };
        let mut x = r.x + 16.0;
        if s.flag("editor.vim_keys") {
            // Design 003: the mode is a small filled pill, letter-spaced.
            let small = mono(s, (px * 0.8).round(), true);
            let attrs = pango::AttrList::new();
            attrs.insert(pango::AttrInt::new_letter_spacing(pango::SCALE));
            layout.set_attributes(Some(&attrs));
            let mw = width(&layout, &small, mode);
            let pill = Rect { x, y: band.0 + (band.1 - 18.0) / 2.0, w: mw + 14.0, h: 18.0 };
            // The settings page's mode is the primary green here (design 003), not its mauve tag.
            let key = if mode_key == "colors.tools" { "colors.focus" } else { mode_key };
            rgb(cr, if p.focused { s.color(key) } else { s.color("colors.select") });
            rounded(cr, pill, 3.0);
            let _ = cr.fill();
            label(cr, &layout, &small, mode, if p.focused { s.color("colors.on_fill") } else { fg2 }, pill.x + 7.0, (pill.y, pill.h));
            layout.set_attributes(None);
            x += pill.w + 12.0;
        }
        let tail = if p.status.modified { 40.0 } else { 0.0 };
        let room = (r.x + r.w - 32.0 - right_w - tail - x).max(0.0);
        // Long paths lose their start, so the file name stays.
        layout.set_width((room * pango::SCALE as f64) as i32);
        layout.set_ellipsize(pango::EllipsizeMode::Start);
        x += label(cr, &layout, &font, &p.status.file, fg2, x, band);
        layout.set_width(-1);
        layout.set_ellipsize(pango::EllipsizeMode::None);
        if p.status.modified {
            label(cr, &layout, &font, "[+]", s.color("colors.modified"), x + 8.0, band);
        }
        if right_w > 0.0 {
            let mut x = r.x + r.w - 16.0 - right_w;
            for (text, colour, gap) in &right {
                x += label(cr, &layout, &font, text, *colour, x, band) + gap;
            }
        }
    }
    let slot = message_row(cr, s, &layout, r, &mut bottom, row_h, p);
    (hits, slot)
}

/// The `❯` row above `bottom` (when it shows), over what is there; its free part.
fn message_row(cr: &Context, s: &Settings, layout: &pango::Layout, r: Rect, bottom: &mut f64, row_h: f64, p: &Pane) -> Option<Rect> {
    if !s.flag("rice.message_row") || !p.row {
        return None;
    }
    *bottom -= row_h;
    cr.rectangle(r.x, *bottom, r.w, row_h);
    back(cr, p.bg);
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x, *bottom, r.w, 1.0);
    let _ = cr.fill();
    let font = mono(s, s.num("code.size"), false);
    let (mark, colour) = if p.warn { ("⚠", s.color("colors.warning")) } else { ("❯", s.color("colors.bar_text")) };
    let w = label(cr, layout, &font, mark, colour, r.x + 16.0, (*bottom + 1.0, row_h - 1.0));
    let at = r.x + 16.0 + w + 10.0;
    Some(Rect { x: at, y: *bottom + 1.0, w: (r.x + r.w - 16.0 - at).max(0.0), h: row_h - 1.0 })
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

/// Every scrollbar's thumb in `track`: `size` is the part shown (0–1), `pos` how far it is
/// scrolled (0 start … 1 end); a track wider than tall runs sideways. At least 24 px long.
pub fn thumb(track: Rect, pos: f64, size: f64) -> Rect {
    let across = track.w > track.h;
    let long = if across { track.w } else { track.h };
    let len = (long * size).clamp(24.0_f64.min(long), long);
    let at = (long - len) * pos.clamp(0.0, 1.0);
    if across { Rect { x: track.x + at, w: len, ..track } } else { Rect { y: track.y + at, h: len, ..track } }
}

/// Every scrollbar, in both rices, as the PDF view's: a faint track in the selection colour
/// (`colors.select`) and the thumb in the focus colour (`colors.focus`).
pub fn scrollbar(cr: &Context, (select, focus): (u32, u32), track: Rect, pos: f64, size: f64) {
    if size >= 1.0 || track.w <= 0.0 || track.h <= 0.0 {
        return;
    }
    cr.set_source_rgba(((select >> 16) & 0xff) as f64 / 255.0, ((select >> 8) & 0xff) as f64 / 255.0, (select & 0xff) as f64 / 255.0, 0.25);
    cr.rectangle(track.x, track.y, track.w, track.h);
    let _ = cr.fill();
    let t = thumb(track, pos, size);
    rgb(cr, focus);
    cr.rectangle(t.x, t.y, t.w, t.h);
    let _ = cr.fill();
}

/// The two colours `scrollbar` takes.
pub fn scrollbar_colors(s: &Settings) -> (u32, u32) {
    (s.color("colors.select"), s.color("colors.focus"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_follow_the_setting_and_file_types_get_devicons() {
        set_icons("vvim");
        assert_eq!(NERD.get(), None, "vvim: VVIM's own icons");
        set_icons("nerd");
        assert_eq!(NERD.get(), nerd_family(), "nerd: the installed Nerd Font, or none");
        assert_eq!(devicon("py").map(|(c, _)| c), Some('\u{E606}'));
        assert!(devicon("rs").is_some() && devicon("weird").is_none());
        assert!(nerd_point("folder").is_some() && nerd_point("pop_out").is_none(), "others fall back to the Codicon points");
        set_icons("vvim");
    }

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
    fn smooth_corners_fill_their_rect() {
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 200, 200).unwrap();
        let cr = Context::new(&surface).unwrap();
        // A radius too big for the rect is clamped to half its short side.
        for radius in [0.0, 8.0, 40.0] {
            cr.new_path();
            smooth(&cr, Rect { x: 10.0, y: 20.0, w: 100.0, h: 50.0 }, radius);
            let (x1, y1, x2, y2) = cr.fill_extents().unwrap();
            assert!((x1 - 10.0).abs() < 1e-6 && (y1 - 20.0).abs() < 1e-6 && (x2 - 110.0).abs() < 1e-6 && (y2 - 70.0).abs() < 1e-6, "{radius}: {x1} {y1} {x2} {y2}");
            assert!(!cr.in_fill(10.5, 20.5).unwrap() || radius == 0.0, "{radius}: corner cut");
            assert!(cr.in_fill(60.0, 45.0).unwrap());
        }
    }

    #[test]
    fn every_mode_has_a_colour_setting() {
        let s = Settings::default();
        for mode in ["normal", "insert", "visual", "select", "cmdline_normal", "replace", "terminal"] {
            s.color(mode_label(mode).1);
        }
    }

    /// With the pictures the wordmark's letters show them; without, the theme's colour.
    #[test]
    fn the_welcome_fills_its_wordmark_with_the_pictures() {
        let red = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 800, 400).unwrap();
        let black = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 800, 400).unwrap();
        for (img, c) in [(&red, (1.0, 0.0, 0.0)), (&black, (0.0, 0.0, 0.0))] {
            let cr = Context::new(img).unwrap();
            cr.set_source_rgb(c.0, c.1, c.2);
            let _ = cr.paint();
        }
        let reds = |exposures: Option<(&gtk4::cairo::ImageSurface, &gtk4::cairo::ImageSurface)>| {
            let mut surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 800, 400).unwrap();
            let cr = Context::new(&surface).unwrap();
            cr.set_source_rgb(0.1, 0.1, 0.1);
            let _ = cr.paint();
            welcome(&cr, &Settings::default(), Rect { x: 0.0, y: 0.0, w: 800.0, h: 400.0 }, false, exposures);
            drop(cr);
            surface.flush();
            // BGRA: red high, green and blue low.
            surface.data().unwrap().chunks(4).filter(|p| p[2] > 200 && p[1] < 60 && p[0] < 60).count()
        };
        assert!(reds(Some((&red, &black))) > 1000);
        assert_eq!(reds(None), 0);
    }

    #[test]
    fn the_top_bar_reports_what_is_clickable_in_order() {
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::Rgb24, 1200, 40).unwrap();
        let cr = Context::new(&surface).unwrap();
        let names = [(1, "code".to_string()), (2, "data".to_string())];
        let mut s = Settings::default();
        s.set_state("topbar.tree_toggle", crate::settings::Val::Bool(true));
        let hits = topbar(&cr, &s, &TopBar { workspaces: &names, current: 2, clock: "09:20".into(), tree_open: true, address: None, controls: &["minimize", "close"], maximized: false }, 1200.0);
        let kinds: Vec<Hit> = hits.iter().map(|h| h.1).collect();
        assert_eq!(kinds, [Hit::TreeToggle, Hit::Workspace(0), Hit::Workspace(1), Hit::NewWorkspace, Hit::Window("close"), Hit::Window("minimize"), Hit::Palette, Hit::Settings]);
        assert_eq!(hit_at(&hits, 1199.0, 10.0), Some(Hit::Window("close")), "close is in the corner");
        let (r, _) = hits[2];
        assert_eq!(hit_at(&hits, r.x + 5.0, 10.0), Some(Hit::Workspace(1)));
        assert_eq!(hit_at(&hits, 1199.0, 39.0), None, "below the buttons");
        assert_eq!(window_buttons("appmenu:close"), ["close"]);
        assert_eq!(window_buttons("close,minimize,maximize:appmenu"), ["minimize", "maximize", "close"]);
        assert_eq!(window_buttons("icon:minimize,maximize,close"), ["minimize", "maximize", "close"]);
    }
}

