// SPDX-License-Identifier: GPL-3.0-or-later
//! Popups on one shell (design 004 §12): a centred frame with a hard shadow, a header
//! with a coloured tag, boxes titled on their border, and a footer of keys. The keys
//! list (Alt+K), the file picker (Alt+P) and the run output (Alt+R). Esc closes any.

use crate::render::{back, back_all, rgb};
use crate::settings::Settings;
use gtk4::cairo::Context;
use gtk4::{gdk, pango};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vvim_core::tiles::Rect;

const SLANT: f64 = 10.0;

/// How a picked file opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpenHow {
    Here,
    SplitRight,
    SplitBelow,
    NewWorkspace,
}

/// What a key or click in a popup asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Keep,
    Close,
    Open(PathBuf, OpenHow),
    RunAgain,
    Stop,
    Copy(String),
    /// A menu item's id.
    Pick(&'static str),
    /// Themes popup: show this theme now (`None`: back to the one it opened with).
    Preview(Option<String>),
    /// Themes popup: keep this theme.
    Theme(String),
    /// Change folder: this folder, for this workspace (`false`) or a new one (`true`).
    Folder(PathBuf, bool),
    /// Settings page: save this value to state.lua and apply it.
    Set(&'static str, crate::settings::Val),
    /// Tests popup: go to this file and 1-based line.
    OpenAt(PathBuf, u32),
    /// Tests popup: run the same tests again.
    TestAgain,
    /// Settings page, keybinds section: change this action's keys.
    Rebind(&'static str),
    /// Settings page: open the file manager or the colour picker for this setting.
    Browse(&'static str, Pick),
    /// A file opened beside the page's tile, the page staying open (a boxed popup shows the
    /// picture full size in itself instead: `SettingsPage::lightbox`).
    OpenBeside(PathBuf),
    /// Plugins page: this repo's README, rendered beside the page.
    Readme(String),
    /// Plugins page: update this lazy.nvim plugin (`None`: all of them).
    Update(Option<String>),
    /// Plugins page: open this address in the web browser.
    Web(String),
}

/// What the file manager or colour picker picks for a setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    File,
    Folder,
    Color,
}

/// A dropdown row: a value, or a button that opens a picker.
#[derive(Debug, Clone, PartialEq)]
pub enum Opt {
    Value(String),
    Browse(Pick),
}

/// A setting's dropdown under its control. Typing filters it; `free` rows also offer the
/// typed text itself (an address, a path, a font not listed); `multi` rows tick names in a
/// comma-separated list and stay open.
/// The sections dropdown's key: not a setting (`SettingsPage::picked`).
const SECTION_PICK: &str = "vvim.section";
/// Discover's category dropdown: not a setting either.
const CATEGORY_PICK: &str = "vvim.category";

pub struct Dropdown {
    key: &'static str,
    options: Vec<(Opt, String)>,
    multi: bool,
    free: bool,
    pub query: String,
    selected: usize,
    top: usize,
    /// Fonts: each name drawn in its own family.
    fonts: bool,
    /// The theme row: each theme's colours, drawn as swatches after its name (NvChad's picker).
    swatches: Vec<(String, [u32; 5])>,
}

impl Dropdown {
    /// The rows shown: the typed text first (when it isn't an option), then the matches.
    fn shown(&self) -> Vec<(Opt, String)> {
        let q = self.query.trim();
        let mut out = Vec::new();
        if self.free && !q.is_empty() && !self.options.iter().any(|(o, _)| *o == Opt::Value(q.into())) {
            out.push((Opt::Value(q.into()), format!("{} \"{q}\"", if self.multi { "add" } else { "use" })));
        }
        let mut found: Vec<(i64, &(Opt, String))> = self
            .options
            .iter()
            .filter_map(|o| {
                let hay = match &o.0 {
                    Opt::Value(v) if *v != o.1 => format!("{} {v}", o.1),
                    _ => o.1.clone(),
                };
                fuzzy(q, &hay).map(|(score, _)| (score, o))
            })
            .collect();
        found.sort_by_key(|(score, _)| -score);
        out.extend(found.into_iter().map(|(_, o)| o.clone()));
        out
    }

    /// A key; the bool closes the dropdown.
    fn key(&mut self, s: &Settings, key: gdk::Key, state: gdk::ModifierType) -> (Outcome, bool) {
        let len = self.shown().len();
        match key {
            gdk::Key::Escape => return (Outcome::Keep, true),
            gdk::Key::Return | gdk::Key::KP_Enter => return self.choose(s, self.selected),
            _ if list_move(&mut self.selected, len, key, state) => {}
            _ if edit_query(&mut self.query, key, state) => {
                self.selected = 0;
                self.top = 0;
            }
            _ => {}
        }
        (Outcome::Keep, false)
    }

    fn choose(&mut self, s: &Settings, i: usize) -> (Outcome, bool) {
        self.selected = i;
        match self.shown().into_iter().nth(i).map(|(o, _)| o) {
            Some(Opt::Value(v)) if self.multi => {
                if !self.options.iter().any(|(o, _)| *o == Opt::Value(v.clone())) {
                    self.options.push((Opt::Value(v.clone()), v.clone()));
                }
                self.query.clear();
                self.selected = self.shown().iter().position(|(o, _)| *o == Opt::Value(v.clone())).unwrap_or(0);
                (Outcome::Set(self.key, s.toggle_listed(self.key, &v)), false)
            }
            Some(Opt::Value(v)) => (Outcome::Set(self.key, crate::settings::Val::Text(v)), true),
            Some(Opt::Browse(p)) => (Outcome::Browse(self.key, p), true),
            None => (Outcome::Keep, false),
        }
    }
}

/// Installed font families, sorted; `mono`: monospace ones only. Loaded once: checking each
/// family (hundreds) takes a moment.
// shortcut: fonts installed while VVIM runs show after a restart; reload on fontconfig changes if asked.
fn font_families(mono: bool) -> &'static [String] {
    static LISTS: [std::sync::OnceLock<Vec<String>>; 2] = [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
    LISTS[mono as usize].get_or_init(|| load_font_families(mono))
}

fn load_font_families(mono: bool) -> Vec<String> {
    use pango::prelude::*;
    let map = pangocairo::FontMap::default();
    let context = map.create_context();
    // Families that can't draw Latin letters (emoji, symbols) aren't offered.
    let latin = |name: &str| {
        let mut desc = pango::FontDescription::new();
        desc.set_family(name);
        context.load_font(&desc).is_some_and(|font| "aM0".chars().all(|c| font.has_char(c)))
    };
    let mut names: Vec<String> = map.list_families().iter().filter(|f| !mono || f.is_monospace()).map(|f| f.name().to_string()).filter(|n| latin(n)).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

pub enum Popup {
    Keys(Keys),
    Variables(Variables),
    Files(Files),
    Folder(Folder),
    Settings(Box<SettingsPage>),
    Run(Run),
    Menu(Menu),
    Themes(Themes),
    /// Its data stays in `App::tests`, so F8 works after it closes.
    Tests,
    Unsaved(Unsaved),
    Rebind(Rebind),
}

/// The code font at the interface size (output in popups).
pub(crate) fn code_font(s: &Settings) -> pango::FontDescription {
    pango::FontDescription::from_string(&format!("{} {}px", s.text("code.font"), s.ui_px("popup.font_size")))
}

pub(crate) fn font(s: &Settings, bold: bool) -> pango::FontDescription {
    crate::chrome::frame(s, s.ui_px("popup.font_size"), bold)
}

/// Draws `text` centred in the band `(y, h)` from `x`; returns its width.
pub(crate) fn text(cr: &Context, layout: &pango::Layout, f: &pango::FontDescription, t: &str, colour: u32, x: f64, (y, h): (f64, f64)) -> f64 {
    layout.set_attributes(None);
    layout.set_font_description(Some(f));
    layout.set_text(t);
    let (w, th) = layout.pixel_size();
    rgb(cr, colour);
    cr.move_to(x, y + (h - th as f64) / 2.0);
    pangocairo::functions::show_layout(cr, layout);
    w as f64
}

/// `text`, cut with … to `max` px.
#[allow(clippy::too_many_arguments)]
pub(crate) fn clipped(cr: &Context, layout: &pango::Layout, f: &pango::FontDescription, t: &str, colour: u32, x: f64, band: (f64, f64), max: f64) -> f64 {
    layout.set_width((max.max(1.0) * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    let w = text(cr, layout, f, t, colour, x, band);
    layout.set_width(-1);
    layout.set_ellipsize(pango::EllipsizeMode::None);
    w
}

/// "look" → "Look".
fn capitalised(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or_else(String::new, |first| first.to_uppercase().chain(c).collect())
}

pub(crate) fn width_of(layout: &pango::Layout, f: &pango::FontDescription, t: &str) -> f64 {
    width(layout, f, t)
}

fn width(layout: &pango::Layout, f: &pango::FontDescription, t: &str) -> f64 {
    layout.set_attributes(None);
    layout.set_font_description(Some(f));
    layout.set_text(t);
    layout.pixel_size().0 as f64
}

/// `~/…/lab/numpy` for a long path under home.
pub fn short_path(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let shown = match home.as_ref().and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => Path::new("~").join(rest),
        None => path.to_path_buf(),
    };
    let parts: Vec<String> = shown.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    if parts.len() <= 4 {
        return shown.display().to_string();
    }
    let head = if parts[0] == "/" { String::new() } else { parts[0].clone() };
    format!("{head}/…/{}", parts[parts.len() - 2..].join("/"))
}

/// The popup's frame in the window (design reference: 1220 × 730 in 1440 × 900).
pub fn frame_rect(w: f64, top: f64, bottom: f64) -> Rect {
    let x = (w * 0.076).round();
    let y = top + 32.0;
    Rect { x, y, w: (w - 2.0 * x).max(200.0), h: (bottom - 40.0 - y).max(160.0) }
}

/// Header contents: the tag, extra tags (the run's exit code), context text, the key.
pub(crate) struct Header<'a> {
    pub tag: &'a str,
    pub tag_colour: u32,
    pub extra: &'a [(String, u32)],
    pub context: &'a str,
    pub key: &'a str,
}

/// A popup in a vrex tile narrower than this drops its side columns.
fn narrow(w: f64) -> bool {
    IN_TILE.get() && w < 680.0
}

thread_local! {
    /// vrex: the popup is drawing in its own tile, whose header and footer VVIM draws.
    pub static IN_TILE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// What that tile's header shows, from the popup's last draw: title, context, aside text, title colour.
    pub static PAGE_HEAD: std::cell::RefCell<(String, String, String, u32)> = const { std::cell::RefCell::new((String::new(), String::new(), String::new(), 0)) };
}

/// The search prompt's character: design 002 uses `❯`.
fn prompt(s: &Settings) -> &'static str {
    if crate::chrome::vrex(s) { "❯" } else { ">" }
}

/// vrex (design 002 §11.2): a popup is a pane card over the tiles, with no backdrop and no
/// key hints. Header: the tag as the title, context, the key text and ×; then a `❯`
/// message row with the footer's notice (an item with no key), and a one-line footer.
fn pane_shell(cr: &Context, s: &Settings, r: Rect, head: &Header, footer: &[(&str, &str)]) -> Rect {
    let key = shown_key(head.key);
    if IN_TILE.get() {
        let mut title = head.tag.to_string();
        // Design 003: the title names the page; extras such as the exit code are in its body.
        for (t, _) in head.extra.iter().filter(|_| !crate::chrome::popups003(s)) {
            title.push_str(&format!("  {t}"));
        }
        PAGE_HEAD.set((title, head.context.to_string(), key.to_string(), head.tag_colour));
        return Rect { x: r.x + 16.0, y: r.y + 14.0, w: (r.w - 32.0).max(0.0), h: (r.h - 28.0).max(0.0) };
    }
    let layout = pangocairo::functions::create_layout(cr);
    let radius = s.num("rice.radius");
    let (line, muted, fg2) = (s.color("colors.gap"), s.color("colors.name_tag"), s.color("colors.bar_text"));
    crate::chrome::soft_shadow(cr, r, radius);
    let _ = cr.save();
    crate::chrome::rounded(cr, r, radius);
    cr.clip();
    back_all(cr, s.color("colors.popup_bg"));
    rgb(cr, head.tag_colour);
    cr.rectangle(r.x, r.y, r.w, s.num("tiles.focus_line"));
    let _ = cr.fill();
    let hh = (s.ui_px("tiles.name_tag_size") * 2.6).round();
    let rule = |cr: &Context, y: f64| {
        rgb(cr, line);
        cr.rectangle(r.x, y, r.w, 1.0);
        let _ = cr.fill();
    };
    rule(cr, r.y + hh - 1.0);
    let band = (r.y, hh - 1.0);
    let (f, bold) = (font(s, false), font(s, true));
    let mut x = r.x + 14.0;
    x += text(cr, &layout, &bold, head.tag, head.tag_colour, x, band);
    for (t, c) in head.extra {
        x += 10.0 + text(cr, &layout, &bold, t, *c, x + 10.0, band);
    }
    if !head.context.is_empty() {
        text(cr, &layout, &f, &format!("· {}", head.context), muted, x + 8.0, band);
    }
    let close = close_rect(s, r);
    text(cr, &layout, &f, "×", muted, close.x + (close.w - width(&layout, &f, "×")) / 2.0, band);
    let kw = width(&layout, &code_font(s), key);
    text(cr, &layout, &code_font(s), key, muted, close.x - 12.0 - kw, band);

    let row = message_row(s, r);
    let px = s.ui_px("statusline.font_size") - 2.0;
    let (fy, fh) = (row.y + row.h, r.y + r.h - row.y - row.h);
    rule(cr, fy);
    let mode = match head.tag {
        "settings" | "setup" | "browser" => "SETTINGS",
        t if t.starts_with("run") || t == "tests" => "RUN",
        _ => "PICKER",
    };
    let mono = |bold: bool| {
        let mut m = pango::FontDescription::from_string(&format!("{} {px}px", s.text("code.font")));
        if bold {
            m.set_weight(pango::Weight::Bold);
        }
        m
    };
    let mw = text(cr, &layout, &mono(true), &format!("▸▸ {mode}"), head.tag_colour, r.x + 16.0, (fy + 1.0, fh - 1.0));
    let file = if mode == "SETTINGS" { "~/.config/vvim/state.lua" } else { head.context };
    clipped(cr, &layout, &mono(false), file, fg2, r.x + 16.0 + mw + 14.0, (fy + 1.0, fh - 1.0), r.w - mw - 48.0);
    let (my, rh) = (row.y, row.h);
    rule(cr, my);
    let pw = text(cr, &layout, &code_font(s), "❯", fg2, r.x + 16.0, (my + 1.0, rh - 1.0));
    let notice: Vec<&str> = footer.iter().filter(|(k, _)| k.is_empty()).map(|(_, a)| *a).collect();
    clipped(cr, &layout, &code_font(s), &notice.join(" · "), muted, r.x + 16.0 + pw + 10.0, (my + 1.0, rh - 1.0), r.w - pw - 48.0);
    let _ = cr.restore();
    rgb(cr, line);
    cr.set_line_width(1.0);
    crate::chrome::rounded(cr, Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h - 1.0 }, radius);
    let _ = cr.stroke();
    Rect { x: r.x + 16.0, y: r.y + hh + 16.0, w: r.w - 32.0, h: my - r.y - hh - 32.0 }
}

/// Design 002 §1.5 and 006: a header's key text without key hints; the version and words like "quit" stay.
fn shown_key(key: &str) -> &str {
    if key.starts_with("Alt+") || key.chars().count() == 1 { "" } else { key }
}

/// vrex: a popup pane's `❯` message row (above its one-line footer), where notices show.
pub fn message_row(s: &Settings, frame: Rect) -> Rect {
    let fh = ((s.ui_px("statusline.font_size") - 2.0) * 1.7 + 18.0).round();
    let rh = (s.ui_px("popup.font_size") * 1.4 + 18.0).round();
    Rect { x: frame.x, y: frame.y + frame.h - fh - rh, w: frame.w, h: rh }
}

/// The height a dialog's frame needs under its button row besides the default's: a floating
/// vrex card keeps its `❯` message row and footer there (a page in a tile has neither).
fn under_buttons(s: &Settings) -> f64 {
    if crate::chrome::vrex(s) && !IN_TILE.get() {
        let frame = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        12.0 - message_row(s, frame).y
    } else {
        0.0
    }
}

/// The top of a dialog's button row (32 px tall, 2 px above it) in frame `r`.
fn buttons_y(s: &Settings, r: Rect) -> f64 {
    r.y + r.h - under_buttons(s) - 34.0
}

/// vrex: the × in a popup pane's header, for `frame` (the popup's rect).
pub fn close_rect(s: &Settings, frame: Rect) -> Rect {
    let hh = (s.ui_px("tiles.name_tag_size") * 2.6).round();
    Rect { x: frame.x + frame.w - 8.0 - 28.0, y: frame.y + (hh - 28.0) / 2.0, w: 28.0, h: 28.0 }
}

/// Dims what's behind, draws the frame, header and footer; returns the body's rect.
/// Footer items are `(key, action)`; the default rice shows only the notices (no key).
pub(crate) fn shell(cr: &Context, s: &Settings, dim: Rect, r: Rect, head: &Header, footer: &[(&str, &str)]) -> Rect {
    if crate::chrome::vrex(s) {
        return pane_shell(cr, s, r, head, footer);
    }
    backdrop(cr, s, dim, r);
    let layout = pangocairo::functions::create_layout(cr);
    let (f, bold) = (font(s, false), font(s, true));
    let hh = 30.0;
    cr.rectangle(r.x, r.y, r.w, hh);
    back(cr, s.color("colors.bar"));
    let mut x = r.x;
    let mut tags = vec![(head.tag.to_string(), head.tag_colour)];
    tags.extend(head.extra.iter().cloned());
    for (i, (t, c)) in tags.iter().enumerate() {
        let tw = width(&layout, &bold, t) + 24.0 + SLANT;
        let left = if i == 0 { 0.0 } else { SLANT };
        rgb(cr, *c);
        cr.move_to(x + left, r.y);
        cr.line_to(x + tw + left, r.y);
        cr.line_to(x + tw + left - SLANT, r.y + hh);
        cr.line_to(x, r.y + hh);
        cr.close_path();
        let _ = cr.fill();
        // A tag on the bar's own colour (the run's file name) is plain text.
        let ink = if *c == s.color("colors.bar") { s.color("colors.fg") } else { s.color("colors.on_fill") };
        text(cr, &layout, &bold, t, ink, x + left + 12.0, (r.y, hh));
        x += tw + left - SLANT + 4.0;
    }
    text(cr, &layout, &f, head.context, s.color("colors.bar_text"), x + 14.0, (r.y, hh));
    let key = shown_key(head.key);
    let kw = width(&layout, &f, key);
    text(cr, &layout, &f, key, s.color("colors.name_tag"), r.x + r.w - 16.0 - kw, (r.y, hh));
    // Design 006: the footer keeps notices (items with no key) only; Alt+K lists the keys.
    let notice: Vec<&str> = footer.iter().filter(|(k, _)| k.is_empty()).map(|(_, a)| *a).collect();
    let fh = if notice.is_empty() { 0.0 } else { 32.0 };
    if fh > 0.0 {
        let fy = r.y + r.h - fh;
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(r.x, fy, r.w, 1.0);
        let _ = cr.fill();
        clipped(cr, &layout, &f, &notice.join(" · "), s.color("colors.bar_text"), r.x + 24.0, (fy, fh), r.w - 48.0);
    }
    Rect { x: r.x + 28.0, y: r.y + hh + 24.0, w: r.w - 56.0, h: r.h - hh - fh - 40.0 }
}

/// The default rice's popup ground: what's behind dimmed, the frame with its hard shadow.
fn backdrop(cr: &Context, s: &Settings, dim: Rect, r: Rect) {
    let bg = s.color("colors.popup_bg");
    let (rr, gg, bb) = (((bg >> 16) & 0xff) as f64 / 255.0, ((bg >> 8) & 0xff) as f64 / 255.0, (bg & 0xff) as f64 / 255.0);
    cr.set_source_rgba(rr * 0.5, gg * 0.5, bb * 0.5, 1.0 - s.num("popup.dim"));
    cr.rectangle(dim.x, dim.y, dim.w, dim.h);
    let _ = cr.fill();
    rgb(cr, s.color("colors.popup_shadow"));
    cr.rectangle(r.x + 12.0, r.y + 12.0, r.w, r.h);
    let _ = cr.fill();
    cr.rectangle(r.x, r.y, r.w, r.h);
    back(cr, bg);
}

/// Design 006: a slanted tag sitting on a box's top border at `x`, as the mockup's `settings`.
fn tag006(cr: &Context, s: &Settings, layout: &pango::Layout, f: &pango::FontDescription, t: &str, fill: u32, (x, y): (f64, f64)) {
    let w = width(layout, f, t) + 30.0;
    rgb(cr, fill);
    cr.move_to(x, y - 12.0);
    cr.line_to(x + w, y - 12.0);
    cr.line_to(x + w - 8.0, y + 12.0);
    cr.line_to(x, y + 12.0);
    cr.close_path();
    let _ = cr.fill();
    text(cr, layout, f, t, s.color("colors.on_fill"), x + 12.0, (y - 12.0, 24.0));
}

/// A bar along a list that holds more than it shows (`chrome::scrollbar`), its right 6 px in `track`.
pub(crate) fn scrollbar(cr: &Context, s: &Settings, track: Rect, top: usize, shown: usize, total: usize) {
    if total <= shown {
        return;
    }
    let track = Rect { x: track.x + track.w - 6.0, w: 6.0, ..track };
    crate::chrome::scrollbar(cr, crate::chrome::scrollbar_colors(s), track, top.min(total - shown) as f64 / (total - shown) as f64, shown as f64 / total as f64);
}

/// A box titled on its top border, with an optional count on its bottom border.
pub(crate) fn boxed(cr: &Context, s: &Settings, r: Rect, title: &str, count: Option<&str>) {
    let layout = pangocairo::functions::create_layout(cr);
    if crate::chrome::popups003(s) {
        heading(cr, s, &layout, Rect { h: 1.0, ..r }, title, count);
        return;
    }
    let f = font(s, false);
    let vrex = crate::chrome::vrex(s);
    // vrex: thin `line` borders with the pane's corners; labels muted.
    rgb(cr, s.color(if vrex { "colors.gap" } else { "colors.box" }));
    cr.set_line_width(1.0);
    if vrex {
        crate::chrome::rounded(cr, Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h - 1.0 }, s.num("rice.radius"));
    } else {
        cr.rectangle(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0);
    }
    let _ = cr.stroke();
    let on_border = |t: &str, colour: u32, x: f64, y: f64| {
        let tw = width(&layout, &f, t) + 16.0;
        let x = if x < 0.0 { r.x + (r.w - tw) / 2.0 } else { x - tw };
        cr.rectangle(x, y - 10.0, tw, 20.0);
        back(cr, s.color("colors.popup_bg"));
        text(cr, &layout, &f, t, colour, x + 8.0, (y - 11.0, 22.0));
    };
    if !title.is_empty() {
        on_border(title, s.color(if vrex { "colors.name_tag" } else { "colors.box_title" }), -1.0, r.y);
    }
    if let Some(c) = count {
        on_border(c, s.color("colors.name_tag"), r.x + r.w - 16.0, r.y + r.h);
    }
}

/// Design 003: a box is a hairline at `r.y` with its title as a small uppercase heading on
/// it, and the count on its right end.
fn heading(cr: &Context, s: &Settings, layout: &pango::Layout, r: Rect, title: &str, count: Option<&str>) {
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x, r.y, r.w, 1.0);
    let _ = cr.fill();
    let small = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.78).round(), true);
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrInt::new_letter_spacing(pango::SCALE));
    let on_rule = |t: &str, colour: u32, x: f64, from_right: bool| {
        layout.set_font_description(Some(&small));
        layout.set_text(t);
        layout.set_attributes(Some(&attrs));
        let (w, h) = layout.pixel_size();
        let (w, h) = (w as f64, h as f64);
        let x = if from_right { x - w - 8.0 } else { x };
        rgb(cr, s.color("colors.popup_bg"));
        cr.rectangle(x - 6.0, r.y - h / 2.0, w + 12.0, h);
        let _ = cr.fill();
        rgb(cr, colour);
        cr.move_to(x, r.y - h / 2.0);
        pangocairo::functions::show_layout(cr, layout);
        layout.set_attributes(None);
    };
    on_rule(&title.to_uppercase(), s.color("colors.name_tag"), r.x + 8.0, false);
    if let Some(c) = count {
        on_rule(c, s.color("colors.name_tag"), r.x + r.w, true);
    }
}

/// Design 003's group heading text: small, semibold, uppercase, letter-spaced, muted.
pub(crate) fn caps(cr: &Context, s: &Settings, layout: &pango::Layout, t: &str, x: f64, band: (f64, f64)) -> f64 {
    let small = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.78).round(), true);
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrInt::new_letter_spacing(pango::SCALE));
    layout.set_font_description(Some(&small));
    layout.set_text(&t.to_uppercase());
    layout.set_attributes(Some(&attrs));
    let (w, h) = layout.pixel_size();
    rgb(cr, s.color("colors.name_tag"));
    cr.move_to(x, band.0 + (band.1 - h as f64) / 2.0);
    pangocairo::functions::show_layout(cr, layout);
    layout.set_attributes(None);
    w as f64
}

/// Design 003: the label column on the settings page; controls start right after it.
const SETTINGS_LABEL_W: f64 = 200.0;
/// A settings search as typed, made plain: lower case, and Vim's `:set ` dropped, so
/// ":set number" finds the option `number`.
fn search_words(query: &str) -> String {
    let q = query.trim().to_lowercase();
    let q = q.strip_prefix(':').unwrap_or(&q).trim_start();
    q.strip_prefix("set ").unwrap_or(q).trim().to_string()
}

/// How well setting `d` matches search `q` (lower is better; `None`: no match): its name
/// exactly (a plural typed, "numbers", counts), then a name starting with it, a name holding it,
/// and last its help, so the option itself never hides under rows that only mention it.
fn search_rank(d: &crate::settings::Def, q: &str) -> Option<u8> {
    if q.is_empty() {
        return Some(0);
    }
    let names = [d.label.to_lowercase(), d.key.rsplit([':', '.']).next().unwrap_or(d.key).to_lowercase()];
    let single = q.strip_suffix('s').filter(|s| !s.is_empty());
    if names.iter().any(|n| n == q || Some(n.as_str()) == single) {
        Some(0)
    } else if names.iter().any(|n| n.starts_with(q)) {
        Some(1)
    } else if names.iter().any(|n| n.contains(q)) || d.key.to_lowercase().contains(q) {
        Some(2)
    } else {
        // Its section's name too: "sidebar" finds the rows of sidebar / tree.
        (d.help.to_lowercase().contains(q) || crate::settings::section(d.key).contains(q)).then_some(3)
    }
}

/// The groups on a page that get a heading (user, 2026-11-21): two rows or more that no
/// setting holds together. A group whose first row is the parent of all the others already
/// reads as one (its switch heads it), and a single row is its own heading.
fn headed_groups(rows: &[&'static crate::settings::Def]) -> std::collections::HashSet<&'static str> {
    let mut members: Vec<(&'static str, Vec<&'static crate::settings::Def>)> = Vec::new();
    for d in rows {
        let g = crate::settings::group(d.key).0;
        if g.is_empty() {
            continue;
        }
        match members.iter_mut().find(|(name, _)| *name == g) {
            Some((_, list)) => list.push(d),
            None => members.push((g, vec![d])),
        }
    }
    members
        .into_iter()
        .filter(|(_, list)| list.len() > 1 && !list[1..].iter().all(|d| crate::settings::group(d.key).1 == Some(list[0].key)))
        .map(|(g, _)| g)
        .collect()
}

/// A colour as NvChad shows one: a rounded box of it, edged in the box colour so a colour
/// near the background still shows.
fn swatch(cr: &Context, s: &Settings, colour: u32, r: Rect) {
    let radius = r.h * 0.28;
    rgb(cr, colour);
    crate::chrome::rounded(cr, r, radius);
    let _ = cr.fill();
    rgb(cr, s.color("colors.box"));
    cr.set_line_width(1.0);
    crate::chrome::rounded(cr, Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h - 1.0 }, radius);
    let _ = cr.stroke();
}

/// The default rice's group label above a group's first row.
const HEAD_006: f64 = 34.0;

/// Design 003: a choice with 2–5 options shows them all (a segmented control).
fn segmented(options: &[&str]) -> bool {
    (2..=5).contains(&options.len())
}

/// Design 003: a settings category's tile, tinted by its group (look, work, system), with the
/// category's Codicon (its first letter where it has none, or without the font).
fn section_tile(cr: &Context, s: &Settings, layout: &pango::Layout, name: &str, r: Rect) {
    let tint = s.color(match crate::settings::section_group(name) {
        "look" => "colors.tools",
        "work" => "colors.icon_folder",
        "neovim" => "colors.mode_insert",
        _ => "colors.modified",
    });
    rgb(cr, crate::themes::mix(s.color("colors.popup_bg"), tint, 0.24));
    crate::chrome::rounded(cr, r, 5.0);
    let _ = cr.fill();
    if crate::chrome::codicon(cr, &format!("section:{name}"), r, 14.0, tint) {
        return;
    }
    let letter: String = name.chars().next().map(|c| c.to_string()).unwrap_or_default();
    let f = crate::chrome::frame(s, 11.0, true);
    let lw = width(layout, &f, &letter);
    text(cr, layout, &f, &letter, tint, r.x + (r.w - lw) / 2.0, (r.y, r.h));
}

/// Design 003: how far a dependent setting sits in from its parent.
const INDENT_003: f64 = 28.0;

/// Where design 003 puts a settings row: its group heading (when it starts one) and the
/// space above it, whether it hangs under another row, its help line and its height.
struct Place003 {
    head: Option<&'static str>,
    head_h: f64,
    indent: bool,
    help: String,
    h: f64,
}

/// The rows' places, in order. While searching, rows keep no headings.
fn places003(s: &Settings, layout: &pango::Layout, rows: &[&'static crate::settings::Def], headings: bool) -> Vec<Place003> {
    let headed = headed_groups(rows);
    let small = crate::chrome::frame(s, s.ui_px("popup.font_size") - 1.5, false);
    let mut group = "";
    rows.iter()
        .enumerate()
        .map(|(n, d)| {
            let (g, parent) = crate::settings::group(d.key);
            let head = (headings && g != group && headed.contains(g)).then_some(g);
            group = g;
            let head_h = match head {
                Some(_) if n == 0 => 40.0,
                Some(_) => 58.0,
                None if headings && n > 0 && parent.is_none() => 8.0,
                None => 0.0,
            };
            let indent = parent.is_some() && rows.iter().any(|r| Some(r.key) == parent);
            // Visual choices show their result; the theme row shows its name instead.
            let help = if matches!(d.key, "theme" | "rice" | "rice.corners") { String::new() } else { crate::settings::short_help(d.key, d.help) };
            let label_w = SETTINGS_LABEL_W + 12.0 - if indent { INDENT_003 } else { 0.0 };
            // The catalog's ~1300 rows have one short line each: measuring them every frame is wasted.
            let lines = if help.is_empty() {
                0.0
            } else if d.key.starts_with("github:") {
                1.0
            } else {
                layout.set_attributes(None);
                layout.set_font_description(Some(&small));
                layout.set_width((label_w * pango::SCALE as f64) as i32);
                layout.set_wrap(pango::WrapMode::WordChar);
                layout.set_text(&help);
                let n = layout.line_count().min(3) as f64;
                layout.set_width(-1);
                n
            };
            let body = match d.key {
                "theme" => 92.0,
                "rice" => 124.0,
                "rice.corners" => 100.0,
                _ => (34.0 + lines * 17.0 + 10.0).max(48.0),
            };
            Place003 { head, head_h, indent, help, h: head_h + body }
        })
        .collect()
}

/// `text` in `colour`, wrapped to `w` at `(x, y)`, at most `lines` lines, the last one cut with "…".
fn wrapped(cr: &Context, layout: &pango::Layout, f: &pango::FontDescription, text: &str, (colour, x, y): (u32, f64, f64), w: f64, lines: i32) {
    layout.set_attributes(None);
    layout.set_font_description(Some(f));
    layout.set_width((w.max(1.0) * pango::SCALE as f64) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_text(text);
    // Cut by hand: Pango's own line-limited ellipsizing drew its last line half hidden.
    if layout.line_count() > lines
        && let Some(last) = layout.line(lines - 1)
    {
        let end = (last.start_index() + last.length()).max(0) as usize;
        let keep = text.get(..end).unwrap_or(text).trim_end();
        let mut cut: String = keep.chars().collect();
        while !cut.is_empty() {
            layout.set_text(&format!("{cut}…"));
            if layout.line_count() <= lines {
                break;
            }
            cut.pop();
        }
    }
    rgb(cr, colour);
    cr.new_path();
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, layout);
    layout.set_width(-1);
}

/// Under the theme's label: its name in the code font, then "4 / 10" and the "all themes" link.
fn theme_facts(cr: &Context, s: &Settings, layout: &pango::Layout, themes: &[String], r: Rect) -> Vec<(Rect, SettingsHit)> {
    let code = code_font(s);
    let now = s.text("theme");
    clipped(cr, layout, &code, now, s.color("colors.bar_text"), r.x, (r.y - 4.0, 20.0), r.w);
    let at = themes.iter().position(|t| *t == now).map_or(0, |i| i + 1);
    let small_code = pango::FontDescription::from_string(&format!("{} {}px", s.text("code.font"), (s.ui_px("popup.font_size") * 0.8).round()));
    let y = (r.y + 20.0, 20.0);
    let cw = text(cr, layout, &small_code, &format!("{at} / {}", themes.len()), s.color("colors.name_tag"), r.x, y);
    let f = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.85).round(), false);
    let lw = text(cr, layout, &f, "all themes", s.color("colors.fg"), r.x + cw + 12.0, y);
    rgb(cr, s.color("colors.fg"));
    cr.rectangle(r.x + cw + 12.0, y.0 + 16.0, lw, 1.0);
    let _ = cr.fill();
    vec![(Rect { x: r.x + cw + 8.0, y: y.0, w: lw + 8.0, h: y.1 }, SettingsHit::AllThemes)]
}

/// Design 003's theme row: the themes' palette cards (as the Alt+T tray), the chosen one
/// raised and ringed, as many as fit around it. Returns the cards' hits and the row's control.
fn theme_cards(cr: &Context, s: &Settings, themes: &[String], strips: &[[u32; 5]], now: &str, r: Rect) -> (Vec<(Rect, SettingsHit)>, Rect) {
    let (w, h, gap) = (40.0, 60.0, 10.0);
    let fit = (((r.w + gap) / (w + gap)) as usize).clamp(1, themes.len());
    let chosen = themes.iter().position(|t| t == now).unwrap_or(0);
    let first = chosen.saturating_sub(fit / 2).min(themes.len() - fit);
    let mut hits = Vec::new();
    for (k, strip) in strips.iter().enumerate().skip(first).take(fit) {
        let on = k == chosen;
        let x = r.x + (k - first) as f64 * (w + gap);
        let card = if on { Rect { x: x - 3.0, y: r.y, w: w + 6.0, h: h + 8.0 } } else { Rect { x, y: r.y + 4.0, w, h } };
        let _ = cr.save();
        crate::chrome::rounded(cr, card, 4.0);
        cr.clip();
        for (b, colour) in strip.iter().enumerate() {
            rgb(cr, *colour);
            cr.rectangle(card.x, card.y + b as f64 * card.h / 5.0, card.w, card.h / 5.0 + 0.5);
            let _ = cr.fill();
        }
        let _ = cr.restore();
        if on {
            // Selected (design 005): one thin edge in the text colour, on the card itself.
            rgb(cr, s.color("colors.fg"));
            cr.set_line_width(1.0);
            crate::chrome::rounded(cr, Rect { x: card.x + 0.5, y: card.y + 0.5, w: card.w - 1.0, h: card.h - 1.0 }, 4.0);
            let _ = cr.stroke();
        }
        hits.push((card, SettingsHit::Theme(k)));
    }
    (hits, Rect { x: r.x, y: r.y, w: fit as f64 * (w + gap), h: r.h })
}

/// Design 003's visual choices: a small picture of each option (the rice's layout, the corner's
/// shape) with its name under it, the chosen one edged in the text colour. The pictures share the control's
/// width evenly, so a click maps to its option as a segment does.
fn previews(cr: &Context, s: &Settings, layout: &pango::Layout, key: &str, options: &[&str], now: &str, (x, y): (f64, f64)) -> Rect {
    let (w, h, gap) = if key == "rice" { (126.0, 80.0, 12.0) } else { (74.0, 56.0, 14.0) };
    let f = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.85).round(), false);
    let (bg, card, line) = (s.color("colors.bg"), s.color("colors.popup_bg"), s.color("colors.gap"));
    let muted = |c: u32| crate::themes::mix(bg, c, 0.55);
    for (k, o) in options.iter().enumerate() {
        let t = Rect { x: x + k as f64 * (w + gap), y, w, h };
        let _ = cr.save();
        crate::chrome::rounded(cr, t, 6.0);
        cr.clip();
        rgb(cr, if key == "rice" && *o == "vrex" { s.color("colors.window") } else { bg });
        cr.rectangle(t.x, t.y, t.w, t.h);
        let _ = cr.fill();
        let bar = |cr: &Context, r: Rect, c: u32| {
            rgb(cr, c);
            crate::chrome::rounded(cr, r, 1.0);
            let _ = cr.fill();
        };
        match (key, *o) {
            ("rice", "vrex") => {
                for (n, lw) in [16.0, 12.0, 14.0].into_iter().enumerate() {
                    bar(cr, Rect { x: t.x + 8.0, y: t.y + 10.0 + n as f64 * 7.0, w: lw, h: 2.0 }, muted(s.color("colors.fg")));
                }
                for c in 0..2 {
                    let p = Rect { x: t.x + 34.0 + c as f64 * 46.0, y: t.y + 6.0, w: 42.0, h: t.h - 12.0 };
                    rgb(cr, bg);
                    crate::chrome::rounded(cr, p, 3.0);
                    let _ = cr.fill();
                    bar(cr, Rect { x: p.x + 6.0, y: p.y + 8.0, w: 16.0, h: 2.0 }, if c == 0 { s.color("colors.focus") } else { muted(s.color("colors.fg")) });
                    bar(cr, Rect { x: p.x + 6.0, y: p.y + 14.0, w: 24.0, h: 2.0 }, muted(s.color("colors.fg")));
                }
            }
            ("rice", _) => {
                bar(cr, Rect { x: t.x, y: t.y, w: t.w, h: 8.0 }, s.color("colors.bar"));
                bar(cr, Rect { x: t.x, y: t.y, w: 22.0, h: 8.0 }, s.color("colors.focus"));
                for (n, lw) in [70.0, 84.0, 46.0].into_iter().enumerate() {
                    bar(cr, Rect { x: t.x + 10.0, y: t.y + 18.0 + n as f64 * 8.0, w: lw, h: 2.0 }, if n == 0 { s.color("colors.modified") } else { muted(s.color("colors.fg")) });
                }
                bar(cr, Rect { x: t.x, y: t.y + t.h - 7.0, w: t.w, h: 7.0 }, s.color("colors.bar"));
                bar(cr, Rect { x: t.x, y: t.y + t.h - 7.0, w: 16.0, h: 7.0 }, s.color("colors.focus"));
            }
            (_, shape) => {
                // A card's top-left corner as each style draws it.
                let r = match shape {
                    "square" => 0.0,
                    "macos" => 18.0,
                    _ => 10.0,
                };
                let c = Rect { x: t.x + 14.0, y: t.y + 14.0, w: t.w, h: t.h };
                rgb(cr, card);
                crate::chrome::rounded(cr, c, r);
                let _ = cr.fill_preserve();
                rgb(cr, boundary(s));
                cr.set_line_width(1.5);
                let _ = cr.stroke();
            }
        }
        let _ = cr.restore();
        let on = *o == now;
        // Selected (design 005): the picture's own edge turns the text colour; no second ring.
        rgb(cr, if on { s.color("colors.fg") } else { line });
        cr.set_line_width(1.0);
        crate::chrome::rounded(cr, Rect { x: t.x + 0.5, y: t.y + 0.5, w: t.w - 1.0, h: t.h - 1.0 }, 6.0);
        let _ = cr.stroke();
        let ow = width(layout, &f, o);
        text(cr, layout, &f, o, s.color(if on { "colors.fg" } else { "colors.name_tag" }), t.x + (w - ow) / 2.0, (t.y + h + 4.0, 20.0));
    }
    Rect { x, y, w: options.len() as f64 * (w + gap), h: h + 24.0 }
}

/// Design 003's slider (the fixed reference): a 4 px track filled in the primary green up to a
/// light thumb, tick marks under it, and the number with its unit in a field after it.
/// Returns the track, where a click or a drag maps to the value.
fn slider003(cr: &Context, s: &Settings, layout: &pango::Layout, v: f64, (min, max): (f64, f64), unit: &str, (x, y, h): (f64, f64, f64)) -> Rect {
    let tw = 180.0;
    let mid = y + h / 2.0 - 4.0;
    let at = x + ((v - min) / (max - min)).clamp(0.0, 1.0) * tw;
    let track = Rect { x, y: mid - 2.0, w: tw, h: 4.0 };
    rgb(cr, boundary(s));
    crate::chrome::rounded(cr, track, 2.0);
    let _ = cr.fill();
    rgb(cr, s.color("colors.focus"));
    crate::chrome::rounded(cr, Rect { w: at - x, ..track }, 2.0);
    let _ = cr.fill();
    let ticks = 7;
    rgb(cr, boundary(s));
    for k in 0..ticks {
        let tx = x + k as f64 * tw / (ticks - 1) as f64;
        cr.rectangle(tx - 0.75, mid + 10.0, 1.5, 4.0);
    }
    let _ = cr.fill();
    cr.new_path();
    cr.arc(at, mid, 8.0, 0.0, 2.0 * std::f64::consts::PI);
    rgb(cr, s.color("colors.fg"));
    let _ = cr.fill();
    let code = code_font(s);
    let value = shown_num(v, step(min, max));
    let field = Rect { x: x + tw + 10.0, y: mid - 13.0, w: 46.0 + width(layout, &code, &value).max(10.0), h: 26.0 };
    rgb(cr, boundary(s));
    cr.set_line_width(1.0);
    crate::chrome::rounded(cr, Rect { x: field.x + 0.5, y: field.y + 0.5, w: field.w - 1.0, h: field.h - 1.0 }, s.num("rice.radius").min(6.0));
    let _ = cr.stroke();
    let small = pango::FontDescription::from_string(&format!("{} {}px", s.text("code.font"), (s.ui_px("popup.font_size") * 0.8).round()));
    let uw = width(layout, &small, unit);
    let vw = width(layout, &code, &value);
    text(cr, layout, &code, &value, s.color("colors.fg"), field.x + field.w - 14.0 - uw - vw, (field.y, field.h));
    text(cr, layout, &small, unit, s.color("colors.name_tag"), field.x + field.w - 10.0 - uw, (field.y, field.h));
    Rect { x, y: mid - 12.0, w: tw, h: 24.0 }
}

/// A dropdown's arrow: a chevron drawn as lines, as wide as 0.7 of the popup text (at least
/// 8 px), so it stays a V at small zooms where a ▾ glyph shrank to a dot (user, design 006).
fn chevron(cr: &Context, s: &Settings, right: f64, cy: f64, colour: u32) {
    let w = (s.ui_px("popup.font_size") * 0.7).max(8.0);
    rgb(cr, colour);
    cr.set_line_width(1.6);
    cr.move_to(right - w, cy - w / 4.0);
    cr.line_to(right - w / 2.0, cy + w / 4.0);
    cr.line_to(right, cy - w / 4.0);
    let _ = cr.stroke();
}

/// Design 003's control edge: 3:1 against the popup's background.
pub(crate) fn boundary(s: &Settings) -> u32 {
    crate::themes::mix(s.color("colors.popup_bg"), s.color("colors.fg"), 0.38)
}

/// Design 003's text field frame, always focused: a 3:1 edge on the window colour lightened,
/// as focus is shown everywhere (a lighter fill, no ring around the edge).
fn field003(cr: &Context, s: &Settings, f: Rect) {
    let radius = s.num("rice.radius").min(8.0);
    rgb(cr, crate::themes::mix(s.color("colors.bg"), s.color("colors.fg"), 0.08));
    crate::chrome::rounded(cr, f, radius);
    let _ = cr.fill();
    cr.set_line_width(1.0);
    rgb(cr, boundary(s));
    crate::chrome::rounded(cr, Rect { x: f.x + 0.5, y: f.y + 0.5, w: f.w - 1.0, h: f.h - 1.0 }, radius);
    let _ = cr.stroke();
}

/// Design 003's search field, 34 px: an outlined field, its fill a little lighter than the window
/// as the focus mark (typing always goes to it), a magnifier, the query in the code font and a thin caret.
/// `hint`: the placeholder (shown while nothing is typed) and the count, inside on the right.
fn search003(cr: &Context, s: &Settings, r: Rect, prefix: &str, query: &str, hint: (&str, &str)) {
    let h = r.h.min(34.0);
    let f = Rect { y: r.y + (r.h - h) / 2.0, h, ..r };
    field003(cr, s, f);
    crate::chrome::page_icon(cr, Rect { x: f.x + 12.0, y: f.y + (h - 14.0) / 2.0, w: 14.0, h: 14.0 }, "search", s.color("colors.name_tag"));
    let layout = pangocairo::functions::create_layout(cr);
    let code = code_font(s);
    let small = pango::FontDescription::from_string(&format!("{} {}px", s.text("code.font"), (s.ui_px("popup.font_size") * 0.8).round()));
    let cw = if hint.1.is_empty() { 0.0 } else { width(&layout, &small, hint.1) + 16.0 };
    if cw > 0.0 {
        text(cr, &layout, &small, hint.1, s.color("colors.name_tag"), f.x + f.w - cw, (f.y, h));
    }
    let room = f.w - 48.0 - cw;
    if prefix.is_empty() && query.is_empty() && !hint.0.is_empty() {
        clipped(cr, &layout, &font(s, false), hint.0, s.color("colors.name_tag"), f.x + 40.0, (f.y, h), room);
    }
    let pw = clipped(cr, &layout, &code, prefix, s.color("colors.name_tag"), f.x + 36.0, (f.y, h), f.w * 0.5);
    let qw = clipped(cr, &layout, &code, query, s.color("colors.fg"), f.x + 36.0 + pw, (f.y, h), room - pw);
    rgb(cr, s.color("colors.fg"));
    cr.rectangle(f.x + 37.0 + pw + qw, f.y + h / 2.0 - 8.0, 1.5, 16.0);
    let _ = cr.fill();
}

/// A search field's frame: a titled box, or (vrex, design 002 §10) a filled `bg-block` field.
fn search_field(cr: &Context, s: &Settings, r: Rect) {
    if crate::chrome::vrex(s) {
        rgb(cr, s.color("colors.project"));
        crate::chrome::rounded(cr, r, s.num("rice.radius"));
        let _ = cr.fill();
    } else {
        boxed(cr, s, r, "search", None);
    }
}

/// A search box: `>` prompt and the query with a block cursor.
fn search(cr: &Context, s: &Settings, r: Rect, query: &str, prompt_colour: u32, hint: (&str, &str)) {
    if crate::chrome::popups003(s) {
        return search003(cr, s, r, "", query, hint);
    }
    search_field(cr, s, r);
    let layout = pangocairo::functions::create_layout(cr);
    let (f, bold) = (font(s, false), font(s, true));
    let band = (r.y, r.h);
    let pw = text(cr, &layout, &bold, prompt(s), prompt_colour, r.x + 20.0, band);
    let qw = text(cr, &layout, &f, query, s.color("colors.fg"), r.x + 20.0 + pw + 14.0, band);
    rgb(cr, s.color("colors.fg"));
    cr.rectangle(r.x + 20.0 + pw + 14.0 + qw + 1.0, r.y + r.h / 2.0 - 9.0, 9.0, 18.0);
    let _ = cr.fill();
}

/// Typing into a query: printable keys, Backspace, Ctrl+U (clear), Ctrl+W or Ctrl+Backspace (word).
/// Arrows, Home, End and Delete are left to the popup (its list).
pub fn edit_query(query: &mut String, key: gdk::Key, state: gdk::ModifierType) -> bool {
    if matches!(key, gdk::Key::Left | gdk::Key::Right | gdk::Key::Home | gdk::Key::End | gdk::Key::Delete) {
        return false;
    }
    let mut caret = query.len();
    edit_at(query, &mut caret, key, state)
}

/// `edit_query` at a caret (a byte index): also ←/→, Home/End and Delete.
pub fn edit_at(text: &mut String, caret: &mut usize, key: gdk::Key, state: gdk::ModifierType) -> bool {
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    if !text.is_char_boundary(*caret) {
        *caret = text.len();
    }
    let before = |t: &String, c: usize| t[..c].chars().next_back().map_or(c, |ch| c - ch.len_utf8());
    let after = |t: &String, c: usize| t[c..].chars().next().map_or(c, |ch| c + ch.len_utf8());
    match key {
        gdk::Key::Left => *caret = before(text, *caret),
        gdk::Key::Right => *caret = after(text, *caret),
        gdk::Key::Home => *caret = 0,
        gdk::Key::End => *caret = text.len(),
        gdk::Key::BackSpace if !ctrl => {
            let from = before(text, *caret);
            text.replace_range(from..*caret, "");
            *caret = from;
        }
        gdk::Key::Delete => {
            let to = after(text, *caret);
            text.replace_range(*caret..to, "");
        }
        gdk::Key::u if ctrl => {
            text.replace_range(..*caret, "");
            *caret = 0;
        }
        gdk::Key::w | gdk::Key::BackSpace if ctrl => {
            let trimmed = text[..*caret].trim_end().len();
            let cut = text[..trimmed].rfind([' ', '/', '.']).map_or(0, |i| i + 1);
            text.replace_range(cut..*caret, "");
            *caret = cut;
        }
        _ if ctrl || state.contains(gdk::ModifierType::ALT_MASK) => return false,
        _ => match key.to_unicode().filter(|c| !c.is_control()) {
            Some(c) => {
                text.insert(*caret, c);
                *caret += c.len_utf8();
            }
            None => return false,
        },
    }
    true
}

/// Up/Down (and Ctrl+N/P/J/K) in a list of `len` rows.
fn list_move(selected: &mut usize, len: usize, key: gdk::Key, state: gdk::ModifierType) -> bool {
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    let delta: isize = match key {
        gdk::Key::Down => 1,
        gdk::Key::Up => -1,
        gdk::Key::n | gdk::Key::j if ctrl => 1,
        gdk::Key::p | gdk::Key::k if ctrl => -1,
        gdk::Key::Page_Down => 10,
        gdk::Key::Page_Up => -10,
        _ => return false,
    };
    if len > 0 {
        *selected = selected.saturating_add_signed(delta).min(len - 1);
    }
    true
}

/// Fuzzy match: `query`'s characters in order in `path`, case-insensitive. Matches inside
/// the file name score higher, as do runs of adjacent characters. Returns the score and
/// the matched characters' byte offsets in `path`.
pub fn fuzzy(query: &str, path: &str) -> Option<(i64, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, Vec::new()));
    }
    let name_start = path.rfind('/').map_or(0, |i| i + 1);
    let find = |from: usize| -> Option<Vec<usize>> {
        let mut out = Vec::new();
        let mut rest = path[from..].char_indices().map(|(i, c)| (i + from, c));
        for q in query.chars().flat_map(char::to_lowercase) {
            let (i, _) = rest.by_ref().find(|(_, c)| c.to_lowercase().eq(std::iter::once(q)))?;
            out.push(i);
        }
        Some(out)
    };
    // The query as one piece of the file name (as the design highlights `.py`) beats
    // scattered letters.
    let name = &path[name_start..];
    if name.is_ascii() && query.is_ascii()
        && let Some(at) = name.to_ascii_lowercase().rfind(&query.to_ascii_lowercase())
    {
        let hits: Vec<usize> = (name_start + at..name_start + at + query.len()).collect();
        let start_bonus = if at == 0 { 30 } else { 0 };
        return Some((1200 + start_bonus - path.len() as i64, hits));
    }
    let (hits, in_name) = match find(name_start) {
        Some(h) => (h, true),
        None => (find(0)?, false),
    };
    let runs = hits.windows(2).filter(|w| w[1] == w[0] + 1).count() as i64;
    let start_bonus = if hits.first() == Some(&name_start) { 30 } else { 0 };
    let score = if in_name { 1000 } else { 0 } + runs * 20 + start_bonus - (path.len() as i64) - (hits.last().unwrap_or(&0) - hits[0]) as i64;
    Some((score, hits))
}

/// Pango attributes painting `text`'s characters at `hits` (byte offsets; those before
/// `from` skipped, the rest shifted by it) in `colour`, bold.
fn marks(text: &str, hits: &[usize], from: usize, colour: u32) -> pango::AttrList {
    let attrs = pango::AttrList::new();
    let (r, g, b) = (((colour >> 16) & 0xff) as u16 * 257, ((colour >> 8) & 0xff) as u16 * 257, (colour & 0xff) as u16 * 257);
    for &h in hits.iter().filter(|&&h| h >= from) {
        let (a, z) = ((h - from) as u32, (h - from + text[h..].chars().next().map_or(1, char::len_utf8)) as u32);
        let mut c = pango::AttrColor::new_foreground(r, g, b);
        c.set_start_index(a);
        c.set_end_index(z);
        attrs.insert(c);
        let mut weight = pango::AttrInt::new_weight(pango::Weight::Bold);
        weight.set_start_index(a);
        weight.set_end_index(z);
        attrs.insert(weight);
    }
    attrs
}

/// The keys list (Alt+K): binds grouped, filtered by the search.
pub struct Keys {
    pub query: String,
    pub top: usize,
    rows: Vec<(&'static str, String, String)>,
    /// Where the binds live (vvim.lua, shortened), for the page's footer.
    pub file: String,
}

/// An action's group and words.
fn describe(action: &str) -> (&'static str, String) {
    if let Some(n) = action.strip_prefix("workspace_") {
        return ("workspaces", format!("workspace {n}"));
    }
    let (group, words) = match action {
        "terminal" => ("tiles", "new terminal tile"),
        "split" => ("tiles", "split below"),
        "vsplit" => ("tiles", "split right"),
        "close" => ("tiles", "close tile (file or terminal)"),
        "wrap" => ("tiles", "wrap lines"),
        "maximize" => ("tiles", "maximize tile (again: restore)"),
        "zoom_in" => ("view", "zoom in (the whole window)"),
        "zoom_out" => ("view", "zoom out"),
        "zoom_reset" => ("view", "zoom 100%"),
        "pop_out" => ("tiles", "move tile to a new workspace"),
        "zen" => ("view", "zen mode: hide the bars, name tags and tree"),
        "keystrokes" => ("view", "show the keys you press"),
        "next_layout" => ("tiles", "next layout (grid, niri, hyprland, vertical)"),
        "close_workspace" => ("workspaces", "close workspace"),
        "config_workspace" => ("workspaces", "workspace on VVIM's config"),
        "open_file" => ("files", "open a file in a new tile"),
        "themes" => ("view", "themes"),
        "hover" => ("code", "hover info"),
        "copy" => ("code", "copy the selection to the clipboard"),
        "paste" => ("code", "paste from the clipboard (files, terminals, prompts)"),
        "plugins" => ("view", "plugin manager (lazy.nvim)"),
        "quit" => ("view", "quit VVIM"),
        "unsaved" => ("files", "unsaved changes: save all, discard, cancel"),
        a if a.starts_with("focus_") => ("tiles", "focus tile"),
        a if a.starts_with("resize_") => ("tiles", "resize tile"),
        a if a.starts_with("move_") => ("tiles", "move tile"),
        "new_workspace" => ("workspaces", "new workspace"),
        "toggle_tree" => ("files", "file tree"),
        "files" => ("files", "find file"),
        "folder" => ("files", "change this workspace's folder"),
        "run" => ("run", "run file / run again"),
        "launch" => ("run", "pick what Alt+R and F5 launch (.vscode/launch.json)"),
        "test" => ("run", "run the test at the cursor / the file / all (pytest)"),
        "next_failure" => ("run", "go to the next failed test"),
        "agent" => ("run", "agent mode: a coding agent in a tile, its files beside it"),
        "minimize" => ("tiles", "minimize tile (it stays in the sidebar; click it to bring it back)"),
        "add_folder" => ("files", "add a folder to this workspace"),
        "contents" => ("files", "contents: a document's headings and pages"),
        "keys" => ("view", "this list"),
        "settings" => ("view", "settings"),
        "setup" => ("view", "first-start setup again"),
        "arrange" => ("view", "arrange the window (drag the parts to an edge)"),
        "browser" => ("browser", "browser mode on / off"),
        "web_address" => ("browser", "type an address or a search"),
        "web_new_tab" => ("browser", "new tab"),
        "web_close_tab" => ("browser", "close tab"),
        "web_next_tab" => ("browser", "next tab"),
        "web_prev_tab" => ("browser", "previous tab"),
        "web_reload" => ("browser", "reload"),
        "web_back" => ("browser", "back"),
        "web_forward" => ("browser", "forward"),
        "web_zoom_in" => ("browser", "zoom in"),
        "web_zoom_out" => ("browser", "zoom out"),
        "web_zoom_reset" => ("browser", "zoom back to the page zoom setting"),
        "web_site_adblock" => ("browser", "ad blocking off / on for this site"),
        "web_private" => ("browser", "private / normal mode"),
        "toggle_omarchy" => ("view", "follow Omarchy's theme"),
        "code_bigger" => ("view", "code size up"),
        "code_smaller" => ("view", "code size down"),
        "debug_start" => ("debug", "start debugging / continue"),
        "debug_stop" => ("debug", "stop debugging (again: hide the panel)"),
        "breakpoint" => ("debug", "breakpoint on this line"),
        "debug_over" => ("debug", "step over"),
        "debug_into" => ("debug", "step into"),
        "debug_out" => ("debug", "step out"),
        other => ("other", other),
    };
    (group, words.to_string())
}

pub(crate) fn key_label(mods: &str, key: &str) -> String {
    let key = match key {
        "left" => "←".to_string(),
        "right" => "→".into(),
        "up" => "↑".into(),
        "down" => "↓".into(),
        "return" => "Enter".into(),
        "escape" => "Esc".into(),
        "equal" => "=".into(),
        "minus" => "-".into(),
        // GDK's name for Shift+Tab.
        "tab" | "iso_left_tab" => "Tab".into(),
        "bracketleft" => "[".into(),
        "bracketright" => "]".into(),
        "plus" | "kp_add" => "+".into(),
        "kp_subtract" => "-".into(),
        "comma" => ",".into(),
        "period" => ".".into(),
        "slash" => "/".into(),
        "semicolon" => ";".into(),
        "apostrophe" => "'".into(),
        "grave" => "`".into(),
        "backslash" => "\\".into(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        // GDK names function keys f1…f35.
        k if k.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok()) => k.to_uppercase(),
        k => k.to_string(),
    };
    // By chars: a bind's modifiers come from vvim.lua and may not be ASCII.
    let capital = |m: &str| m.chars().take(1).flat_map(char::to_uppercase).chain(m.chars().skip(1)).collect::<String>();
    let mods: Vec<String> = mods.split('+').filter(|m| !m.is_empty()).map(capital).collect();
    if mods.is_empty() { key } else { format!("{}+{key}", mods.join("+")) }
}

const GROUPS: &[&str] = &["workspaces", "tiles", "files", "run", "code", "view", "debug", "browser", "other", "file tree", "mouse", "popups", "vim"];

impl Keys {
    pub fn new(s: &Settings) -> Keys {
        // (group, words, [(mods, key)]): binds with the same words share a row.
        type Merged = Vec<(&'static str, String, Vec<(String, String)>)>;
        let mut merged: Merged = Vec::new();
        for b in &s.binds {
            if b.action == "none" {
                continue;
            }
            let (group, mut words) = describe(&b.action);
            if b.action.starts_with("workspace_") {
                words = "workspace 1–10".into();
            }
            match merged.iter_mut().find(|m| m.0 == group && m.1 == words) {
                Some(m) => m.2.push((b.mods.clone(), b.key.clone())),
                None => merged.push((group, words, vec![(b.mods.clone(), b.key.clone())])),
            }
        }
        let mut rows: Vec<(&'static str, String, String)> = merged
            .into_iter()
            .map(|(group, words, keys)| {
                let same_mods = keys.iter().all(|k| k.0 == keys[0].0);
                let label = if words == "workspace 1–10" && keys.len() > 3 {
                    format!("{} … {}", key_label(&keys[0].0, &keys[0].1), key_label(&keys[keys.len() - 1].0, &keys[keys.len() - 1].1))
                } else if same_mods && keys.len() > 1 && keys.iter().all(|k| matches!(k.1.as_str(), "left" | "right" | "up" | "down")) {
                    let mods = key_label(&keys[0].0, "");
                    format!("{}{}", mods.trim_end_matches('+').to_string() + "+", keys.iter().map(|k| key_label("", &k.1)).collect::<Vec<_>>().join(" "))
                } else {
                    // "Alt+F / Alt+P": "Alt+F P" read as a chord (Alt+F, then P).
                    keys.iter().map(|k| key_label(&k.0, &k.1)).collect::<Vec<_>>().join(" / ")
                };
                (group, label, words)
            })
            .collect();
        for (group, key, words) in [
            ("file tree", "j k", "move"),
            ("file tree", "Enter  l", "open"),
            ("file tree", "v", "open in a split"),
            ("file tree", "h", "close folder"),
            ("file tree", "a  A", "new file / folder"),
            ("file tree", "r  W", "refresh / collapse all"),
            ("code", "F12  Shift+F12", "definition / references"),
            ("code", "F2", "rename symbol"),
            ("code", "Ctrl+.  Ctrl+Shift+I", "code actions / format"),
            ("code", "Ctrl+S", "save"),
            ("mouse", "right click", "menu: files in the tree, code in a tile"),
            ("popups", "Esc", "close any popup"),
            ("popups", "↑ ↓  Ctrl+N Ctrl+P", "move in a list"),
            ("vim", "/  :", "search / command (message line)"),
            ("vim", "Ctrl+W h j k l", "focus tile"),
        ] {
            rows.push((group, key.into(), words.into()));
        }
        rows.sort_by_key(|r| GROUPS.iter().position(|g| *g == r.0).unwrap_or(99));
        Keys { query: String::new(), top: 0, rows, file: String::new() }
    }

    fn shown(&self) -> Vec<&(&'static str, String, String)> {
        let q = self.query.to_lowercase();
        self.rows.iter().filter(|r| q.is_empty() || r.1.to_lowercase().contains(&q) || r.2.to_lowercase().contains(&q) || r.0.contains(&q)).collect()
    }

    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        let mut sel = self.top;
        if list_move(&mut sel, self.shown().len(), key, state) {
            self.top = sel;
        } else if edit_query(&mut self.query, key, state) {
            self.top = 0;
        }
        Outcome::Keep
    }

    /// Returns the "change keys in settings" button (design 003), as item 0.
    pub fn draw(&self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        if crate::chrome::popups003(s) {
            return self.draw003(cr, s, dim, r);
        }
        let head = Header { tag: "keys", tag_colour: s.color("colors.keys_tag"), extra: &[], context: "VVIM's keys; Vim's own keys are Vim's", key: "Alt+K" };
        let body = shell(cr, s, dim, r, &head, &[("rebind:", "Settings › keybinds, or vvim.bind in vvim.lua"), ("Esc", "close")]);
        search(cr, s, Rect { h: 48.0, ..body }, &self.query, s.color("colors.keys_tag"), ("", ""));
        let list = Rect { y: body.y + 72.0, h: body.h - 72.0, ..body };
        let shown = self.shown();
        boxed(cr, s, list, "keys", Some(&format!("{} keys", shown.len())));
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let row_h = 26.0;
        let mut y = list.y + 18.0;
        let mut group = "";
        let key_w = list.w * 0.38;
        for row in shown.into_iter().skip(self.top) {
            if y + row_h > list.y + list.h - 12.0 {
                break;
            }
            if row.0 != group {
                group = row.0;
                if y > list.y + 20.0 {
                    y += 6.0;
                }
                text(cr, &layout, &f, group, s.color("colors.name_tag"), list.x + 20.0, (y, row_h));
                y += row_h;
            }
            // Cut to the box: a narrow tile would run them past its edge.
            clipped(cr, &layout, &bold, &row.1, s.color("colors.fg"), list.x + 36.0, (y, row_h), key_w - 8.0);
            clipped(cr, &layout, &f, &row.2, s.color("colors.bar_text"), list.x + 36.0 + key_w, (y, row_h), list.w - 56.0 - key_w);
            y += row_h;
        }
        Vec::new()
    }

    /// Design 003: the field holds the count; groups flow down columns of ~340 px, the action
    /// first and its keys right-aligned in its column, so a key stays near its action; one
    /// way out at the bottom, "change keys in settings".
    fn draw003(&self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        let head = Header { tag: "keys", tag_colour: s.color("colors.keys_tag"), extra: &[], context: &self.file, key: "Alt+K" };
        let body = shell(cr, s, dim, r, &head, &[]);
        let shown = self.shown();
        let count = format!("{} actions", shown.len());
        search(cr, s, Rect { h: 34.0, ..body }, &self.query, s.color("colors.keys_tag"), ("search keys or actions…", &count));
        let button_y = body.y + body.h - 30.0;
        let list = Rect { y: body.y + 46.0, h: (button_y - 12.0 - body.y - 46.0).max(0.0), ..body };
        let layout = pangocairo::functions::create_layout(cr);
        let f = font(s, false);
        let row_h = 26.0;
        let inner = list.w - 16.0;
        let cols = (inner / 340.0).floor().clamp(1.0, 3.0);
        let col_w = (inner - (cols - 1.0) * 32.0) / cols;
        let (top, bottom) = (list.y + 4.0, list.y + list.h);
        let (mut col, mut y, mut group) = (0.0, top, "");
        let code = code_font(s);
        for row in shown.into_iter().skip(self.top) {
            let new_group = row.0 != group;
            let need = if new_group { row_h * 2.0 + 10.0 } else { row_h };
            if y + need > bottom {
                col += 1.0;
                y = top;
                if col >= cols {
                    break;
                }
            }
            let x = list.x + 8.0 + col * (col_w + 32.0);
            if new_group {
                group = row.0;
                if y > top {
                    y += 10.0;
                }
                caps(cr, s, &layout, group, x, (y, row_h));
                y += row_h;
            }
            let kw = width(&layout, &code, &row.1).min(col_w * 0.6);
            clipped(cr, &layout, &code, &row.1, s.color("colors.fg"), x + col_w - kw, (y, row_h), kw);
            clipped(cr, &layout, &f, &row.2, s.color("colors.fg"), x, (y, row_h), col_w - kw - 16.0);
            y += row_h;
        }
        let b = button003(cr, s, body.x, button_y, "change keys in settings", "", false, s.color("colors.fg"), boundary(s));
        vec![(b, 0)]
    }
}

/// A notebook's variables (CELL mode v), as its kernel lists them: name, type, size,
/// value. Typing filters; Enter (or a click) shows one in full in a new cell.
pub struct Variables {
    /// The notebook's buffer.
    pub buf: i64,
    pub query: String,
    selected: usize,
    top: usize,
    rows: Vec<[String; 4]>,
}

impl Variables {
    pub fn new(buf: i64, rows: Vec<[String; 4]>) -> Variables {
        Variables { buf, query: String::new(), selected: 0, top: 0, rows }
    }

    fn shown(&self) -> Vec<&[String; 4]> {
        let q = self.query.to_lowercase();
        self.rows.iter().filter(|r| r[0].to_lowercase().contains(&q) || r[1].to_lowercase().contains(&q)).collect()
    }

    /// The name Enter or a click picked.
    pub fn picked(&self) -> Option<String> {
        self.shown().get(self.selected).map(|r| r[0].clone())
    }

    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        let len = self.shown().len();
        match key {
            gdk::Key::Return | gdk::Key::KP_Enter => return Outcome::Pick("variable"),
            _ if list_move(&mut self.selected, len, key, state) => {}
            _ if edit_query(&mut self.query, key, state) => {
                self.selected = 0;
                self.top = 0;
            }
            _ => {}
        }
        Outcome::Keep
    }

    pub fn click(&mut self, i: usize) -> Outcome {
        self.selected = i;
        Outcome::Pick("variable")
    }

    pub fn draw(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        let accent = s.color("colors.focus");
        let head = Header { tag: "variables", tag_colour: accent, extra: &[], context: "the notebook's kernel, now", key: "v" };
        let body = shell(cr, s, dim, r, &head, &[("Enter", "show in full in a new cell"), ("Esc", "close")]);
        // Design 003: a real table, its column names on the first row; the count in the field.
        let table = crate::chrome::popups003(s);
        let count = format!("{} variables", self.shown().len());
        search(cr, s, Rect { h: if table { 34.0 } else { 48.0 }, ..body }, &self.query, accent, ("filter by name or type…", &count));
        let below = if table { 46.0 } else { 72.0 };
        let list = Rect { y: body.y + below, h: body.h - below, ..body };
        let row_h = 30.0;
        let head_h = if table { row_h } else { 0.0 };
        let fit = ((list.h - 32.0 - head_h) / row_h).max(1.0) as usize;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + fit {
            self.top = self.selected + 1 - fit;
        }
        let shown = self.shown();
        if !table {
            boxed(cr, s, list, "variables", Some(&count));
        }
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        scrollbar(cr, s, Rect { x: list.x + list.w - 6.0, y: list.y + 14.0, w: 3.0, h: list.h - 28.0 }, self.top, fit, shown.len());
        if shown.is_empty() {
            text(cr, &layout, &f, if self.rows.is_empty() { "no variables yet: run a cell" } else { "nothing matches" }, s.color("colors.name_tag"), list.x + 20.0, (list.y + 16.0, row_h));
        }
        // Columns: name, type, size, then the value takes the rest.
        let cols = [list.w * 0.2, list.w * 0.14, list.w * 0.1];
        if table && !shown.is_empty() {
            let mut x = list.x + 22.0;
            for (k, name) in ["name", "type", "size", "value"].into_iter().enumerate() {
                if k == 2 {
                    let w = caps(cr, s, &layout, name, -1000.0, (0.0, 0.0));
                    caps(cr, s, &layout, name, x + cols[2] - 14.0 - w, (list.y + 16.0, row_h));
                } else {
                    caps(cr, s, &layout, name, x, (list.y + 16.0, row_h));
                }
                x += cols.get(k).copied().unwrap_or(0.0);
            }
        }
        let mut hits = Vec::new();
        for (i, row) in shown.iter().enumerate().skip(self.top).take(fit) {
            let rr = Rect { x: list.x + 8.0, y: list.y + 16.0 + head_h + (i - self.top) as f64 * row_h, w: list.w - 20.0, h: row_h };
            if i == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
            }
            let band = (rr.y, rr.h);
            let mut x = rr.x + 14.0;
            for (k, w) in cols.iter().enumerate() {
                if table {
                    // Names in the code font, types in the structure colour, sizes right-aligned.
                    let code = code_font(s);
                    let colour = s.color(match k {
                        0 => "colors.fg",
                        1 => "colors.icon_folder",
                        _ => "colors.name_tag",
                    });
                    let at = if k == 2 { x + w - 14.0 - width(&layout, &code, &row[k]).min(w - 14.0) } else { x };
                    clipped(cr, &layout, &code, &row[k], colour, at, band, w - 14.0);
                } else {
                    let (face, colour) = if k == 0 { (&bold, s.color("colors.fg")) } else { (&f, s.color("colors.name_tag")) };
                    clipped(cr, &layout, face, &row[k], colour, x, band, w - 14.0);
                }
                x += w;
            }
            clipped(cr, &layout, &code_font(s), &row[3], s.color("colors.bar_text"), x, band, rr.x + rr.w - 12.0 - x);
            hits.push((rr, i));
        }
        hits
    }
}

/// The file picker (Alt+P).
pub struct Files {
    pub root: PathBuf,
    pub query: String,
    all: Vec<String>,
    /// Indices into `all` and match offsets, best first.
    matches: Vec<(usize, Vec<usize>)>,
    pub selected: usize,
    top: usize,
    pub git: HashMap<PathBuf, char>,
    /// Selected file's lines (up to a limit), line count and size.
    preview: Option<(PathBuf, Vec<String>, usize, u64)>,
    /// What Enter does: open here (Alt+P, Alt+F) or in a new tile (Alt+E).
    pub enter: OpenHow,
    /// The walk is still running on its thread (`walked` ends it).
    pub loading: bool,
}

const SKIP: &[&str] = &[".git", "node_modules", "target", "__pycache__", ".venv", "venv", ".mypy_cache", ".pytest_cache", ".ruff_cache"];
const MAX_FILES: usize = 30_000;

/// Files under `root`, relative, skipping build and VCS folders.
fn walk(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let name = e.file_name();
            if SKIP.iter().any(|s| name == *s) {
                continue;
            }
            let path = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(_) => {
                    if let Ok(rel) = path.strip_prefix(root) {
                        out.push(rel.to_string_lossy().into_owned());
                    }
                }
                Err(_) => {}
            }
            if out.len() >= MAX_FILES {
                return out;
            }
        }
    }
    out.sort();
    out
}

/// The picker's files: `root`'s relative, the workspace's other folders' as full paths
/// (joining a full path to `root` gives it back unchanged, so opening them needs nothing else).
/// shortcut: those rows show full paths, until a folder-name prefix is worth its own open path.
pub fn files_of(root: &Path, folders: &[PathBuf]) -> Vec<String> {
    let mut all = walk(root);
    for folder in folders {
        all.extend(walk(folder).into_iter().map(|rel| folder.join(rel).display().to_string()));
    }
    all
}

impl Files {
    /// Empty until `walked`: big folders take a while to walk, so it runs on a thread.
    pub fn new(root: &Path, git: HashMap<PathBuf, char>) -> Files {
        Files { root: root.to_path_buf(), query: String::new(), all: Vec::new(), matches: Vec::new(), selected: 0, top: 0, git, preview: None, enter: OpenHow::Here, loading: true }
    }

    pub fn walked(&mut self, all: Vec<String>) {
        self.all = all;
        self.loading = false;
        self.filter();
    }

    fn filter(&mut self) {
        let mut m: Vec<(i64, usize, Vec<usize>)> = self.all.iter().enumerate().filter_map(|(i, p)| fuzzy(&self.query, p).map(|(s, h)| (s, i, h))).collect();
        m.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        self.matches = m.into_iter().map(|(_, i, h)| (i, h)).collect();
        self.selected = 0;
        self.top = 0;
        self.load_preview();
    }

    pub fn summary(&self) -> String {
        let folder = self.root.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        if self.loading {
            return format!("reading {folder}…");
        }
        format!("{} matches in {folder}", self.matches.len())
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.matches.get(self.selected).map(|(i, _)| self.root.join(&self.all[*i]))
    }

    fn load_preview(&mut self) {
        self.preview = self.selected_path().map(|path| {
            let meta = std::fs::metadata(&path).ok();
            let size = meta.as_ref().map_or(0, std::fs::Metadata::len);
            // A named pipe or socket would block the read (and VVIM) until something writes to it.
            if !meta.is_some_and(|m| m.is_file()) {
                return (path, vec!["(not a regular file)".into()], 0, size);
            }
            let bytes = if size <= 1_000_000 { std::fs::read(&path).unwrap_or_default() } else { Vec::new() };
            if bytes.contains(&0) {
                return (path, vec!["(binary file)".into()], 0, size);
            }
            let text = String::from_utf8_lossy(&bytes);
            let count = text.lines().count();
            (path, text.lines().take(400).map(|l| l.replace('\t', "    ")).collect(), count, size)
        });
    }

    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        let open = |how| self.selected_path().map_or(Outcome::Keep, |p| Outcome::Open(p, how));
        // A new file: the query as a path under the root (Enter does it when nothing matches,
        // not while the walk runs: the file may exist and not be listed yet).
        let create = !self.query.trim().is_empty() && (ctrl && key == gdk::Key::n || !self.loading && self.matches.is_empty() && matches!(key, gdk::Key::Return | gdk::Key::KP_Enter));
        if create {
            return Outcome::Open(self.root.join(self.query.trim()), self.enter);
        }
        match key {
            gdk::Key::Return | gdk::Key::KP_Enter => return open(self.enter),
            gdk::Key::v if ctrl => return open(OpenHow::SplitRight),
            gdk::Key::s if ctrl => return open(OpenHow::SplitBelow),
            gdk::Key::t if ctrl => return open(OpenHow::NewWorkspace),
            _ => {}
        }
        if list_move(&mut self.selected, self.matches.len(), key, state) {
            self.load_preview();
        } else if edit_query(&mut self.query, key, state) {
            self.filter();
        }
        Outcome::Keep
    }

    pub fn click_row(&mut self, i: usize) -> Outcome {
        if self.selected == i {
            return self.selected_path().map_or(Outcome::Keep, |p| Outcome::Open(p, self.enter));
        }
        self.selected = i;
        self.load_preview();
        Outcome::Keep
    }

    /// Draws the picker; returns the file rows' rects.
    pub fn draw(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        let accent = s.color("colors.picker");
        let context = format!("in {}", short_path(&self.root));
        let (key, enter) = if self.enter == OpenHow::Here { ("Alt+P", "open") } else { ("Alt+E", "open in a new tile") };
        let head = Header { tag: "find file", tag_colour: accent, extra: &[], context: &context, key };
        let body = shell(cr, s, dim, r, &head, &[("Enter", enter), ("Ctrl+N", "new file"), ("Ctrl+V", "split right"), ("Ctrl+S", "split below"), ("Ctrl+T", "new workspace"), ("Esc", "close")]);
        // A narrow tile (vrex): the list alone; the info and preview are left out.
        // Design 003: the field spans the page and holds the count; list and preview share the
        // width under it, with no box around the list.
        let p3 = crate::chrome::popups003(s);
        let left_w = if narrow(body.w) {
            body.w
        } else if p3 {
            (body.w * 0.5).max(260.0)
        } else {
            (body.w * 0.4).clamp(260.0, 440.0)
        };
        let count = format!("{} of {} files", self.matches.len(), self.all.len());
        if p3 {
            search(cr, s, Rect { h: 34.0, ..body }, &self.query, accent, ("type a file name…", &count));
        } else {
            search(cr, s, Rect { w: left_w, h: 48.0, ..body }, &self.query, accent, ("", ""));
        }
        let (below, pad) = if p3 { (46.0, 0.0) } else { (72.0, 14.0) };
        let list = Rect { y: body.y + below, w: left_w, h: body.h - below, ..body };
        if !p3 {
            boxed(cr, s, list, "files", Some(&format!("{} / {}", self.matches.len(), self.all.len())));
        }
        let layout = pangocairo::functions::create_layout(cr);
        let f = font(s, false);
        let row_h = if p3 { 28.0 } else { 30.0 };
        let rows = ((list.h - 2.0 * pad) / row_h).max(1.0) as usize;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + rows {
            self.top = self.selected + 1 - rows;
        }
        let mut hits = Vec::new();
        if self.matches.is_empty() && !self.query.trim().is_empty() {
            let y = list.y + pad;
            let k = text(cr, &layout, &f, "Enter", s.color("colors.fg"), list.x + 22.0, (y, row_h));
            let w = text(cr, &layout, &f, " creates ", s.color("colors.name_tag"), list.x + 22.0 + k, (y, row_h));
            text(cr, &layout, &f, self.query.trim(), accent, list.x + 22.0 + k + w, (y, row_h));
        }
        for (n, (i, hits_at)) in self.matches.iter().enumerate().skip(self.top).take(rows) {
            let path = &self.all[*i];
            let y = list.y + pad + (n - self.top) as f64 * row_h;
            let rr = if p3 { Rect { x: list.x, y, w: list.w - 8.0, h: row_h } } else { Rect { x: list.x + 8.0, y, w: list.w - 16.0, h: row_h } };
            if n == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
            }
            let full = self.root.join(path);
            crate::tree::icon(cr, s, &full, false, false, rr.x + 14.0, y + row_h / 2.0);
            let name_start = path.rfind('/').map_or(0, |i| i + 1);
            let name = &path[name_start..];
            layout.set_font_description(Some(&f));
            layout.set_text(name);
            layout.set_attributes(Some(&marks(path, hits_at, name_start, accent)));
            let th = layout.pixel_size().1 as f64;
            rgb(cr, s.color("colors.fg"));
            cr.move_to(rr.x + 40.0, y + (row_h - th) / 2.0);
            pangocairo::functions::show_layout(cr, &layout);
            layout.set_attributes(None);
            if p3 {
                // Design 003: the folder follows the name in the muted code font; the git
                // letter sits at the right end.
                let nw = layout.pixel_size().0 as f64;
                let (letter, colour) = match self.git.get(&full) {
                    Some('M') => ("M", s.color("colors.modified")),
                    Some('A') => ("A", s.color("colors.added")),
                    Some('?') => ("?", s.color("colors.name_tag")),
                    _ => ("", 0),
                };
                let code = code_font(s);
                let lw = if letter.is_empty() { 0.0 } else { text(cr, &layout, &code, letter, colour, rr.x + rr.w - 18.0, (y, row_h)) + 18.0 };
                if name_start > 0 {
                    clipped(cr, &layout, &code, &format!("{}/", &path[..name_start - 1]), s.color("colors.name_tag"), rr.x + 40.0 + nw + 10.0, (y, row_h), (rr.w - 60.0 - nw - lw).max(1.0));
                }
                hits.push((rr, n));
                continue;
            }
            let folder = if name_start == 0 { "./".to_string() } else { format!("{}/", &path[..name_start - 1]) };
            let fw = width(&layout, &f, &folder).min(rr.w * 0.4);
            let _ = cr.save();
            cr.rectangle(rr.x + rr.w - 12.0 - fw, y, fw, row_h);
            cr.clip();
            text(cr, &layout, &f, &folder, s.color("colors.name_tag"), rr.x + rr.w - 12.0 - fw, (y, row_h));
            let _ = cr.restore();
            hits.push((rr, n));
        }

        // The side column would have a negative width: its box labels drew over the list.
        if narrow(body.w) {
            return hits;
        }
        let right = Rect { x: body.x + left_w + 32.0, w: body.w - left_w - 32.0, ..body };
        if p3 {
            rgb(cr, s.color("colors.gap"));
            cr.rectangle(body.x + left_w + 8.0, list.y - 4.0, 1.0, list.h + 4.0);
            let _ = cr.fill();
            self.preview003(cr, s, &layout, Rect { y: list.y, h: list.h, ..right });
            return hits;
        }
        // Design 006: one box, Telescope-like; its title carries what the info box held.
        let preview = right;
        if let Some((path, lines, count, size)) = &self.preview {
            let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok().map(when).unwrap_or_default();
            let state = match self.git.get(path) {
                Some('M') => " · modified",
                Some('A') => " · added",
                Some('?') => " · untracked",
                _ => "",
            };
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            boxed(cr, s, preview, &format!("{name} · {} · {} · {changed}{state}", plural(*count, "line"), bytes(*size)), None);
            let code = code_font(s);
            let line_h = 28.0;
            let _ = cr.save();
            cr.rectangle(preview.x + 1.0, preview.y + 1.0, preview.w - 2.0, preview.h - 2.0);
            cr.clip();
            for (i, line) in lines.iter().enumerate() {
                let y = preview.y + 16.0 + i as f64 * line_h;
                if y + line_h > preview.y + preview.h - 12.0 {
                    break;
                }
                let n = (i + 1).to_string();
                let nw = width(&layout, &code, &n);
                text(cr, &layout, &code, &n, s.color("colors.name_tag"), preview.x + 56.0 - nw, (y, line_h));
                text(cr, &layout, &code, line, s.color("colors.fg"), preview.x + 80.0, (y, line_h));
            }
            let _ = cr.restore();
        } else {
            boxed(cr, s, preview, "preview", None);
        }
        hits
    }
}

impl Files {
    /// Design 003: the preview's header line carries what the info box held (name, lines,
    /// size, git state); the file's first lines follow under a hairline.
    fn preview003(&self, cr: &Context, s: &Settings, layout: &pango::Layout, r: Rect) {
        let f = font(s, true);
        let muted = s.color("colors.name_tag");
        let Some((path, lines, count, size)) = &self.preview else {
            heading(cr, s, layout, Rect { h: 1.0, ..r }, "preview", None);
            return;
        };
        let band = (r.y, 30.0);
        crate::tree::icon(cr, s, path, false, false, r.x + 8.0, r.y + 15.0);
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let (state, colour) = match self.git.get(path) {
            Some('M') => (" · modified", s.color("colors.modified")),
            Some('A') => (" · added", s.color("colors.added")),
            Some('?') => (" · untracked", muted),
            _ => ("", muted),
        };
        let facts = format!("{} · {}", plural(*count, "line"), bytes(*size));
        let code = code_font(s);
        let sw = width(layout, &code, state);
        let fw = width(layout, &code, &facts);
        text(cr, layout, &code, state, colour, r.x + r.w - sw, band);
        text(cr, layout, &code, &facts, muted, r.x + r.w - sw - fw, band);
        clipped(cr, layout, &f, &name, s.color("colors.fg"), r.x + 26.0, band, r.w - sw - fw - 40.0);
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(r.x, r.y + 38.0, r.w, 1.0);
        let _ = cr.fill();
        let line_h = 22.0;
        let _ = cr.save();
        cr.rectangle(r.x, r.y + 39.0, r.w, r.h - 39.0);
        cr.clip();
        for (i, line) in lines.iter().enumerate() {
            let y = r.y + 46.0 + i as f64 * line_h;
            if y + line_h > r.y + r.h {
                break;
            }
            let n = (i + 1).to_string();
            let nw = width(layout, &code, &n);
            text(cr, layout, &code, &n, muted, r.x + 28.0 - nw, (y, line_h));
            text(cr, layout, &code, line, s.color("colors.fg"), r.x + 44.0, (y, line_h));
        }
        let _ = cr.restore();
    }
}

/// Change folder (Alt+O, Alt+D): folders under `base` plus recent ones, for the current
/// workspace only.
pub struct Folder {
    base: PathBuf,
    /// The workspace's folder; `None` for a new workspace.
    now: Option<PathBuf>,
    /// `1 code`: the workspace's number and name.
    workspace: String,
    pub query: String,
    recent: Vec<(PathBuf, u64)>,
    all: Vec<PathBuf>,
    /// Shown rows: folder, label, when it was last used (recent rows), match offsets.
    rows: Vec<(PathBuf, String, Option<u64>, Vec<usize>)>,
    pub selected: usize,
    top: usize,
    /// The selected folder's entries (name, is a folder), folders first.
    inside: Vec<(String, bool)>,
}

const MAX_FOLDERS: usize = 5_000;
const FOLDER_DEPTH: usize = 4;

/// Folders under `root` up to `FOLDER_DEPTH` deep, skipping hidden, build and VCS ones.
fn folders(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let name = e.file_name();
            if name.to_string_lossy().starts_with('.') || SKIP.iter().any(|s| name == *s) || !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            if depth + 1 < FOLDER_DEPTH {
                stack.push((e.path(), depth + 1));
            }
            out.push(e.path());
            if out.len() >= MAX_FOLDERS {
                out.sort();
                return out;
            }
        }
    }
    out.sort();
    out
}

/// `recent` file lines: `<unix seconds>\t<path>`, newest first.
pub fn read_recent(text: &str) -> Vec<(PathBuf, u64)> {
    text.lines().filter_map(|l| l.split_once('\t')).filter_map(|(t, p)| Some((PathBuf::from(p), t.parse().ok()?))).collect()
}

/// `recent` with `path` moved to the top at `now`, at most 30 entries.
pub fn add_recent(text: &str, path: &Path, now: u64) -> String {
    let mut out = format!("{now}\t{}\n", path.display());
    for (p, t) in read_recent(text).into_iter().filter(|(p, _)| p != path).take(29) {
        out += &format!("{t}\t{}\n", p.display());
    }
    out
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `just now`, `5m ago`, `2h ago`, `yesterday`, `4d ago`.
fn ago(secs: u64) -> String {
    match secs {
        s if s < 60 => "just now".into(),
        s if s < 3600 => format!("{}m ago", s / 60),
        s if s < 86_400 => format!("{}h ago", s / 3600),
        s if s < 2 * 86_400 => "yesterday".into(),
        s => format!("{}d ago", s / 86_400),
    }
}

impl Folder {
    /// `now`: the workspace's folder; the search starts in its parent, or at home.
    pub fn new(now: Option<&Path>, workspace: String, recent: Vec<(PathBuf, u64)>) -> Folder {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"));
        let base = now.map_or(home, |n| n.parent().unwrap_or(n).to_path_buf());
        let recent = recent.into_iter().filter(|(p, _)| Some(p.as_path()) != now && p.is_dir()).collect();
        let mut f = Folder { base: PathBuf::new(), now: now.map(Path::to_path_buf), workspace, query: String::new(), recent, all: Vec::new(), rows: Vec::new(), selected: 0, top: 0, inside: Vec::new() };
        f.go(base);
        f
    }

    fn go(&mut self, base: PathBuf) {
        self.all = folders(&base);
        self.base = base;
        self.query.clear();
        self.filter();
    }

    fn label(&self, path: &Path) -> String {
        match path.strip_prefix(&self.base) {
            // The base itself (home, in the recent list) has no relative name.
            Ok(rel) if !rel.as_os_str().is_empty() => rel.display().to_string(),
            _ => short_path(path),
        }
    }

    fn filter(&mut self) {
        let matched = |f: &Folder, p: &Path| {
            let label = f.label(p);
            fuzzy(&f.query, &label).map(|(score, hits)| (score, label, hits))
        };
        let mut rows: Vec<_> = self.recent.iter().filter_map(|(p, t)| matched(self, p).map(|(_, l, h)| (p.clone(), l, Some(*t), h))).collect();
        let mut rest: Vec<_> = self.all.iter().filter(|p| !self.recent.iter().any(|(r, _)| r == *p)).filter_map(|p| matched(self, p).map(|(s, l, h)| (s, p.clone(), l, h))).collect();
        rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        rows.extend(rest.into_iter().map(|(_, p, l, h)| (p, l, None, h)));
        self.rows = rows;
        self.selected = 0;
        self.top = 0;
        self.load_inside();
    }

    /// The folder Enter changes to: the selected row, else the search's folder.
    fn target(&self) -> PathBuf {
        self.rows.get(self.selected).map_or_else(|| self.base.clone(), |r| r.0.clone())
    }

    fn load_inside(&mut self) {
        let mut inside: Vec<(String, bool)> = std::fs::read_dir(self.target())
            .map(|d| d.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.file_type().is_ok_and(|t| t.is_dir()))).filter(|(n, _)| !n.starts_with('.')).collect())
            .unwrap_or_default();
        inside.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        self.inside = inside;
    }

    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        match key {
            gdk::Key::Return | gdk::Key::KP_Enter => return Outcome::Folder(self.target(), false),
            gdk::Key::t if ctrl => return Outcome::Folder(self.target(), true),
            gdk::Key::Tab => {
                if let Some(r) = self.rows.get(self.selected) {
                    self.go(r.0.clone());
                }
            }
            gdk::Key::BackSpace if self.query.is_empty() => {
                if let Some(up) = self.base.parent() {
                    self.go(up.to_path_buf());
                }
            }
            _ if list_move(&mut self.selected, self.rows.len(), key, state) => self.load_inside(),
            _ if edit_query(&mut self.query, key, state) => self.filter(),
            _ => {}
        }
        Outcome::Keep
    }

    pub fn click_row(&mut self, i: usize) -> Outcome {
        match i {
            FOLDER_HERE => return Outcome::Folder(self.target(), false),
            FOLDER_NEW => return Outcome::Folder(self.target(), true),
            _ if self.selected == i => return Outcome::Folder(self.target(), false),
            _ => {}
        }
        self.selected = i;
        self.load_inside();
        Outcome::Keep
    }

    /// Draws the popup; returns the folder rows' rects (and design 003's buttons, as
    /// `FOLDER_HERE` and `FOLDER_NEW`).
    pub fn draw(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        if crate::chrome::popups003(s) {
            return self.draw003(cr, s, dim, r);
        }
        let accent = s.color("colors.folder_tag");
        let extra = [(self.workspace.clone(), s.color("colors.run_tag"))];
        let head = Header { tag: "change folder", tag_colour: accent, extra: &extra, context: "", key: "Alt+O" };
        let body = shell(cr, s, dim, r, &head, &[("Enter", "change here"), ("Tab", "go inside"), ("Backspace", "go up"), ("Ctrl+T", "open in new workspace"), ("Esc", "close")]);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        // A narrow tile (vrex): the list alone; the info and preview are left out.
        let left_w = if narrow(body.w) { body.w } else { (body.w * 0.45).clamp(260.0, 560.0) };

        // Search: the folder searched in, dimmed, before the query.
        let sr = Rect { w: left_w, h: 48.0, ..body };
        // A long folder shrinks to its last name so the query keeps its room.
        let mut prefix = format!("{}/", short_path(&self.base).trim_end_matches('/'));
        if width(&layout, &f, &prefix) > sr.w * 0.45 {
            prefix = format!("…/{}/", self.base.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()));
        }
        {
            search_field(cr, s, sr);
            let band = (sr.y, sr.h);
            let mut x = sr.x + 20.0;
            x += text(cr, &layout, &bold, prompt(s), accent, x, band) + 14.0;
            x += text(cr, &layout, &f, &prefix, s.color("colors.name_tag"), x, band);
            x += text(cr, &layout, &f, &self.query, s.color("colors.fg"), x, band);
            rgb(cr, s.color("colors.fg"));
            cr.rectangle(x + 1.0, sr.y + sr.h / 2.0 - 9.0, 9.0, 18.0);
            let _ = cr.fill();
        }

        let list = Rect { y: body.y + 72.0, w: left_w, h: body.h - 72.0, ..body };
        boxed(cr, s, list, "folders", Some(&format!("{} / {}", self.rows.len(), self.recent.len() + self.all.len())));
        let row_h = 30.0;
        let n_recent = self.rows.iter().take_while(|r| r.2.is_some()).count();
        // Group headings take a row each: `recent` before the first row, `all` after the last recent one.
        let heading = |n: usize| (n == 0 && n_recent > 0).then_some("recent").or((n == n_recent && n < self.rows.len()).then_some("all"));
        let slots = ((list.h - 24.0) / row_h).max(2.0) as usize;
        let rows_before = |top: usize, upto: usize| (top..=upto).map(|n| 1 + heading(n).is_some() as usize).sum::<usize>();
        if self.selected < self.top {
            self.top = self.selected;
        }
        while self.top < self.selected && rows_before(self.top, self.selected) > slots {
            self.top += 1;
        }
        let now = unix_now();
        let mut hits = Vec::new();
        let mut slot = 0;
        let _ = cr.save();
        cr.rectangle(list.x, list.y + 1.0, list.w, list.h - 12.0);
        cr.clip();
        for (n, (path, label, when, at)) in self.rows.iter().enumerate().skip(self.top) {
            if slot >= slots {
                break;
            }
            if let Some(h) = heading(n) {
                text(cr, &layout, &f, h, s.color("colors.name_tag"), list.x + 24.0, (list.y + 14.0 + slot as f64 * row_h, row_h));
                slot += 1;
            }
            let y = list.y + 14.0 + slot as f64 * row_h;
            slot += 1;
            let rr = Rect { x: list.x + 8.0, y, w: list.w - 16.0, h: row_h };
            if n == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
            }
            crate::tree::icon(cr, s, path, true, false, rr.x + 14.0, y + row_h / 2.0);
            layout.set_font_description(Some(&f));
            layout.set_text(label);
            layout.set_attributes(Some(&marks(label, at, 0, accent)));
            let th = layout.pixel_size().1 as f64;
            rgb(cr, s.color("colors.fg"));
            cr.move_to(rr.x + 40.0, y + (row_h - th) / 2.0);
            pangocairo::functions::show_layout(cr, &layout);
            layout.set_attributes(None);
            if let Some(t) = when {
                let a = ago(now.saturating_sub(*t));
                text(cr, &layout, &f, &a, s.color("colors.name_tag"), rr.x + rr.w - 12.0 - width(&layout, &f, &a), (y, row_h));
            }
            hits.push((rr, n));
        }
        let _ = cr.restore();

        // The side column would have a negative width: its box labels drew over the list.
        if narrow(body.w) {
            return hits;
        }
        let right = Rect { x: body.x + left_w + 32.0, w: body.w - left_w - 32.0, ..body };
        let info = Rect { h: 134.0, ..right };
        let name = self.workspace.split_once(' ').map_or(self.workspace.as_str(), |(_, n)| n);
        let number = self.workspace.split_once(' ').map_or("", |(n, _)| n);
        boxed(cr, s, info, &format!("workspace {number} · {name}"), None);
        let target = self.target();
        let now = self.now.as_deref().map_or_else(|| "no folder yet".to_string(), short_path);
        for (i, (k, v, colour)) in [("now", now, s.color("colors.name_tag")), ("new", short_path(&target), accent)].into_iter().enumerate() {
            let y = info.y + 18.0 + i as f64 * 32.0;
            text(cr, &layout, &f, k, colour, info.x + 24.0, (y, 30.0));
            text(cr, &layout, &f, &v, s.color("colors.fg"), info.x + 94.0, (y, 30.0));
        }
        text(cr, &layout, &f, "open tiles stay open · tree and file search move", s.color("colors.name_tag"), info.x + 24.0, (info.y + 82.0, 30.0));

        let inside = Rect { y: right.y + 160.0, h: right.h - 160.0, ..right };
        let dirs = self.inside.iter().filter(|e| e.1).count();
        let count = format!("{dirs} folders · {} files", self.inside.len() - dirs);
        boxed(cr, s, inside, &format!("inside {}", self.label(&target)), Some(&count));
        let line_h = 30.0;
        for (i, (entry, dir)) in self.inside.iter().enumerate() {
            let y = inside.y + 16.0 + i as f64 * line_h;
            if y + line_h > inside.y + inside.h - 12.0 {
                break;
            }
            crate::tree::icon(cr, s, &target.join(entry), *dir, false, inside.x + 24.0, y + line_h / 2.0);
            text(cr, &layout, &f, entry, s.color("colors.fg"), inside.x + 56.0, (y, line_h));
        }
        hits
    }
}

/// Design 003's buttons on the change-folder page, as row indices no folder list reaches.
const FOLDER_HERE: usize = usize::MAX;
const FOLDER_NEW: usize = usize::MAX - 1;

impl Folder {
    /// Design 003: the field spans the page with the scope under it; the folders grouped as
    /// recent and "in <folder>" on the left; on the right what is inside the chosen one, with
    /// "open here" (primary) and "new workspace".
    fn draw003(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        let accent = s.color("colors.folder_tag");
        let context = self.now.as_deref().map_or_else(|| "no folder yet".to_string(), short_path);
        let head = Header { tag: "change folder", tag_colour: accent, extra: &[], context: &context, key: "Alt+O" };
        let body = shell(cr, s, dim, r, &head, &[]);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold, code) = (font(s, false), font(s, true), code_font(s));
        let muted = s.color("colors.name_tag");
        let sr = Rect { h: 34.0, ..body };
        let mut prefix = format!("{}/", short_path(&self.base).trim_end_matches('/'));
        if width(&layout, &code, &prefix) > sr.w * 0.45 {
            prefix = format!("…/{}/", self.base.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()));
        }
        search003(cr, s, sr, &prefix, &self.query, ("", ""));
        let small = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.85).round(), false);
        let small_bold = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.85).round(), true);
        let band = (sr.y + 38.0, 22.0);
        let mut x = body.x + 2.0;
        x += text(cr, &layout, &small, "for workspace ", muted, x, band);
        x += text(cr, &layout, &small_bold, &self.workspace, s.color("colors.fg"), x, band);
        text(cr, &layout, &small, " only", muted, x, band);
        let top = body.y + 70.0;
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(body.x - 16.0, top - 6.0, body.w + 32.0, 1.0);
        let _ = cr.fill();
        let left_w = if narrow(body.w) { body.w } else { (body.w * 0.55).max(260.0) };
        let list = Rect { y: top + 6.0, w: left_w, h: body.y + body.h - top - 6.0, ..body };

        let row_h = 28.0;
        let n_recent = self.rows.iter().take_while(|r| r.2.is_some()).count();
        let base = format!("in {}", short_path(&self.base));
        let heading = |n: usize| (n == 0 && n_recent > 0).then_some("recent").or((n == n_recent && n < self.rows.len()).then_some(base.as_str()));
        // Two group gaps of 8 px: the list keeps room for them.
        let slots = ((list.h - 16.0) / row_h).max(2.0) as usize;
        let rows_before = |top: usize, upto: usize| (top..=upto).map(|n| 1 + heading(n).is_some() as usize).sum::<usize>();
        if self.selected < self.top {
            self.top = self.selected;
        }
        while self.top < self.selected && rows_before(self.top, self.selected) > slots {
            self.top += 1;
        }
        let now = unix_now();
        let mut hits = Vec::new();
        let mut slot = 0;
        let _ = cr.save();
        cr.rectangle(list.x - 4.0, list.y, list.w + 4.0, list.h);
        cr.clip();
        for (n, (path, label, when, at)) in self.rows.iter().enumerate().skip(self.top) {
            if slot >= slots {
                break;
            }
            if let Some(h) = heading(n) {
                let y = list.y + slot as f64 * row_h + if slot > 0 { 8.0 } else { 0.0 };
                caps(cr, s, &layout, h, list.x + 2.0, (y, row_h));
                slot += 1;
            }
            let y = list.y + slot as f64 * row_h + if n >= n_recent && n_recent > 0 { 8.0 } else { 0.0 };
            slot += 1;
            let rr = Rect { x: list.x, y, w: list.w - 8.0, h: row_h };
            if n == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
            }
            crate::tree::icon(cr, s, path, true, false, rr.x + 8.0, y + row_h / 2.0);
            let a = when.map(|t| ago(now.saturating_sub(t))).unwrap_or_default();
            let aw = if a.is_empty() { 0.0 } else { width(&layout, &code, &a) + 12.0 };
            layout.set_font_description(Some(&code));
            layout.set_text(label);
            layout.set_attributes(Some(&marks(label, at, 0, accent)));
            layout.set_width(((rr.w - 40.0 - aw).max(1.0) * pango::SCALE as f64) as i32);
            layout.set_ellipsize(pango::EllipsizeMode::Start);
            let th = layout.pixel_size().1 as f64;
            rgb(cr, s.color("colors.fg"));
            cr.move_to(rr.x + 32.0, y + (row_h - th) / 2.0);
            pangocairo::functions::show_layout(cr, &layout);
            layout.set_attributes(None);
            layout.set_width(-1);
            layout.set_ellipsize(pango::EllipsizeMode::None);
            if aw > 0.0 {
                text(cr, &layout, &code, &a, muted, rr.x + rr.w - aw, (y, row_h));
            }
            hits.push((rr, n));
        }
        let _ = cr.restore();
        if narrow(body.w) {
            return hits;
        }
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(body.x + left_w + 8.0, top - 6.0, 1.0, body.y + body.h - top + 6.0);
        let _ = cr.fill();
        let right = Rect { x: body.x + left_w + 24.0, y: list.y, w: body.w - left_w - 24.0, h: list.h };
        let target = self.target();
        let band = (right.y, row_h);
        crate::tree::icon(cr, s, &target, true, false, right.x, right.y + row_h / 2.0);
        let count = plural(self.inside.len(), "item");
        let cw = width(&layout, &code, &count);
        text(cr, &layout, &code, &count, muted, right.x + right.w - cw, band);
        let name = target.file_name().map_or_else(|| short_path(&target), |n| n.to_string_lossy().into_owned());
        clipped(cr, &layout, &bold, &name, s.color("colors.fg"), right.x + 24.0, band, right.w - cw - 40.0);
        let buttons_y = right.y + right.h - 34.0;
        for (i, (entry, dir)) in self.inside.iter().enumerate() {
            let y = right.y + row_h + 4.0 + i as f64 * 26.0;
            if y + 26.0 > buttons_y - 8.0 {
                break;
            }
            crate::tree::icon(cr, s, &target.join(entry), *dir, false, right.x + 2.0, y + 13.0);
            clipped(cr, &layout, &f, entry, s.color("colors.fg"), right.x + 26.0, (y, 26.0), right.w - 30.0);
        }
        let here = button003(cr, s, right.x, buttons_y, "open here", "", true, s.color("colors.on_fill"), boundary(s));
        let new = button003(cr, s, here.x + here.w + 8.0, buttons_y, "new workspace", "", false, s.color("colors.fg"), boundary(s));
        hits.push((here, FOLDER_HERE));
        hits.push((new, FOLDER_NEW));
        hits
    }
}

/// The settings page (Alt+, and the gear): sections on the left, the section's rows on the
/// right, each with a text-drawn control. Typing searches every setting.
pub struct SettingsPage {
    pub section: usize,
    pub query: String,
    pub selected: usize,
    top: usize,
    /// The first section shown, and how many fit: the sections list scrolls on its own.
    sec_top: usize,
    sec_fit: usize,
    /// Where the sections list was drawn: the wheel over it scrolls it, not the rows.
    pub sections_box: Option<Rect>,
    /// The selected row's dropdown, while open: keys go to it.
    pub drop: Option<Dropdown>,
    /// Design 003: rows the last frame drew as segmented controls (a click picks the segment).
    segments: Vec<&'static str>,
    /// The last frame's controls drawn smaller than their click area: (hit, drawn shape, corner radius),
    /// so the hover fill takes the control's shape instead of a box around it.
    pub shapes: Vec<(Rect, Rect, f64)>,
    /// Each of `themes`' palette (`themes::strip`), for design 003's theme cards; empty draws none.
    pub strips: Vec<[u32; 5]>,
    /// Design 003: px the selected row opens by (the keys being changed), pushing the rows under it down.
    pub open: f64,
    /// The workspace's folder: where the notebook Python row looks for virtualenvs.
    pub folder: PathBuf,
    /// The first-start window: its own sections (`settings::SETUP_SECTIONS`).
    pub setup: bool,
    /// The browser's settings (`settings::WEB_SECTIONS`), opened in browser mode.
    pub web: bool,
    /// Theme names ←/→ step through on the theme row.
    pub themes: Vec<String>,
    /// One row per lazy.nvim plugin, in the plugins section (`settings::plugin_def`).
    pub plugins: Vec<&'static crate::settings::Def>,
    /// Neovim's options and keymaps (`settings::neovim_def`), reported when the page opens.
    pub neovim: Vec<&'static crate::settings::Def>,
    /// The plugins section's own search box (its bottom): installed plugins and GitHub.
    /// The settings search (top left) never asks GitHub.
    pub plugin_query: String,
    /// Keys type into the plugin search box.
    pub plugin_focus: bool,
    /// GitHub's repos for the plugin query `searched` (`settings::github_def`).
    pub found: Vec<&'static crate::settings::Def>,
    pub searched: String,
    /// Repos (`owner/name`) whose search spec file exists: their rows show on.
    pub added: std::collections::HashSet<String>,
    /// awesome-neovim's plugins (`settings::catalog_def`) and each one's description.
    pub catalog: Vec<(&'static crate::settings::Def, String)>,
    /// The plugins page's tab.
    pub tab: Tab,
    /// Discover's category chip: 0 = all, else `categories()[chip - 1]`.
    pub chip: usize,
    /// Discover's selected card, its first row of cards shown, how many cards a row held and how
    /// many whole rows fit last frame.
    pub card: usize,
    card_top: usize,
    cols: usize,
    card_fit: usize,
    /// The plugin whose details view replaces the tab's list.
    pub details: Option<&'static crate::settings::Def>,
    /// Pictures and GitHub facts per repo (`owner/name`): the cards on screen and the details
    /// view ask for theirs (`ShotImage::Ask`); the app fetches them.
    pub info: std::collections::HashMap<String, Shot>,
    /// The repos the last frame showed: pictures of the others may be dropped.
    pub seen: Vec<String>,
    /// The details view's picture full size over the page (boxed popups).
    pub lightbox: bool,
    /// The details view's focused button (`detail_buttons`); ←/→ move it.
    act_focus: usize,
    /// Updates tab: lazy.nvim plugins with updates, or why the check failed; None while it runs.
    pub updates: Option<Result<Vec<String>, String>>,
    /// The Updates tab was opened: the app started the check.
    pub updates_asked: bool,
}

/// The plugins page's tabs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Installed,
    Discover,
    Updates,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Installed, Tab::Discover, Tab::Updates];
}

/// A plugin's picture (the first of its README) and GitHub's facts, fetched when first shown.
pub struct Shot {
    pub image: ShotImage,
    /// GitHub's facts (author, last update…), or why they're missing; None while loading.
    pub facts: Option<Result<crate::settings::Facts, String>>,
}

pub enum ShotImage {
    /// Opened, not fetched yet: the app starts the download.
    Ask,
    Loading,
    Missing,
    /// The picture and its cached file (a click opens it in a tile).
    Image(gtk4::cairo::ImageSurface, PathBuf),
}

/// One keybinds-section row per action (`bind.<action>`), its words from `describe`.
fn bind_rows() -> &'static [&'static crate::settings::Def] {
    static ROWS: std::sync::OnceLock<Vec<&'static crate::settings::Def>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        let workspaces = (1..=10).map(|n| format!("workspace_{n}"));
        crate::settings::ACTIONS
            .iter()
            .filter(|a| **a != "none")
            .map(|a| a.to_string())
            .chain(workspaces)
            .map(|a| {
                let (group, mut words) = describe(&a);
                if let Some(dir) = a.rsplit('_').next().filter(|d| ["left", "right", "up", "down"].contains(d)) {
                    words = format!("{words} {dir}");
                }
                let key: &'static str = Box::leak(format!("bind.{a}").into_boxed_str());
                let def = crate::settings::Def { key, kind: crate::settings::Kind::Text, default: "", label: Box::leak(words.into_boxed_str()), help: group };
                &*Box::leak(Box::new(def))
            })
            .collect()
    })
}

/// Width of the `◀` end of a `◀ value ▶` control.
const ARROW_W: f64 = 36.0;

/// Steps for a number setting: fine for small ranges (line height, dim), else whole px.
fn step(min: f64, max: f64) -> f64 {
    if max - min <= 3.0 { 0.05 } else { 1.0 }
}

/// `v` on the step grid, without float noise (1.7500000000000002 → 1.75).
fn snap(v: f64, step: f64) -> f64 {
    ((v / step).round() * step * 100.0).round() / 100.0
}

fn shown_num(n: f64, step: f64) -> String {
    if step < 1.0 { format!("{n:.2}") } else { format!("{n:.0}") }
}

impl SettingsPage {
    pub fn new(themes: Vec<String>, plugins: Vec<&'static crate::settings::Def>) -> SettingsPage {
        SettingsPage { section: 0, query: String::new(), selected: 0, top: 0, sec_top: 0, sec_fit: usize::MAX, sections_box: None, drop: None, segments: Vec::new(), shapes: Vec::new(), strips: Vec::new(), open: 0.0, folder: std::env::current_dir().unwrap_or_default(), setup: false, web: false, themes, plugins, neovim: Vec::new(), plugin_query: String::new(), plugin_focus: false, found: Vec::new(), searched: String::new(), added: Default::default(), catalog: Vec::new(), tab: Tab::Installed, chip: 0, card: 0, card_top: 0, cols: 1, card_fit: usize::MAX, details: None, info: Default::default(), seen: Vec::new(), lightbox: false, act_focus: 0, updates: None, updates_asked: false }
    }

    pub fn setup(themes: Vec<String>, plugins: Vec<&'static crate::settings::Def>) -> SettingsPage {
        SettingsPage { setup: true, ..SettingsPage::new(themes, plugins) }
    }

    pub fn web(themes: Vec<String>, plugins: Vec<&'static crate::settings::Def>) -> SettingsPage {
        SettingsPage { web: true, ..SettingsPage::new(themes, plugins) }
    }

    pub(crate) fn sections(&self) -> &'static [&'static str] {
        if self.web {
            crate::settings::WEB_SECTIONS
        } else if self.setup {
            crate::settings::SETUP_SECTIONS
        } else {
            crate::settings::SECTIONS
        }
    }

    fn section_of(&self, key: &str) -> Option<&'static str> {
        if self.web {
            crate::settings::web_section(key)
        } else if self.setup {
            crate::settings::setup_section(key)
        } else {
            (!key.starts_with("browser.")).then(|| crate::settings::section(key))
        }
    }

    /// The rows shown: the section's settings, or every match of the search.
    pub fn rows(&self) -> Vec<&'static crate::settings::Def> {
        let q = search_words(&self.query);
        let found = |d: &&crate::settings::Def| search_rank(d, &q).is_some();
        let here = self.sections()[self.section];
        if self.plugin_box() && !self.plugin_query.trim().is_empty() {
            let pq = self.plugin_query.trim().to_lowercase();
            return self.plugins.iter().copied().filter(|d| d.label.to_lowercase().contains(&pq)).collect();
        }
        let mut rows: Vec<&'static crate::settings::Def> = crate::settings::DEFS
            .iter()
            .chain(self.plugins.iter().copied())
            .chain(self.neovim.iter().copied())
            .chain(bind_rows().iter().copied())
            .filter(|d| crate::settings::applies(d.key, crate::chrome::VREX.get()))
            // Each plugin row's switch shows its place in this list: the list itself would say it twice (vvim.lua keeps it).
            .filter(|d| !(q.is_empty() && d.key == "plugins.off"))
            .filter(|d| self.section_of(d.key).is_some_and(|sec| if q.is_empty() { sec == here } else { found(d) }))
            .collect();
        // A page's rows come in its named groups (a stable sort keeps their order); vrex heads them, the default rice only indents.
        if q.is_empty() && !self.setup && !self.web {
            // A dependent row follows its parent; the rest keep DEFS' order within their group.
            let at = |key: &str| rows.iter().position(|r| r.key == key).unwrap_or(usize::MAX);
            let keys: Vec<(usize, usize, bool)> = rows
                .iter()
                .map(|d| {
                    let (g, parent) = crate::settings::group(d.key);
                    let parent = parent.filter(|p| at(p) != usize::MAX);
                    (crate::settings::GROUPS.iter().position(|x| *x == g).unwrap_or(usize::MAX), at(parent.unwrap_or(d.key)), parent.is_some())
                })
                .collect();
            let mut order: Vec<usize> = (0..rows.len()).collect();
            order.sort_by_key(|&i| keys[i]);
            rows = order.into_iter().map(|i| rows[i]).collect();
        } else if !q.is_empty() {
            rows.sort_by_key(|d| search_rank(d, &q));
        }
        rows
    }

    /// A repo lazy.nvim already has: it shows as its plugin row, not as a Discover card.
    fn known(&self, d: &crate::settings::Def) -> bool {
        let name = d.label.rsplit('/').next();
        // lazy.nvim runs the plugins but has no row of its own.
        name == Some("lazy.nvim") || self.plugins.iter().any(|p| name == Some(p.label))
    }

    /// The catalog's categories (awesome-neovim's headings), in its order.
    pub fn categories(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for (d, _) in &self.catalog {
            let c = crate::settings::catalog_category(d);
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    /// Discover's cards: the catalog's plugins lazy.nvim lacks (in the chosen category,
    /// matching the search), then GitHub's for the search; each with its one-line description.
    pub fn cards(&self) -> Vec<(&'static crate::settings::Def, String)> {
        let pq = self.plugin_query.trim().to_lowercase();
        let chip = self.chip.checked_sub(1).and_then(|i| self.categories().get(i).copied());
        let mut out: Vec<(&'static crate::settings::Def, String)> = self
            .catalog
            .iter()
            .filter(|(d, _)| !self.known(d) && chip.is_none_or(|c| crate::settings::catalog_category(d) == c))
            .filter(|(d, about)| pq.is_empty() || [d.label, d.help, about].iter().any(|t| t.to_lowercase().contains(&pq)))
            .map(|(d, about)| (*d, about.clone()))
            .collect();
        if !pq.is_empty() {
            let listed = |d: &&crate::settings::Def| self.catalog.iter().any(|(c, _)| std::ptr::eq(*c, *d));
            out.extend(self.found.iter().filter(|d| !self.known(d) && !listed(d)).map(|d| (*d, d.help.split_once(" · ").map_or("", |(_, about)| about).to_string())));
        }
        out
    }

    /// The GitHub repo behind a plugin row: its own for catalog and search rows, the catalog's
    /// same-named one for a plugin lazy.nvim has.
    pub fn repo_of(&self, d: &crate::settings::Def) -> Option<&'static str> {
        if let Some(repo) = d.key.strip_prefix("github:") {
            return Some(repo);
        }
        let name = d.key.strip_prefix("plugin:")?;
        self.catalog.iter().find(|(c, _)| c.label.rsplit('/').next() == Some(name)).map(|(c, _)| c.label)
    }

    /// The details view's picture file, once fetched.
    fn shot_file(&self) -> Option<PathBuf> {
        let repo = self.repo_of(self.details?)?;
        match &self.info.get(repo)?.image {
            ShotImage::Image(_, path) => Some(path.clone()),
            _ => None,
        }
    }

    /// Opens the details view of plugin `d` (no view for a plugin with no GitHub repo known).
    fn show_details(&mut self, d: &'static crate::settings::Def) {
        if let Some(repo) = self.repo_of(d) {
            self.info.entry(repo.to_string()).or_insert(Shot { image: ShotImage::Ask, facts: None });
            self.details = Some(d);
            self.act_focus = 0;
        }
    }

    /// Whether `d` is installed: lazy.nvim has it, or VVIM wrote its spec (it installs on the next start).
    fn installed(&self, d: &crate::settings::Def) -> bool {
        self.known(d) || self.repo_of(d).is_some_and(|r| self.added.contains(r))
    }

    /// The plugins section, not the settings search, is shown: it has its plugin search box.
    pub fn plugin_box(&self) -> bool {
        self.query.is_empty() && self.sections()[self.section] == "plugins"
    }

    /// A plugin row's value is in `plugins.off`, so that row locks with it.
    fn locked(s: &Settings, d: &crate::settings::Def) -> bool {
        s.locked.contains(d.key) || crate::settings::off_list(d.key).is_some_and(|(list, _)| s.locked.contains(list)) || d.key.strip_prefix("bind.").is_some_and(|a| s.bind_locked.contains(a))
    }

    fn on(&self, s: &Settings, d: &crate::settings::Def) -> bool {
        if let Some(repo) = d.key.strip_prefix("github:") {
            return self.added.contains(repo);
        }
        crate::settings::off_list(d.key).map_or_else(|| s.flag(d.key), |(list, name)| s.listed_on(list, name))
    }

    fn change(&self, s: &Settings, d: &crate::settings::Def, delta: f64) -> Outcome {
        use crate::settings::{Kind, Val};
        if Self::locked(s, d) || d.key.starts_with("bind.") {
            return Outcome::Keep;
        }
        if let Some((list, name)) = crate::settings::off_list(d.key) {
            return Outcome::Set(list, s.toggle_listed(list, name));
        }
        if d.key.starts_with("github:") {
            return Outcome::Set(d.key, Val::Bool(!self.on(s, d)));
        }
        if d.key == "theme" && !self.themes.is_empty() {
            let i = self.themes.iter().position(|t| t == s.text("theme")).unwrap_or(0) as isize;
            let next = (i + if delta < 0.0 { -1 } else { 1 }).rem_euclid(self.themes.len() as isize) as usize;
            return Outcome::Set(d.key, Val::Text(self.themes[next].clone()));
        }
        match d.kind {
            Kind::Bool => Outcome::Set(d.key, Val::Bool(!s.flag(d.key))),
            Kind::Number { min, max } => {
                let st = step(min, max);
                let v = snap(s.num(d.key) + delta * st, st);
                Outcome::Set(d.key, Val::Num(v.clamp(min, max)))
            }
            Kind::Choice(options) => {
                let i = options.iter().position(|o| *o == s.text(d.key)).unwrap_or(0) as isize;
                let next = (i + if delta < 0.0 { -1 } else { 1 }).rem_euclid(options.len() as isize);
                Outcome::Set(d.key, Val::Text(options[next as usize].into()))
            }
            _ => Outcome::Keep,
        }
    }

    /// The dropdown for a row; `None` for rows without one (switches, sliders, colours).
    fn dropdown(&self, s: &Settings, d: &crate::settings::Def) -> Option<Dropdown> {
        use crate::settings::Kind;
        if matches!(d.kind, Kind::Bool | Kind::Number { .. } | Kind::Color) {
            return None;
        }
        let value = |v: &str, label: &str| (Opt::Value(v.into()), label.to_string());
        let current = s.text(d.key).to_string();
        let (mut multi, mut free, mut fonts) = (false, true, false);
        let mut options: Vec<(Opt, String)> = match d.kind {
            _ if d.key == "theme" => {
                free = false;
                self.themes.iter().map(|t| value(t, t)).collect()
            }
            Kind::Choice(o) => {
                free = false;
                o.iter().map(|v| value(v, v)).collect()
            }
            Kind::Font { mono } => {
                fonts = true;
                font_families(mono).iter().map(|f| value(f, f)).collect()
            }
            Kind::Folder => vec![(Opt::Browse(Pick::Folder), "choose a folder…".into())],
            Kind::Path => vec![(Opt::Browse(Pick::File), "choose a file…".into()), (Opt::Browse(Pick::Folder), "choose a folder…".into())],
            Kind::List => {
                multi = true;
                let mut names: Vec<(Opt, String)> = match d.key {
                    "browser.blocklists" => crate::settings::KNOWN_BLOCKLISTS.iter().map(|(url, name)| value(url, name)).collect(),
                    _ => self.plugins.iter().filter_map(|p| crate::settings::off_list(p.key).filter(|(list, _)| *list == d.key)).map(|(_, n)| value(n, n)).collect(),
                };
                for listed in current.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                    if !names.iter().any(|(o, _)| *o == Opt::Value(listed.into())) {
                        names.push(value(listed, listed));
                    }
                }
                names
            }
            _ => Vec::new(),
        };
        match d.key {
            "notebook.python" => {
                options.push(value("", "auto: the Python Alt+R uses, the first with Jupyter"));
                options.extend(vvim_core::python::candidates(&self.folder, None).iter().map(|p| value(&p.to_string_lossy(), &p.to_string_lossy())));
            }
            "browser.home" => options.push(value("", "blank page, search bar ready")),
            "share.import_vscode" => {
                let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
                options.extend(crate::vscode::EXTENSION_DIRS.iter().filter(|dir| home.join(dir).is_dir()).map(|dir| value(&format!("~/{dir}"), &format!("~/{dir}"))));
            }
            _ => {}
        }
        // A free row with nothing to offer opens with its text, to edit it.
        let query = if d.kind == Kind::Text && options.is_empty() { current.clone() } else { String::new() };
        if !multi {
            for v in [current.as_str(), d.default] {
                if !v.is_empty() && !options.iter().any(|(o, _)| *o == Opt::Value(v.into())) {
                    options.push(value(v, v));
                }
            }
        }
        let swatches = if d.key == "theme" { self.themes.iter().cloned().zip(self.strips.iter().copied()).collect() } else { Vec::new() };
        let mut drop = Dropdown { key: d.key, options, multi, free, query, selected: 0, top: 0, fonts, swatches };
        drop.selected = drop.shown().iter().position(|(o, _)| *o == Opt::Value(current.clone())).unwrap_or(0);
        Some(drop)
    }

    /// Opens a row's picker: its dropdown, the colour picker, or a step for the rest.
    fn open(&mut self, s: &Settings, d: &'static crate::settings::Def) -> Outcome {
        if d.kind == crate::settings::Kind::Color {
            return Outcome::Browse(d.key, Pick::Color);
        }
        match self.dropdown(s, d) {
            Some(drop) => {
                self.drop = Some(drop);
                Outcome::Keep
            }
            None => self.change(s, d, 1.0),
        }
    }

    /// Rows with a fixed set of values: drawn `◀ value ▶`, stepped by arrows.
    fn steps(&self, d: &crate::settings::Def) -> bool {
        matches!(d.kind, crate::settings::Kind::Choice(_)) || d.key == "theme" && !self.themes.is_empty()
    }

    fn current(s: &Settings, d: &crate::settings::Def) -> String {
        if let Some(action) = d.key.strip_prefix("bind.") {
            return s.combo_of(action).and_then(|c| crate::settings::split_combo(&c)).map_or_else(|| "none".into(), |(m, k)| key_label(&m, &k));
        }
        match d.kind {
            crate::settings::Kind::Color => format!("#{:06x}", s.color(d.key)),
            _ => s.text(d.key).to_string(),
        }
    }

    pub fn key(&mut self, s: &Settings, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        if let Some(drop) = &mut self.drop {
            let (outcome, close) = drop.key(s, key, state);
            if close {
                self.drop = None;
            }
            return self.picked(outcome);
        }
        if self.plugin_box()
            && let Some(outcome) = self.market_key(s, key, state)
        {
            return outcome;
        }
        let rows = self.rows();
        let row = rows.get(self.selected).copied();
        match key {
            gdk::Key::Up if self.plugin_box() && self.selected == 0 => self.plugin_focus = true,
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab => {
                let back = key == gdk::Key::ISO_Left_Tab || state.contains(gdk::ModifierType::SHIFT_MASK);
                self.section = (self.section as isize + if back { -1 } else { 1 }).rem_euclid(self.sections().len() as isize) as usize;
                self.show_section();
                self.query.clear();
                self.plugin_query.clear();
                self.plugin_focus = false;
                self.selected = 0;
                self.top = 0;
            }
            gdk::Key::F2 if !self.web => {
                self.setup = !self.setup;
                self.section = 0;
                self.sec_top = 0;
                self.query.clear();
                self.plugin_query.clear();
                self.plugin_focus = false;
                self.selected = 0;
                self.top = 0;
            }
            gdk::Key::Left | gdk::Key::Right => return row.map_or(Outcome::Keep, |d| self.change(s, d, if key == gdk::Key::Left { -1.0 } else { 1.0 })),
            // The setup's welcome and done have no rows: Enter is their main button.
            gdk::Key::Return | gdk::Key::KP_Enter if self.setup && self.sections()[self.section] == "welcome" => return Outcome::Close,
            gdk::Key::Return | gdk::Key::KP_Enter if self.setup && self.sections()[self.section] == "done" => return Outcome::Pick("setup_folder"),
            // The keys step's cards are chosen with the arrows; Enter goes on, as Next.
            gdk::Key::Return | gdk::Key::KP_Enter if self.setup && self.sections()[self.section] == "keys" => self.go_section(self.section + 1),
            // Ctrl+Enter switches a switch or a plugin row (installs a found one) without opening anything.
            gdk::Key::Return | gdk::Key::KP_Enter if state.contains(gdk::ModifierType::CONTROL_MASK) => match row {
                Some(d) if self.repo_of(d).is_some() => return self.act(s, d, 0),
                Some(d) if d.kind == crate::settings::Kind::Bool => return self.change(s, d, 1.0),
                _ => {}
            },
            // A plugin row: Enter opens its details, Space switches it.
            gdk::Key::Return | gdk::Key::KP_Enter if let Some(d) = row.filter(|d| self.repo_of(d).is_some()) => self.show_details(d),
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space if self.query.is_empty() || key != gdk::Key::space => match row {
                Some(d) if Self::locked(s, d) => {}
                Some(d) if d.key.starts_with("bind.") => return Outcome::Rebind(&d.key[5..]),
                Some(d) => return self.open(s, d),
                None => {}
            },
            _ if list_move(&mut self.selected, rows.len(), key, state) => {}
            // The setup has no search field to type into.
            _ if !self.setup && edit_query(&mut self.query, key, state) => {
                self.selected = 0;
                self.top = 0;
            }
            _ => {}
        }
        Outcome::Keep
    }

    /// The plugins page's keys before the rows' (`None`: the Installed tab's rows, or the
    /// page's Tab / F2, take it). Typing searches the plugins; Ctrl+Tab changes the tab and
    /// Ctrl+←/→ Discover's category.
    fn market_key(&mut self, s: &Settings, key: gdk::Key, state: gdk::ModifierType) -> Option<Outcome> {
        use gdk::Key as K;
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
        if self.lightbox {
            self.lightbox = false;
            return Some(Outcome::Keep);
        }
        if let Some(d) = self.details {
            return Some(match key {
                K::Escape | K::BackSpace => {
                    self.details = None;
                    Outcome::Keep
                }
                K::Left => {
                    self.act_focus = self.act_focus.saturating_sub(1);
                    Outcome::Keep
                }
                K::Right => {
                    self.act_focus = (self.act_focus + 1).min(self.detail_buttons(s, d).len() - 1);
                    Outcome::Keep
                }
                K::Return | K::KP_Enter if ctrl => self.act(s, d, 0),
                K::Return | K::KP_Enter => self.detail_buttons(s, d).get(self.act_focus).map_or(Outcome::Keep, |&(_, i)| self.act(s, d, i)),
                K::space => self.act(s, d, 0),
                _ => Outcome::Keep,
            });
        }
        if ctrl && matches!(key, K::Tab | K::ISO_Left_Tab) {
            let i = Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0) as isize;
            let back = key == K::ISO_Left_Tab || shift;
            self.set_tab(Tab::ALL[(i + if back { -1 } else { 1 }).rem_euclid(3) as usize]);
            return Some(Outcome::Keep);
        }
        if ctrl && self.tab == Tab::Discover && matches!(key, K::Left | K::Right) {
            let n = self.categories().len() as isize + 1;
            self.chip = (self.chip as isize + if key == K::Left { -1 } else { 1 }).rem_euclid(n) as usize;
            self.reset_lists();
            return Some(Outcome::Keep);
        }
        if matches!(key, K::Tab | K::ISO_Left_Tab | K::F2) {
            return None;
        }
        let printable = !ctrl && key != K::space && key.to_unicode().is_some_and(|c| !c.is_control());
        if self.plugin_focus || printable {
            match key {
                K::Down | K::Return | K::KP_Enter | K::Escape if self.plugin_focus => self.plugin_focus = false,
                _ => {
                    self.plugin_focus = true;
                    if edit_query(&mut self.plugin_query, key, state) {
                        self.reset_lists();
                    }
                }
            }
            return Some(Outcome::Keep);
        }
        let len = match self.tab {
            Tab::Installed => return None,
            Tab::Discover => self.cards().len(),
            Tab::Updates => self.update_names().len() + 1,
        };
        let last = len.saturating_sub(1);
        let cols = if self.tab == Tab::Discover { self.cols.max(1) } else { 1 };
        match key {
            K::Up if self.card < cols => self.plugin_focus = true,
            K::Up => self.card -= cols,
            K::Down => self.card = (self.card + cols).min(last),
            K::Left if self.tab == Tab::Discover => self.card = self.card.saturating_sub(1),
            K::Right if self.tab == Tab::Discover => self.card = (self.card + 1).min(last),
            K::Page_Down => self.card = (self.card + cols * 3).min(last),
            K::Page_Up => self.card = self.card.saturating_sub(cols * 3),
            K::Return | K::KP_Enter if self.tab == Tab::Updates => return Some(self.update_row(self.card)),
            K::Return | K::KP_Enter if ctrl => return Some(self.cards().get(self.card).map_or(Outcome::Keep, |(d, _)| self.act(s, d, 0))),
            K::Return | K::KP_Enter => {
                if let Some((d, _)) = self.cards().get(self.card) {
                    self.show_details(d);
                }
            }
            K::space if self.tab == Tab::Discover => return Some(self.cards().get(self.card).map_or(Outcome::Keep, |(d, _)| self.act(s, d, 0))),
            _ => {}
        }
        Some(Outcome::Keep)
    }

    fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.details = None;
        self.plugin_focus = false;
        self.reset_lists();
    }

    /// The pointer's focus: a card in Discover's half-cut last row is left alone, since focusing
    /// it scrolls the grid under a pointer that has not moved off it.
    pub fn hover(&mut self, i: usize) {
        if self.tab != Tab::Discover || i / self.cols < self.card_top + self.card_fit {
            self.card = i;
        }
    }

    fn reset_lists(&mut self) {
        self.selected = 0;
        self.top = 0;
        self.card = 0;
        self.card_top = 0;
    }

    /// The Updates tab's plugins, matching the search.
    fn update_names(&self) -> Vec<String> {
        let pq = self.plugin_query.trim().to_lowercase();
        match &self.updates {
            Some(Ok(names)) => names.iter().filter(|n| n.to_lowercase().contains(&pq)).cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// Updates row `i`: 0 updates every plugin, the rest one each.
    fn update_row(&self, i: usize) -> Outcome {
        match i.checked_sub(1) {
            None if self.update_names().is_empty() => Outcome::Keep,
            None => Outcome::Update(None),
            Some(k) => self.update_names().get(k).map_or(Outcome::Keep, |n| Outcome::Update(Some(n.clone()))),
        }
    }

    /// The details view's buttons as (label, `act` index): install / remove (a plugin of your
    /// own config: on / off), README, the picture (once there is one), GitHub.
    fn detail_buttons(&self, s: &Settings, d: &'static crate::settings::Def) -> Vec<(&'static str, usize)> {
        let first = if d.key.starts_with("github:") {
            if self.installed(d) { "Remove" } else { "Install" }
        } else if self.on(s, d) {
            "Turn off"
        } else {
            "Turn on"
        };
        let mut out = vec![(first, 0), ("README", 1)];
        if self.shot_file().is_some() {
            out.push(("Open picture", 2));
        }
        out.push(("GitHub", 3));
        out
    }

    fn act(&self, s: &Settings, d: &'static crate::settings::Def, i: usize) -> Outcome {
        let Some(repo) = self.repo_of(d) else { return Outcome::Keep };
        match i {
            0 if d.key.starts_with("github:") => Outcome::Set(d.key, crate::settings::Val::Bool(!self.installed(d))),
            0 if Self::locked(s, d) => Outcome::Keep,
            0 => self.change(s, d, 1.0),
            1 => Outcome::Readme(repo.to_string()),
            2 => self.shot_file().map_or(Outcome::Keep, Outcome::OpenBeside),
            3 => Outcome::Web(format!("https://github.com/{repo}")),
            _ => Outcome::Keep,
        }
    }

    /// The wheel over the sections list, `notches` down (negative: up).
    pub fn wheel_sections(&mut self, notches: isize) {
        let max = self.sections().len().saturating_sub(self.sec_fit);
        self.sec_top = self.sec_top.saturating_add_signed(notches).min(max);
    }

    /// Design 005: the setup's steps across the top (the welcome has none), Back / Next at the
    /// bottom, and the welcome and done screens, which have no rows. `true`: the page is drawn.
    fn setup_frame(&mut self, cr: &Context, s: &Settings, right: &mut Rect, hits: &mut Vec<(Rect, SettingsHit)>) -> bool {
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let d003 = crate::chrome::popups003(s);
        let sections = self.sections();
        let step = sections[self.section];
        // vrex writes sentence case; the default rice is lower case throughout.
        let say = |t: &str| if d003 { t.to_string() } else { t.to_lowercase() };
        let (fg, muted) = (s.color("colors.fg"), s.color("colors.name_tag"));
        let button = |cr: &Context, x: f64, y: f64, label: &str, primary: bool| page_button(cr, s, x, y, label, primary);
        let button_w = |label: &str| page_button_w(cr, s, label);
        let heading = crate::chrome::frame(s, s.ui_px("popup.font_size") * 1.6, true);
        if step != "welcome" {
            let labels: Vec<String> = sections[1..].iter().enumerate().map(|(i, n)| format!("{} {}", if i + 1 < self.section { "✓".to_string() } else { (i + 1).to_string() }, say(&capitalised(n)))).collect();
            let sep = "  —  ";
            let total = labels.iter().map(|l| width(&layout, &bold, l)).sum::<f64>() + width(&layout, &f, sep) * (labels.len() - 1) as f64;
            let band = (right.y + 4.0, 32.0);
            let mut x = right.x + right.w - total - 8.0;
            for (i, l) in labels.iter().enumerate() {
                let here = i + 1 == self.section;
                let w = text(cr, &layout, if here { &bold } else { &f }, l, if here { fg } else { muted }, x, band);
                hits.push((Rect { x, y: band.0, w, h: band.1 }, SettingsHit::Section(i + 1)));
                x += w;
                if i + 1 < labels.len() {
                    x += text(cr, &layout, &f, sep, muted, x, band);
                }
            }
            right.y += 44.0;
            right.h -= 44.0;
            // Back on every step after the welcome; Next on those with rows (done has its own buttons).
            let by = right.y + right.h - 38.0;
            right.h -= 56.0;
            let back = button(cr, right.x + right.w - button_w(&say("Back")) - if step == "done" { 8.0 } else { 20.0 + button_w(&say(&format!("Next: {}", sections.get(self.section + 1).copied().unwrap_or("")))) }, by, &say("Back"), false);
            hits.push((back, SettingsHit::Section(self.section - 1)));
            if step != "done" {
                let next = say(&format!("Next: {}", sections[self.section + 1]));
                let nr = button(cr, right.x + right.w - button_w(&next) - 8.0, by, &next, true);
                hits.push((nr, SettingsHit::Section(self.section + 1)));
            }
        }
        if step == "keys" {
            // Design 005: the two ways to type as cards, each with the keys it means; the chosen
            // one edged in the text colour. Cards take the hover fill's corner radius.
            let code = code_font(s);
            let mut y = right.y + 8.0;
            text(cr, &layout, &heading, &say("How you type"), fg, right.x + 8.0, (y, 32.0));
            y += 36.0;
            text(cr, &layout, &f, "Pick what your hands already know. You can switch any time.", muted, right.x + 8.0, (y, 24.0));
            y += 40.0;
            let cards = [
                (true, "Vim keys", "Keys are commands until you start typing. Fast once learnt.", [("i", "start typing"), ("Esc", "stop typing"), ("dd", "delete the line"), ("/word", "find \"word\"")]),
                (false, "Plain keys", "You type right away, as in most editors.", [("Ctrl+S", "save"), ("Ctrl+C / V", "copy / paste"), ("Shift+arrows", "select"), ("Ctrl+F", "find")]),
            ];
            let cw = ((right.w - 24.0) / 2.0).min(420.0);
            let radius = s.num("rice.radius").min(6.0);
            for (k, (vim, name, help, keys)) in cards.iter().enumerate() {
                let c = Rect { x: right.x + 8.0 + k as f64 * (cw + 16.0), y, w: cw, h: 178.0 };
                let chosen = s.flag("editor.vim_keys") == *vim;
                rgb(cr, s.color("colors.popup_bg"));
                crate::chrome::rounded(cr, c, radius);
                let _ = cr.fill();
                rgb(cr, if chosen { fg } else { boundary(s) });
                cr.set_line_width(1.0);
                crate::chrome::rounded(cr, Rect { x: c.x + 0.5, y: c.y + 0.5, w: c.w - 1.0, h: c.h - 1.0 }, radius);
                let _ = cr.stroke();
                text(cr, &layout, &bold, &say(name), fg, c.x + 14.0, (c.y + 10.0, 26.0));
                clipped(cr, &layout, &f, help, muted, c.x + 14.0, (c.y + 36.0, 22.0), c.w - 28.0);
                for (n, (key, does)) in keys.iter().enumerate() {
                    let ky = c.y + 70.0 + n as f64 * 24.0;
                    text(cr, &layout, &code, key, fg, c.x + 14.0, (ky, 22.0));
                    text(cr, &layout, &f, does, muted, c.x + 140.0, (ky, 22.0));
                }
                hits.push((c, SettingsHit::VimKeys(*vim)));
            }
            y += 196.0;
            text(cr, &layout, &f, "Either way, the window's keys are the same: Alt+arrows move between tiles, Alt+Enter opens a terminal, Alt+K lists every key.", muted, right.x + 8.0, (y, 24.0));
            return true;
        }
        if step != "welcome" && step != "done" {
            return false;
        }
        // The welcome and done screens: a centred column.
        let col = Rect { x: right.x + (right.w - right.w.min(640.0)) / 2.0, w: right.w.min(640.0), ..*right };
        let centred = |cr: &Context, font: &pango::FontDescription, t: &str, colour: u32, y: f64| {
            text(cr, &layout, font, t, colour, col.x + (col.w - width(&layout, font, t)) / 2.0, (y, 28.0));
        };
        let rice = if s.text("rice") == "vrex" { "vrex" } else { "default" };
        let zoom = format!("{} %", s.num("ui.scale").round());
        let keys = if s.flag("editor.vim_keys") { "Vim keys" } else { "Plain keys" };
        if step == "welcome" {
            let mut y = col.y + (col.h - 360.0).max(0.0) / 2.0;
            crate::chrome::logo(cr, s, Rect { y, h: 92.0, ..col });
            y += 112.0;
            centred(cr, &heading, &say("Your versatile vim is ready"), fg, y);
            y += 34.0;
            centred(cr, &f, "It starts with the setup below. Change any of it now, or later in Settings.", muted, y);
            y += 44.0;
            centred(cr, &f, &format!("{rice} · {} · {keys} · text {zoom}", s.text("theme")), fg, y);
            y += 52.0;
            let (start, change) = (say("Start with these defaults"), say("Change them"));
            let x = col.x + (col.w - button_w(&start) - 12.0 - button_w(&change)) / 2.0;
            let sr = button(cr, x, y, &start, true);
            hits.push((sr, SettingsHit::Finish));
            let cr2 = button(cr, sr.x + sr.w + 12.0, y, &change, false);
            hits.push((cr2, SettingsHit::Section(1)));
            return true;
        }
        let mut y = col.y + 8.0;
        text(cr, &layout, &heading, &say("You're set"), fg, col.x, (y, 32.0));
        y += 36.0;
        text(cr, &layout, &f, "Open a folder to start working in it.", muted, col.x, (y, 24.0));
        y += 44.0;
        let on = self.plugins.iter().filter(|d| self.on(s, d)).count();
        let layout_name = format!("{} · tree on the {}", s.text("layout"), s.text("tree.side"));
        let plugins = format!("{on} of {} on", self.plugins.len());
        let theme = s.text("theme");
        let summary: [(&str, &str, usize); 6] = [("Frame", rice, 1), ("Theme", theme, 1), ("Text size", &zoom, 1), ("Layout", &layout_name, 2), ("Keys", keys, 3), ("Plugins", &plugins, 4)];
        for (label, value, to) in summary {
            let rr = Rect { x: col.x, y, w: col.w, h: 36.0 };
            text(cr, &layout, &f, &say(label), muted, rr.x + 10.0, (rr.y, rr.h));
            text(cr, &layout, &f, value, fg, rr.x + 170.0, (rr.y, rr.h));
            text(cr, &layout, &f, "›", muted, rr.x + rr.w - 20.0, (rr.y, rr.h));
            hits.push((rr, SettingsHit::Section(to)));
            y += 38.0;
        }
        y += 22.0;
        let fr = button(cr, col.x, y, &say("Open a folder"), true);
        hits.push((fr, SettingsHit::Folder));
        let er = button(cr, fr.x + fr.w + 12.0, y, &say("Start empty"), false);
        hits.push((er, SettingsHit::Finish));
        true
    }

    fn go_section(&mut self, i: usize) {
        self.section = i;
        self.query.clear();
        self.plugin_query.clear();
        self.selected = 0;
        self.top = 0;
    }

    /// A dropdown's pick: the sections dropdown's moves to that section, the rest set a value.
    fn picked(&mut self, outcome: Outcome) -> Outcome {
        match outcome {
            Outcome::Set(CATEGORY_PICK, crate::settings::Val::Text(v)) => {
                self.chip = self.categories().iter().position(|c| *c == v).map_or(0, |i| i + 1);
                self.reset_lists();
                Outcome::Keep
            }
            Outcome::Set(SECTION_PICK, crate::settings::Val::Text(v)) => {
                if let Some(i) = self.sections().iter().position(|n| *n == v) {
                    self.go_section(i);
                }
                Outcome::Keep
            }
            other => other,
        }
    }

    fn show_section(&mut self) {
        if self.section < self.sec_top {
            self.sec_top = self.section;
        } else if self.section >= self.sec_top + self.sec_fit {
            self.sec_top = self.section + 1 - self.sec_fit;
        }
    }

    /// A click: on a section, a row, or a row's control (`(x, width)`: where in it, for
    /// sliders and the `◀ ▶` arrows).
    pub fn click(&mut self, s: &Settings, hit: SettingsHit, (at, w): (f64, f64)) -> Outcome {
        use crate::settings::{Kind, Val};
        if let Some(drop) = &mut self.drop {
            let (outcome, close) = match hit {
                SettingsHit::Option(i) => drop.choose(s, i),
                SettingsHit::Dropdown => (Outcome::Keep, false),
                // A click elsewhere only closes it.
                _ => (Outcome::Keep, true),
            };
            if close {
                self.drop = None;
            }
            return self.picked(outcome);
        }
        self.plugin_focus = hit == SettingsHit::PluginSearch;
        if self.lightbox {
            self.lightbox = false;
            return Outcome::Keep;
        }
        match hit {
            SettingsHit::Option(_) | SettingsHit::Dropdown => Outcome::Keep,
            SettingsHit::PluginSearch => Outcome::Keep,
            SettingsHit::Sections => {
                let options = self.sections().iter().map(|name| (Opt::Value(name.to_string()), name.to_string())).collect();
                self.drop = Some(Dropdown { key: SECTION_PICK, options, multi: false, free: false, query: String::new(), selected: self.section, top: 0, fonts: false, swatches: Vec::new() });
                Outcome::Keep
            }
            SettingsHit::Section(i) => {
                self.go_section(i);
                Outcome::Keep
            }
            SettingsHit::Row(i) => {
                if let Some(d) = self.rows().get(i).copied().filter(|d| self.repo_of(d).is_some()) {
                    self.show_details(d);
                }
                self.selected = i;
                Outcome::Keep
            }
            SettingsHit::Shot => self.shot_file().map_or(Outcome::Keep, Outcome::OpenBeside),
            SettingsHit::Lightbox => {
                self.lightbox = false;
                Outcome::Keep
            }
            SettingsHit::Tab(i) => {
                self.set_tab(Tab::ALL[i.min(2)]);
                Outcome::Keep
            }
            SettingsHit::Chip(_) => {
                let options = std::iter::once("All categories").chain(self.categories()).map(|c| (Opt::Value(c.to_string()), c.to_string())).collect();
                self.drop = Some(Dropdown { key: CATEGORY_PICK, options, multi: false, free: false, query: String::new(), selected: self.chip, top: 0, fonts: false, swatches: Vec::new() });
                Outcome::Keep
            }
            SettingsHit::Card(i) => {
                self.card = i;
                if let Some((d, _)) = self.cards().get(i) {
                    self.show_details(d);
                }
                Outcome::Keep
            }
            SettingsHit::Install(i) => {
                self.card = i;
                self.cards().get(i).map_or(Outcome::Keep, |(d, _)| self.act(s, d, 0))
            }
            SettingsHit::UpdateRow(i) => {
                self.card = i;
                self.update_row(i)
            }
            SettingsHit::Back => {
                self.details = None;
                Outcome::Keep
            }
            SettingsHit::Act(i) => match self.details {
                Some(d) => {
                    self.act_focus = self.detail_buttons(s, d).iter().position(|&(_, k)| k == i).unwrap_or(0);
                    self.act(s, d, i)
                }
                None => Outcome::Keep,
            },
            SettingsHit::Theme(k) => self.themes.get(k).map_or(Outcome::Keep, |name| Outcome::Set("theme", Val::Text(name.clone()))),
            SettingsHit::AllThemes => Outcome::Pick("themes"),
            SettingsHit::Finish => Outcome::Close,
            SettingsHit::Folder => Outcome::Pick("setup_folder"),
            SettingsHit::VimKeys(on) => Outcome::Set("editor.vim_keys", Val::Bool(on)),
            SettingsHit::Control(i) => {
                self.selected = i;
                let m006 = !crate::chrome::vrex(s) && !self.setup;
                let Some(d) = self.rows().get(i).copied() else { return Outcome::Keep };
                match d.kind {
                    _ if Self::locked(s, d) => Outcome::Keep,
                    _ if d.key.starts_with("bind.") => Outcome::Rebind(&d.key[5..]),
                    Kind::Number { min, max } => {
                        let st = step(min, max);
                        let v = snap(min + (at / w).clamp(0.0, 1.0) * (max - min), st);
                        Outcome::Set(d.key, Val::Num(v.clamp(min, max)))
                    }
                    Kind::Choice(options) if self.segments.contains(&d.key) => {
                        let k = ((at / w) * options.len() as f64).floor().clamp(0.0, options.len() as f64 - 1.0) as usize;
                        Outcome::Set(d.key, Val::Text(options[k].into()))
                    }
                    // `◀ value ▶`: the arrows step, the value opens the dropdown.
                    _ if self.steps(d) && at < ARROW_W && !m006 => self.change(s, d, -1.0),
                    _ if self.steps(d) && at > w - ARROW_W && !m006 => self.change(s, d, 1.0),
                    _ => self.open(s, d),
                }
            }
        }
    }

    pub fn draw(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, SettingsHit)> {
        use crate::settings::Kind;
        let accent = s.color("colors.tools");
        let (setup, web, sections) = (self.setup, self.web, self.sections());
        let title = if self.query.is_empty() { sections[self.section].to_string() } else { "search".to_string() };
        let vrex = crate::chrome::vrex(s);
        // Design 006: the sections list already names the page; the version is in `vvim --version`.
        let (context, version) = if vrex { (title.as_str(), concat!("VVIM ", env!("CARGO_PKG_VERSION"))) } else if self.query.is_empty() { ("", "") } else { (title.as_str(), "") };
        let head = Header { tag: if web { "browser" } else if setup { "setup" } else { "settings" }, tag_colour: accent, extra: &[], context, key: version };
        let mut hints = vec![("", "changes apply now · kept in state.lua · vvim.lua wins"), ("Tab", if setup { "next step" } else { "next section" })];
        if !web {
            hints.push(("F2", if setup { "settings" } else { "setup again" }));
        }
        hints.push(("Esc", if setup { "done" } else { "close" }));
        // Design 006 (the default rice's settings; the setup keeps its own): no header or footer,
        // the tag on the search box, the code font, a label column and drawn controls.
        let m006 = !vrex && !setup;
        let body = if m006 {
            backdrop(cr, s, dim, r);
            Rect { x: r.x + 18.0, y: r.y + 24.0, w: r.w - 36.0, h: r.h - 42.0 }
        } else {
            shell(cr, s, dim, r, &head, &hints)
        };
        let layout = pangocairo::functions::create_layout(cr);
        let px = s.ui_px("popup.font_size");
        let mono = |px: f64, b: bool| {
            let mut m = pango::FontDescription::from_string(&format!("{} {px}px", s.text("code.font")));
            if b {
                m.set_weight(pango::Weight::Bold);
            }
            m
        };
        let (f, bold) = if m006 { (mono(px, false), mono(px, true)) } else { (font(s, false), font(s, true)) };
        let small = if m006 { mono(px - 1.5, false) } else { crate::chrome::frame(s, px - 1.5, false) };
        let left_w = if m006 { 220.0 } else { (body.w * 0.26).clamp(200.0, 320.0) };
        let mut hits = Vec::new();
        let d003 = crate::chrome::popups003(s);
        let radius = s.num("rice.radius");
        // The selected row: one fill, no bar on its side (design 006).
        let selected = |cr: &Context, rr: Rect| {
            rgb(cr, s.color("colors.select"));
            if vrex {
                crate::chrome::rounded(cr, rr, radius);
                let _ = cr.fill();
                return;
            }
            crate::chrome::select_fill(cr, rr, radius, s.color("colors.select"));
        };

        // A narrow tile (vrex) shows the rows only; Tab still goes through the sections.
        let narrow = narrow(body.w) || setup;
        let left_w = if narrow { 0.0 } else { left_w };
        // The tile grew wide while the sections dropdown was open: the column replaces it.
        if !narrow && self.drop.as_ref().is_some_and(|d| d.key == SECTION_PICK) {
            self.drop = None;
        }
        if narrow {
            self.sections_box = None;
        } else {
            let sr = Rect { w: left_w, h: 48.0, ..body };
            if d003 {
                // Design 003: a quiet search row over a hairline, at the top of the categories.
                let band = (sr.y, 40.0);
                let muted = s.color("colors.name_tag");
                let pw = text(cr, &layout, &code_font(s), "❯", muted, sr.x + 18.0, band);
                let tx = sr.x + 30.0 + pw;
                let tw = if self.query.is_empty() {
                    text(cr, &layout, &f, "search settings", muted, tx, band);
                    0.0
                } else {
                    text(cr, &layout, &f, &self.query, s.color("colors.fg"), tx, band)
                };
                rgb(cr, s.color("colors.fg"));
                cr.rectangle(tx + tw, band.0 + 12.0, 1.5, 16.0);
                let _ = cr.fill();
                rgb(cr, s.color("colors.gap"));
                cr.rectangle(sr.x + 8.0, sr.y + 44.0, sr.w - 16.0, 1.0);
                let _ = cr.fill();
            } else if m006 {
                let sb = Rect { h: 40.0, ..sr };
                boxed(cr, s, sb, "", None);
                tag006(cr, s, &layout, &bold, if web { "browser" } else { "settings" }, accent, (sb.x, sb.y));
                let band = (sb.y + 10.0, 30.0);
                let pw = text(cr, &layout, &f, "❯", s.color("colors.picker"), sb.x + 14.0, band);
                let tx = sb.x + 24.0 + pw;
                let tw = if self.query.is_empty() {
                    text(cr, &layout, &f, "Search settings", s.color("colors.name_tag"), tx, band);
                    0.0
                } else {
                    text(cr, &layout, &f, &self.query, s.color("colors.fg"), tx, band)
                };
                if !self.query.is_empty() {
                    rgb(cr, s.color("colors.fg"));
                    cr.rectangle(tx + tw + 2.0, band.0 + band.1 / 2.0 - 8.0, 8.0, 16.0);
                    let _ = cr.fill();
                }
            } else if self.query.is_empty() {
                search_field(cr, s, sr);
                let band = (sr.y, sr.h);
                let pw = text(cr, &layout, &bold, prompt(s), accent, sr.x + 20.0, band);
                text(cr, &layout, &f, "search settings", s.color("colors.name_tag"), sr.x + 34.0 + pw, band);
            } else {
                search(cr, s, sr, &self.query, accent, ("", ""));
            }
            let below = if d003 { 52.0 } else if m006 { 54.0 } else { 72.0 };
            let list = Rect { y: body.y + below, w: left_w, h: body.h - below, ..body };
            let row_h = if m006 { 28.0 } else { 32.0 };
            let top_pad = if m006 { 8.0 } else { 16.0 };
            if !vrex {
                boxed(cr, s, list, if m006 { "" } else if setup { "make it yours" } else if web { "browser" } else { "sections" }, None);
            }
            self.sections_box = Some(list);
            // vrex groups the main page's sections under look / work / system labels.
            let grouped = vrex && !setup && !web;
            self.sec_fit = (((list.h - 32.0) / row_h) as usize).saturating_sub(if grouped { 3 } else { 0 }).max(1);
            self.sec_top = self.sec_top.min(sections.len().saturating_sub(self.sec_fit));
            scrollbar(cr, s, Rect { x: list.x + list.w - 6.0, y: list.y + 14.0, w: 3.0, h: list.h - 28.0 }, self.sec_top, self.sec_fit, sections.len());
            let mut labels = 0.0;
            let mut group = "";
            for (i, name) in sections.iter().enumerate().skip(self.sec_top).take(self.sec_fit) {
                if grouped && crate::settings::section_group(name) != group {
                    group = crate::settings::section_group(name);
                    let y = list.y + top_pad + (i - self.sec_top) as f64 * row_h + labels;
                    if d003 {
                        caps(cr, s, &layout, group, list.x + 18.0, (y + 4.0, row_h));
                    } else {
                        text(cr, &layout, &f, group, s.color("colors.name_tag"), list.x + 18.0, (y, row_h));
                    }
                    labels += row_h;
                }
                let rr = if m006 { Rect { x: list.x + 1.0, y: list.y + top_pad + (i - self.sec_top) as f64 * row_h, w: list.w - 2.0, h: row_h } } else { Rect { x: list.x + 8.0, y: list.y + 16.0 + (i - self.sec_top) as f64 * row_h + labels, w: list.w - 16.0, h: row_h } };
                if i == self.section && self.query.is_empty() {
                    selected(cr, rr);
                }
                let label_x = if d003 && grouped {
                    section_tile(cr, s, &layout, name, Rect { x: rr.x + 10.0, y: rr.y + (rr.h - 20.0) / 2.0, w: 20.0, h: 20.0 });
                    rr.x + 40.0
                } else {
                    rr.x + 18.0
                };
                let ink = if m006 && (i != self.section || !self.query.is_empty()) { s.color("colors.bar_text") } else { s.color("colors.fg") };
                // Bold goes with the fill: a search shows no section as the current one.
                let current = i == self.section && (self.query.is_empty() || !m006);
                text(cr, &layout, if current { &bold } else { &f }, name, ink, if m006 { rr.x + 13.0 } else { label_x }, (rr.y, rr.h));
                hits.push((rr, SettingsHit::Section(i)));
            }
        }
        let gutter = if narrow { 0.0 } else if m006 { 14.0 } else { 32.0 };
        if d003 && !narrow {
            // Design 003: the categories are a column of their own.
            rgb(cr, s.color("colors.gap"));
            cr.rectangle(body.x + left_w + gutter / 2.0, r.y, 1.0, r.h);
            let _ = cr.fill();
        }
        let mut right = Rect { x: body.x + left_w + gutter, w: body.w - left_w - gutter, ..body };
        let rows = self.rows();
        if setup && self.setup_frame(cr, s, &mut right, &mut hits) {
            return hits;
        }
        if self.plugin_box() {
            self.seen.clear();
            if self.lightbox && self.shot_file().is_some() {
                self.draw_lightbox(cr, s, r, &mut hits);
                return hits;
            }
            self.lightbox = false;
            let category = self.market_head(cr, s, &mut right, &mut hits);
            if self.details.is_some() || self.tab != Tab::Installed {
                let _ = cr.save();
                cr.rectangle(right.x, right.y, right.w, right.h);
                cr.clip();
                match self.details {
                    Some(d) => self.draw_details(cr, s, d, right, &mut hits),
                    None if self.tab == Tab::Discover => self.draw_cards(cr, s, right, &mut hits),
                    None => self.draw_updates(cr, s, right, &mut hits),
                }
                let _ = cr.restore();
                if let (Some(drop), Some(anchor)) = (&mut self.drop, category) {
                    hits.extend(drop.draw(cr, s, anchor, body, anchor.w.max(280.0)));
                }
                return hits;
            }
        }
        let mut section_anchor = None;
        let count = if self.plugin_box() && !self.plugin_query.trim().is_empty() { format!("{} plugins", rows.len()) } else { format!("{} settings", rows.len()) };
        if (d003 && !narrow) || (setup && vrex) {
            // Design 003: the selected category (the setup: its step strip) already names the page; no block repeats it.
        } else if vrex {
            // Design 002 §11.2: a prompt block names the section, its count and what vvim.lua locks.
            let block = Rect { h: 44.0, ..right };
            rgb(cr, s.color("colors.project"));
            crate::chrome::rounded(cr, block, radius);
            let _ = cr.fill();
            let locked = rows.iter().filter(|d| Self::locked(s, d)).count();
            let line = if locked > 0 { format!("{title} · {count} · {locked} locked by vvim.lua") } else { format!("{title} · {count}") };
            // A narrow tile has no sections column: the `❯` opens them as a dropdown (▾ while open).
            let open = self.drop.as_ref().is_some_and(|d| d.key == SECTION_PICK);
            let mark = if narrow && open { "▾" } else { "❯" };
            let pw = text(cr, &layout, &code_font(s), mark, if narrow { accent } else { s.color("colors.bar_text") }, block.x + 16.0, (block.y, block.h));
            clipped(cr, &layout, &bold, &line, s.color("colors.fg"), block.x + 28.0 + pw, (block.y, block.h), block.w - pw - 44.0);
            if narrow {
                hits.push((block, SettingsHit::Sections));
                section_anchor = Some(block);
            }
            right.y += 52.0;
            right.h -= 52.0;
        } else if self.query.is_empty() || m006 {
            boxed(cr, s, right, "", None);
        } else {
            boxed(cr, s, right, &title, Some(&count));
        }
        // vrex rows are taller: the help wraps onto a second line instead of being cut.
        let row_h = if d003 { 70.0 } else if vrex { 78.0 } else if m006 { 58.0 } else { 64.0 };
        // Design 003, with room for its label column: named groups, dependent rows indented,
        // the help under the label, and rows as tall as they need.
        let grouped = d003 && right.w >= 380.0 + SETTINGS_LABEL_W;
        let places = if grouped { places003(s, &layout, &rows, self.query.is_empty()) } else { Vec::new() };
        // The default rice: a named group's label above its first row (user, 2026-11-21: groups
        // show as headings, not only indents); a search lists rows without them.
        let headed = if m006 && self.query.is_empty() { headed_groups(&rows) } else { Default::default() };
        let heads006: Vec<f64> = if m006 && self.query.is_empty() {
            (0..rows.len()).map(|i| {
                let g = crate::settings::group(rows[i].key).0;
                if headed.contains(g) && (i == 0 || crate::settings::group(rows[i - 1].key).0 != g) { HEAD_006 } else { 0.0 }
            }).collect()
        } else {
            vec![0.0; rows.len()]
        };
        let heights: Vec<f64> = if grouped { places.iter().map(|p| p.h).collect() } else { heads006.iter().map(|h| row_h + h).collect() };
        // The rows can shrink under the selection (Neovim reports one keymap fewer after a delete).
        self.selected = self.selected.min(rows.len().saturating_sub(1));
        let fit = if grouped || m006 {
            let avail = right.h - 24.0;
            if self.selected < self.top {
                self.top = self.selected;
            }
            // The selected row scrolls up enough to show whole.
            while self.top < self.selected && heights[self.top..=self.selected].iter().sum::<f64>() > avail {
                self.top += 1;
            }
            let mut sum = 0.0;
            // Rows that start inside the page; the last one may be cut by the clip.
            heights[self.top.min(heights.len())..]
                .iter()
                .take_while(|h| {
                    let starts = sum;
                    sum += **h;
                    starts < avail
                })
                .count()
                .max(1)
        } else {
            let fit = ((right.h - 24.0) / row_h).max(1.0) as usize;
            let keep = ((right.h - 24.0) / row_h).max(1.0) as usize;
            if self.selected < self.top {
                self.top = self.selected;
            } else if self.selected >= self.top + keep {
                self.top = self.selected + 1 - keep;
            }
            fit
        };
        scrollbar(cr, s, Rect { x: right.x + right.w - 6.0, y: right.y + 14.0, w: 3.0, h: right.h - 28.0 }, self.top, fit, rows.len());
        let _ = cr.save();
        cr.rectangle(right.x, right.y + 1.0, right.w, right.h - 12.0);
        cr.clip();
        let mut anchor = None;
        self.segments.clear();
        self.shapes.clear();
        let mut next_y = right.y + if m006 { 10.0 } else { 14.0 };
        for (i, d) in rows.iter().enumerate().skip(self.top).take(fit) {
            let below = if i > self.selected { self.open } else { 0.0 };
            let place = places.get(i);
            let rr = match place {
                Some(p) => {
                    if let Some(name) = p.head {
                        caps(cr, s, &layout, name, right.x + 26.0, (next_y + below + p.head_h - 34.0, 24.0));
                    }
                    let r = Rect { x: right.x + 8.0, y: next_y + below + p.head_h, w: right.w - 16.0, h: p.h - p.head_h };
                    next_y += p.h;
                    r
                }
                None if m006 => {
                    let head = heads006[i];
                    if head > 0.0 {
                        let g = crate::settings::group(d.key).0;
                        clipped(cr, &layout, &bold, g, s.color("colors.box_title"), right.x + 20.0, (next_y + below + head - 30.0, 22.0), right.w - 40.0);
                    }
                    let r = Rect { x: right.x + 1.0, y: next_y + below + head, w: right.w - 2.0, h: row_h };
                    next_y += row_h + head;
                    r
                }
                None => Rect { x: right.x + 8.0, y: right.y + 14.0 + (i - self.top) as f64 * row_h + below, w: right.w - 16.0, h: row_h },
            };
            // Design 006: a row that only matters under the row above it sits indented under it.
            // Only under its parent's own run of rows: a parent further up (the theme above "follow Omarchy") doesn't nest it.
            let nested = m006
                && crate::settings::group(d.key).1.is_some_and(|parent| rows[..i].iter().rev().take_while(|r| r.key == parent || crate::settings::group(r.key).1 == Some(parent)).any(|r| r.key == parent));
            // The default rice: rows under a heading sit one step in, their dependents two.
            let under_head = if headed.contains(crate::settings::group(d.key).0) { 20.0 } else { 0.0 };
            let indent = if place.is_some_and(|p| p.indent) { INDENT_003 } else if nested { 20.0 + under_head } else { under_head };
            // Targets inside the row (theme cards, "all themes"): listed after the row, so they win a click.
            let mut inner = Vec::new();
            let locked = Self::locked(s, d);
            cr.push_group();
            if i == self.selected && !self.plugin_focus {
                selected(cr, Rect { x: rr.x + indent, w: rr.w - indent, ..rr });
            } else if vrex && !d003 {
                rgb(cr, s.color("colors.gap"));
                cr.set_line_width(1.0);
                cr.set_dash(&[4.0, 4.0], 0.0);
                cr.move_to(rr.x, rr.y + rr.h - 0.5);
                cr.line_to(rr.x + rr.w, rr.y + rr.h - 0.5);
                let _ = cr.stroke();
                cr.set_dash(&[], 0.0);
            }
            // A narrow row (vrex, a narrow tile) stacks: the label, then the control in the
            // help's line, so every control keeps room to be read and clicked.
            let stack = vrex && rr.w < 380.0;
            if indent > 0.0 && !m006 {
                // The guide line down the dependent rows, under their parent's label.
                rgb(cr, s.color("colors.gap"));
                cr.rectangle(rr.x + 8.0, rr.y - 4.0, 1.0, rr.h + 4.0);
                let _ = cr.fill();
            }
            let half = !vrex && rr.w >= 2.0 * SETTINGS_LABEL_W + 60.0;
            let label_col = match (half, m006) {
                (false, _) => 0.0,
                // Design 006 drew 300 px; wider panels give the help the room (user, 2026-11-21: help was cut beside empty space).
                (true, true) => ((rr.w - 44.0) * 0.5).min(560.0),
                (true, false) => ((rr.w - 36.0) * 0.5).clamp(SETTINGS_LABEL_W, 360.0),
            };
            let label_w = if grouped { SETTINGS_LABEL_W + 12.0 - indent } else if m006 && half { label_col - indent } else { rr.w - 36.0 };
            if m006 {
                clipped(cr, &layout, &bold, d.label, s.color("colors.fg"), rr.x + 20.0 + indent, (rr.y + 9.0, 20.0), label_w);
            } else {
                clipped(cr, &layout, &f, d.label, s.color("colors.fg"), rr.x + 18.0 + indent, (rr.y + if vrex { 8.0 } else { 6.0 }, 26.0), label_w);
            }
            // One short sentence: the long help is cut off on one line (the full text is in vvim.lua).
            let mut short = crate::settings::short_help(d.key, d.help);
            // Design 003's number field shows the unit; elsewhere the help keeps it.
            let unit = crate::settings::unit(d.help);
            // Design 006: the default rice's number shows the unit after it.
            if vrex && !d003 && !unit.is_empty() {
                short = format!("{unit} · {short}");
            }
            let inert = crate::settings::inert(s, d.key);
            let help = match (locked, short.is_empty()) {
                (true, true) => "Set in vvim.lua, locked here.".to_string(),
                (true, false) => format!("{short} Set in vvim.lua, locked here."),
                (false, _) => inert.map_or(short, str::to_string),
            };
            // vrex: the control keeps the row's right 42 %, so narrow windows don't overlap it with the help.
            // Design 003: a fixed label column, the control right after it, the help under both.
            // Design 006 (default rice): the label and help in the left half, the control after them.
            let column = d003 && !stack;
            let help_w = if column { (rr.w - 36.0).min(560.0) } else if half { label_col } else if vrex { rr.w * 0.58 - 30.0 } else { rr.w * 0.58 - 18.0 };
            if let Some(p) = place {
                if d.key == "theme" {
                    inner.extend(theme_facts(cr, s, &layout, &self.themes, Rect { x: rr.x + 18.0, y: rr.y + 34.0, w: label_w, h: 20.0 }));
                } else if !p.help.is_empty() || inert.is_some() {
                    let help = if locked { format!("{} Set in vvim.lua, locked here.", p.help) } else { inert.map_or_else(|| p.help.clone(), str::to_string) };
                    wrapped(cr, &layout, &small, &help, (s.color("colors.name_tag"), rr.x + 18.0 + indent, rr.y + 32.0), label_w, 3);
                }
            } else if !stack && vrex {
                layout.set_attributes(None);
                layout.set_font_description(Some(&small));
                layout.set_text(&help);
                layout.set_width((help_w.max(1.0) * pango::SCALE as f64) as i32);
                layout.set_wrap(pango::WrapMode::WordChar);
                layout.set_ellipsize(pango::EllipsizeMode::End);
                layout.set_height(-2);
                rgb(cr, s.color("colors.name_tag"));
                cr.move_to(rr.x + 18.0, rr.y + if column { 36.0 } else { 34.0 });
                pangocairo::functions::show_layout(cr, &layout);
                layout.set_height(-1);
                layout.set_width(-1);
                layout.set_ellipsize(pango::EllipsizeMode::None);
            } else if m006 {
                clipped(cr, &layout, &small, &help, s.color("colors.name_tag"), rr.x + 20.0 + indent, (rr.y + 30.0, 18.0), label_w);
            } else if !stack {
                clipped(cr, &layout, &f, &help, s.color("colors.name_tag"), rr.x + 18.0, (rr.y + 32.0, 26.0), help_w);
            }

            // The control, right-aligned; `cap`: the widest a sized control may be.
            let band = if stack { (rr.y + 28.0, 34.0) } else if column { (rr.y + 2.0, 34.0) } else { (rr.y + (row_h - 36.0) / 2.0, 36.0) };
            let col_x = if half { rr.x + if m006 { 20.0 } else { 18.0 } + label_col + 24.0 } else { rr.x + 18.0 + SETTINGS_LABEL_W + if grouped { 24.0 } else { 0.0 } };
            let cap = if stack { rr.w - 34.0 } else if column || half { (rr.x + rr.w - 16.0 - col_x).min(360.0) } else { rr.w * 0.42 - 16.0 };
            // Where a control of width w starts: after the label column (003, 006), else right-aligned.
            let right_edge = rr.x + rr.w - 16.0;
            let start = |w: f64| if column || half { col_x } else { right_edge - w };
            // 0.48: 3.4:1 on kanagawa-dragon's popup, 3.8:1 on bbs; `boundary()`'s 0.38 measures 2.6:1 (its fix waits on the user, alpha.71).
            let edge = crate::themes::mix(s.color("colors.popup_bg"), s.color("colors.fg"), 0.48);
            let pill = |cr: &Context, label: &str, fill: u32, ink: u32| -> Rect {
                let w = width(&layout, &f, label) + 28.0;
                let c = Rect { x: start(w), y: band.0, w, h: band.1 };
                rgb(cr, fill);
                cr.rectangle(c.x, c.y, c.w, c.h);
                let _ = cr.fill();
                // Design 006: a 3.4:1 edge (as the slider's empty cells), so a control still shows on the selected row's fill.
                rgb(cr, if fill == s.color("colors.focus") { fill } else { edge });
                cr.set_line_width(1.0);
                cr.rectangle(c.x + 0.5, c.y + 0.5, c.w - 1.0, c.h - 1.0);
                let _ = cr.stroke();
                text(cr, &layout, &f, label, ink, c.x + 14.0, band);
                c
            };
            // Design 002 §10: bordered controls with no fills.
            let outlined = |cr: &Context, w: f64, colour: u32| -> Rect {
                let c = Rect { x: start(w), y: band.0 + 5.0, w, h: 26.0 };
                rgb(cr, colour);
                cr.set_line_width(1.0);
                crate::chrome::rounded(cr, Rect { x: c.x + 0.5, y: c.y + 0.5, w: c.w - 1.0, h: c.h - 1.0 }, 4.0);
                let _ = cr.stroke();
                c
            };
            let mid = (band.0 + 5.0, 26.0);
            let mut shape = None;
            let control = if locked {
                let value = match d.kind {
                    Kind::Bool => if self.on(s, d) { "on" } else { "off" }.to_string(),
                    Kind::Number { min, max } => shown_num(s.num(d.key), step(min, max)),
                    _ => Self::current(s, d),
                };
                let w = (width(&layout, &f, &value) + 56.0).min(cap);
                // vrex: the same rounded 26 px box as the editable fields, dashed.
                let c = if vrex { Rect { x: start(w), y: band.0 + 5.0, w, h: 26.0 } } else { Rect { x: start(w), y: band.0, w, h: band.1 } };
                rgb(cr, s.color("colors.box"));
                cr.set_dash(&[3.0, 3.0], 0.0);
                cr.set_line_width(1.0);
                let edge = Rect { x: c.x + 0.5, y: c.y + 0.5, w: c.w - 1.0, h: c.h - 1.0 };
                if vrex {
                    crate::chrome::rounded(cr, edge, 4.0);
                } else {
                    cr.rectangle(edge.x, edge.y, edge.w, edge.h);
                }
                let _ = cr.stroke();
                cr.set_dash(&[], 0.0);
                // Padlock: shackle arc over a small body.
                let (lx, ly) = (c.x + 16.0, c.y + c.h / 2.0);
                rgb(cr, s.color("colors.name_tag"));
                cr.set_line_width(1.5);
                cr.arc(lx + 5.0, ly - 2.0, 3.5, std::f64::consts::PI, 0.0);
                let _ = cr.stroke();
                cr.rectangle(lx, ly - 2.0, 10.0, 8.0);
                let _ = cr.fill();
                clipped(cr, &layout, &f, &value, s.color("colors.fg"), c.x + 36.0, (c.y, c.h), c.w - 50.0);
                if vrex {
                    shape = Some((c, 4.0));
                }
                Rect { y: band.0, h: band.1, ..c }
            } else {
                match d.kind {
                    _ if grouped && d.key == "theme" && self.strips.len() == self.themes.len() && !self.themes.is_empty() => {
                        let (cards, c) = theme_cards(cr, s, &self.themes, &self.strips, &Self::current(s, d), Rect { x: col_x, y: rr.y + 4.0, w: (rr.x + rr.w - 16.0 - col_x).min(560.0), h: 76.0 });
                        inner.extend(cards);
                        c
                    }
                    Kind::Choice(options) if grouped && matches!(d.key, "rice" | "rice.corners") => {
                        self.segments.push(d.key);
                        previews(cr, s, &layout, d.key, options, s.text(d.key), (col_x, rr.y + 4.0))
                    }
                    Kind::Number { min, max } if grouped => slider003(cr, s, &layout, s.num(d.key), (min, max), crate::settings::unit(d.help), (col_x, band.0, band.1)),
                    Kind::Choice(options) if d003 && segmented(options) && (options.iter().map(|o| width(&layout, &f, o)).fold(0.0, f64::max) + 24.0) * options.len() as f64 <= cap => {
                        // Design 003: 2–5 named options, all visible; the chosen one filled. When
                        // they don't fit the row, the stepper and dropdown below take over.
                        self.segments.push(d.key);
                        let seg = options.iter().map(|o| width(&layout, &f, o)).fold(0.0, f64::max) + 24.0;
                        let c = Rect { x: start(seg * options.len() as f64), y: band.0 + 3.0, w: seg * options.len() as f64, h: 28.0 };
                        let now = s.text(d.key);
                        let r6 = radius.min(6.0);
                        for (k, o) in options.iter().enumerate() {
                            let cell = Rect { x: c.x + k as f64 * seg, w: seg, ..c };
                            if *o == now {
                                rgb(cr, s.color("colors.focus"));
                                crate::chrome::rounded(cr, cell, r6);
                                let _ = cr.fill();
                            }
                            let ow = width(&layout, &f, o);
                            text(cr, &layout, &f, o, s.color(if *o == now { "colors.on_fill" } else { "colors.fg" }), cell.x + (seg - ow) / 2.0, (c.y, c.h));
                        }
                        rgb(cr, boundary(s));
                        cr.set_line_width(1.0);
                        crate::chrome::rounded(cr, Rect { x: c.x + 0.5, y: c.y + 0.5, w: c.w - 1.0, h: c.h - 1.0 }, r6);
                        let _ = cr.stroke();
                        shape = Some((c, r6));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    Kind::Number { min, max } if d003 => {
                        // Design 003: a 4 px track filled to a 16 px thumb, its number field 10 px after it.
                        let v = s.num(d.key);
                        let value = shown_num(v, step(min, max));
                        let field_w = width(&layout, &code_font(s), &value).max(28.0) + 20.0;
                        let tw = (cap - field_w - 10.0).clamp(100.0, 240.0);
                        let c = Rect { x: start(tw + 10.0 + field_w), y: band.0 + band.1 / 2.0 - 2.0, w: tw, h: 4.0 };
                        let at = c.x + ((v - min) / (max - min)).clamp(0.0, 1.0) * c.w;
                        rgb(cr, boundary(s));
                        crate::chrome::rounded(cr, c, 2.0);
                        let _ = cr.fill();
                        rgb(cr, s.color("colors.focus"));
                        crate::chrome::rounded(cr, Rect { w: at - c.x, ..c }, 2.0);
                        let _ = cr.fill();
                        cr.arc(at, c.y + 2.0, 8.0, 0.0, 2.0 * std::f64::consts::PI);
                        let _ = cr.fill();
                        let field = Rect { x: c.x + tw + 10.0, y: band.0 + 4.0, w: field_w, h: band.1 - 8.0 };
                        rgb(cr, boundary(s));
                        crate::chrome::rounded(cr, Rect { x: field.x + 0.5, y: field.y + 0.5, w: field.w - 1.0, h: field.h - 1.0 }, radius.min(6.0));
                        let _ = cr.stroke();
                        let vw = width(&layout, &code_font(s), &value);
                        text(cr, &layout, &code_font(s), &value, s.color("colors.fg"), field.x + (field.w - vw) / 2.0, (field.y, field.h));
                        // The hit area is the track (24 px tall), so a click maps along it.
                        Rect { x: c.x - 8.0, y: band.0, w: tw + 16.0, h: band.1 }
                    }
                    Kind::Choice(options) if m006 && segmented(options) && (options.iter().map(|o| width(&layout, &f, o)).fold(0.0, f64::max) + 20.0) * options.len() as f64 <= cap => {
                        // Design 006: 2–5 named options, all visible; the chosen one filled.
                        self.segments.push(d.key);
                        let seg = options.iter().map(|o| width(&layout, &f, o)).fold(0.0, f64::max) + 20.0;
                        let c = Rect { x: start(seg * options.len() as f64), y: band.0 + (band.1 - 26.0) / 2.0, w: seg * options.len() as f64, h: 26.0 };
                        let now = s.text(d.key);
                        for (k, o) in options.iter().enumerate() {
                            let cell = Rect { x: c.x + k as f64 * seg, w: seg, ..c };
                            let on = *o == now;
                            if on {
                                rgb(cr, s.color("colors.focus"));
                                cr.rectangle(cell.x, cell.y, cell.w, cell.h);
                                let _ = cr.fill();
                            }
                            let ow = width(&layout, if on { &bold } else { &f }, o);
                            text(cr, &layout, if on { &bold } else { &f }, o, s.color(if on { "colors.on_fill" } else { "colors.bar_text" }), cell.x + (seg - ow) / 2.0, (c.y, c.h));
                        }
                        rgb(cr, edge);
                        cr.set_line_width(1.0);
                        cr.rectangle(c.x + 0.5, c.y + 0.5, c.w - 1.0, c.h - 1.0);
                        let _ = cr.stroke();
                        shape = Some((c, 0.0));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    Kind::Bool if m006 => {
                        // Design 006: a switch; its knob's side and the fill say on or off, no word.
                        let on = self.on(s, d);
                        let c = Rect { x: start(64.0), y: band.0 + (band.1 - 24.0) / 2.0, w: 64.0, h: 24.0 };
                        if on {
                            rgb(cr, s.color("colors.focus"));
                            cr.rectangle(c.x, c.y, c.w, c.h);
                            let _ = cr.fill();
                        }
                        rgb(cr, if on { s.color("colors.focus") } else { edge });
                        cr.set_line_width(1.0);
                        cr.rectangle(c.x + 0.5, c.y + 0.5, c.w - 1.0, c.h - 1.0);
                        let _ = cr.stroke();
                        rgb(cr, if on { s.color("colors.on_fill") } else { edge });
                        cr.rectangle(if on { c.x + c.w - 31.0 } else { c.x + 3.0 }, c.y + 3.0, 28.0, 18.0);
                        let _ = cr.fill();
                        shape = Some((c, 0.0));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    Kind::Text | Kind::Font { .. } | Kind::Choice(_) | Kind::List | Kind::Folder | Kind::Path if m006 => {
                        // Design 006: a bordered dropdown, its value and a drawn arrow.
                        let value = if d.key == "theme" { Self::current(s, d) } else { Self::shown_value(s, d) };
                        let chev = (px * 0.7).max(8.0);
                        let w = (width(&layout, &f, &value) + 34.0 + chev).min(cap);
                        let c = Rect { x: start(w), y: band.0 + (band.1 - 26.0) / 2.0, w, h: 26.0 };
                        rgb(cr, edge);
                        cr.set_line_width(1.0);
                        cr.rectangle(c.x + 0.5, c.y + 0.5, c.w - 1.0, c.h - 1.0);
                        let _ = cr.stroke();
                        clipped(cr, &layout, &f, &value, s.color("colors.fg"), c.x + 10.0, (c.y, c.h), c.w - 24.0 - chev);
                        chevron(cr, s, c.x + c.w - 10.0, c.y + c.h / 2.0, s.color("colors.name_tag"));
                        shape = Some((c, 0.0));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    _ if vrex && self.steps(d) => {
                        let value = Self::current(s, d);
                        let c = outlined(cr, (width(&layout, &f, &value) + 2.0 * ARROW_W).max((150.0 + 2.0 * 28.0_f64).min(cap)), s.color("colors.box"));
                        let muted = s.color("colors.name_tag");
                        text(cr, &layout, &f, "‹", muted, c.x + 12.0, mid);
                        text(cr, &layout, &f, "›", muted, c.x + c.w - 18.0, mid);
                        text(cr, &layout, &f, &value, s.color("colors.fg"), c.x + (c.w - width(&layout, &f, &value)) / 2.0, mid);
                        shape = Some((c, 4.0));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    Kind::Bool if vrex => {
                        let on = self.on(s, d);
                        // A filled track with a round knob says on or off by itself: no word beside it.
                        let track = Rect { x: start(36.0), y: band.0 + band.1 / 2.0 - 10.0, w: 36.0, h: 20.0 };
                        rgb(cr, s.color(if on { "colors.focus" } else { "colors.box" }));
                        crate::chrome::rounded(cr, track, 10.0);
                        let _ = cr.fill();
                        if d003 && !on {
                            // An off switch keeps a 3:1 edge so its shape reads.
                            rgb(cr, boundary(s));
                            cr.set_line_width(1.0);
                            crate::chrome::rounded(cr, Rect { x: track.x + 0.5, y: track.y + 0.5, w: track.w - 1.0, h: track.h - 1.0 }, 9.5);
                            let _ = cr.stroke();
                        }
                        rgb(cr, s.color(if on { "colors.on_fill" } else { "colors.bar_text" }));
                        cr.arc(if on { track.x + track.w - 10.0 } else { track.x + 10.0 }, track.y + 10.0, 7.0, 0.0, 2.0 * std::f64::consts::PI);
                        let _ = cr.fill();
                        shape = Some((track, track.h / 2.0));
                        Rect { y: band.0, h: band.1, ..track }
                    }
                    Kind::Color if vrex => {
                        let c = outlined(cr, 200.0_f64.min(cap), s.color("colors.box"));
                        rgb(cr, s.color(d.key));
                        crate::chrome::rounded(cr, Rect { x: c.x + 10.0, y: c.y + 6.0, w: 14.0, h: 14.0 }, 3.0);
                        let _ = cr.fill();
                        text(cr, &layout, &code_font(s), &Self::current(s, d), s.color("colors.fg"), c.x + 32.0, mid);
                        shape = Some((c, 4.0));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    Kind::Text | Kind::Font { .. } | Kind::Choice(_) | Kind::List | Kind::Folder | Kind::Path if vrex => {
                        let value = Self::shown_value(s, d);
                        let c = outlined(cr, (width(&layout, &f, &value) + 48.0).clamp(200.0_f64.min(cap), cap), s.color(if d003 { "colors.name_tag" } else { "colors.box" }));
                        // Design 003: a font row shows its value in that font.
                        let face = match d.kind {
                            Kind::Font { .. } if d003 => pango::FontDescription::from_string(&format!("{} {}px", value, s.ui_px("popup.font_size"))),
                            _ => f.clone(),
                        };
                        clipped(cr, &layout, &face, &value, s.color("colors.fg"), c.x + 12.0, mid, c.w - 40.0);
                        chevron(cr, s, c.x + c.w - 12.0, mid.0 + mid.1 / 2.0, s.color("colors.name_tag"));
                        shape = Some((c, 4.0));
                        Rect { y: band.0, h: band.1, ..c }
                    }
                    _ if self.steps(d) => {
                        let c = pill(cr, &format!("◀  {}  ▶", Self::current(s, d)), s.color("colors.select"), s.color("colors.fg"));
                        // The arrows in the accent, over the pill's text.
                        rgb(cr, s.color("colors.select"));
                        cr.rectangle(c.x + 8.0, c.y + 4.0, ARROW_W - 12.0, c.h - 8.0);
                        cr.rectangle(c.x + c.w - ARROW_W + 4.0, c.y + 4.0, ARROW_W - 12.0, c.h - 8.0);
                        let _ = cr.fill();
                        text(cr, &layout, &bold, "◀", accent, c.x + 12.0, band);
                        text(cr, &layout, &bold, "▶", accent, c.x + c.w - ARROW_W + 8.0, band);
                        c
                    }
                    Kind::Bool if self.on(s, d) => pill(cr, "[■ on ]", s.color("colors.focus"), s.color("colors.on_fill")),
                    Kind::Bool => pill(cr, "[  off ]", s.color("colors.select"), s.color("colors.fg")),
                    Kind::Number { min, max } => {
                        let st = step(min, max);
                        let v = s.num(d.key);
                        let value = shown_num(v, st);
                        let vw = 64.0;
                        if vrex {
                            text(cr, &layout, &f, &value, s.color("colors.fg"), right_edge - width(&layout, &f, &value), band);
                        }
                        if vrex {
                            // A thin track, filled up to a round knob.
                            let c = Rect { x: right_edge - vw - (cap - vw).clamp(100.0, 220.0), y: band.0 + band.1 / 2.0 - 2.0, w: (cap - vw).clamp(100.0, 220.0), h: 4.0 };
                            let at = c.x + ((v - min) / (max - min)).clamp(0.0, 1.0) * c.w;
                            rgb(cr, s.color("colors.box"));
                            crate::chrome::rounded(cr, c, 2.0);
                            let _ = cr.fill();
                            rgb(cr, s.color("colors.focus"));
                            crate::chrome::rounded(cr, Rect { w: at - c.x, ..c }, 2.0);
                            let _ = cr.fill();
                            cr.arc(at, c.y + 2.0, 7.0, 0.0, 2.0 * std::f64::consts::PI);
                            let _ = cr.fill();
                            Rect { y: band.0, h: band.1, ..c }
                        } else {
                        let cells = if m006 { 16 } else { 20 };
                        let filled = (((v - min) / (max - min)) * cells as f64).round() as usize;
                        // Design 006: the number and its unit 10 px after the cells, which shrink to fit.
                        let shown = format!("{value} {unit}").trim_end().to_string();
                        let pitch = if m006 { 10.0 } else { ((cap - width(&layout, &f, &shown) - 10.0) / cells as f64).clamp(6.0, 12.0) };
                        let ch = 12.0;
                        let c = Rect { x: start(pitch * cells as f64 + 10.0 + vw), y: band.0 + (band.1 - ch) / 2.0, w: pitch * cells as f64, h: ch };
                        for k in 0..cells {
                            rgb(cr, if k < filled { s.color("colors.focus") } else { edge });
                            cr.rectangle(c.x + k as f64 * pitch, c.y, pitch - 2.0, c.h);
                            let _ = cr.fill();
                        }
                        text(cr, &layout, &f, &shown, s.color("colors.fg"), c.x + c.w + 8.0, band);
                        Rect { y: band.0, h: band.1, ..c }
                        }
                    }
                    // NvChad's look: a rounded swatch, then the hex.
                    Kind::Color if m006 => {
                        let hex = Self::current(s, d);
                        let w = 28.0 + width(&layout, &f, &hex);
                        let x = start(w);
                        swatch(cr, s, s.color(d.key), Rect { x, y: band.0 + (band.1 - 18.0) / 2.0, w: 18.0, h: 18.0 });
                        text(cr, &layout, &f, &hex, s.color("colors.fg"), x + 28.0, band);
                        Rect { x, y: band.0, w, h: band.1 }
                    }
                    Kind::Color => {
                        let c = pill(cr, &format!("[ {} ]", Self::current(s, d)), s.color("colors.select"), s.color("colors.fg"));
                        rgb(cr, s.color(d.key));
                        cr.rectangle(c.x - 30.0, c.y + 8.0, 20.0, c.h - 16.0);
                        let _ = cr.fill();
                        c
                    }
                    _ => {
                        // Room after the value for the arrow.
                        let c = pill(cr, &format!("{}     ", Self::shown_value(s, d)), s.color("colors.select"), s.color("colors.fg"));
                        chevron(cr, s, c.x + c.w - 14.0, c.y + c.h / 2.0, s.color("colors.fg"));
                        c
                    }
                }
            };
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(if locked || inert.is_some() { 0.6 } else { 1.0 });
            hits.push((rr, SettingsHit::Row(i)));
            hits.push((control, SettingsHit::Control(i)));
            if let Some((drawn, radius)) = shape {
                self.shapes.push((control, drawn, radius));
            }
            hits.extend(inner);
            if i == self.selected {
                anchor = Some(control);
            }
        }
        let _ = cr.restore();
        let anchor = if self.drop.as_ref().is_some_and(|d| d.key == SECTION_PICK) { section_anchor } else { anchor };
        if let (Some(drop), Some(anchor)) = (&mut self.drop, anchor) {
            hits.extend(drop.draw(cr, s, anchor, body, right.w - 16.0));
        }
        hits
    }

    /// A row's value as its control shows it: names for empty values and lists, long ones cut.
    fn shown_value(s: &Settings, d: &crate::settings::Def) -> String {
        let v = Self::current(s, d);
        let listed: Vec<&str> = v.split(',').map(str::trim).filter(|n| !n.is_empty()).collect();
        let name = |n: &str| crate::settings::KNOWN_BLOCKLISTS.iter().find(|(url, _)| *url == n).map_or(n.to_string(), |(_, name)| name.to_string());
        let shown = match (d.kind, listed.len()) {
            (crate::settings::Kind::List, 0) => "none".into(),
            (crate::settings::Kind::List, 1) => name(listed[0]),
            (crate::settings::Kind::List, n) => format!("{} +{}", name(listed[0]), n - 1),
            _ if v.is_empty() => match (d.key, d.kind) {
                ("notebook.python", _) => "auto",
                ("browser.home", _) => "blank page",
                (_, crate::settings::Kind::Folder | crate::settings::Kind::Path) => "choose…",
                _ => "none",
            }
            .into(),
            _ => v,
        };
        let chars = shown.chars().count();
        if chars > 40 { format!("…{}", shown.chars().skip(chars - 39).collect::<String>()) } else { shown }
    }
}

impl Dropdown {
    /// Under (or over) the control `anchor`, inside `body`, at most `max_w` wide.
    fn draw(&mut self, cr: &Context, s: &Settings, anchor: Rect, body: Rect, max_w: f64) -> Vec<(Rect, SettingsHit)> {
        let rows = self.shown();
        let (row_h, head_h) = (30.0, 40.0);
        let fit = rows.len().clamp(1, 10);
        let (w, h) = ((max_w * 0.6).max(anchor.w).min(max_w), head_h + fit as f64 * row_h + 8.0);
        let below = anchor.y + anchor.h + 4.0;
        let y = if below + h <= body.y + body.h { below } else { (anchor.y - 4.0 - h).max(body.y) };
        let r = Rect { x: anchor.x + anchor.w - w, y, w, h };
        let radius = if crate::chrome::vrex(s) { s.num("rice.radius") } else { 0.0 };
        if crate::chrome::vrex(s) {
            crate::chrome::soft_shadow(cr, r, radius);
        }
        crate::chrome::shape(cr, r, radius);
        back(cr, s.color("colors.popup_bg"));
        rgb(cr, s.color("colors.focus"));
        cr.set_line_width(1.0);
        crate::chrome::shape(cr, Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h - 1.0 }, radius);
        let _ = cr.stroke();

        let layout = pangocairo::functions::create_layout(cr);
        // Design 006: the default rice's settings page, this dropdown's only home, is in the code font.
        let (f, bold) = if crate::chrome::vrex(s) { (font(s, false), font(s, true)) } else { (code_font(s), { let mut b = code_font(s); b.set_weight(pango::Weight::Bold); b }) };
        let accent = s.color("colors.tools");
        let band = (r.y + 4.0, head_h - 8.0);
        let pw = text(cr, &layout, &bold, ">", accent, r.x + 14.0, band);
        let qx = r.x + 28.0 + pw;
        if self.query.is_empty() {
            let hint = if self.free { "type to filter, or your own" } else { "type to filter" };
            text(cr, &layout, &f, hint, s.color("colors.name_tag"), qx, band);
        } else {
            let qw = text(cr, &layout, &f, &self.query, s.color("colors.fg"), qx, band);
            rgb(cr, s.color("colors.fg"));
            cr.rectangle(qx + qw + 1.0, band.0 + band.1 / 2.0 - 9.0, 9.0, 18.0);
            let _ = cr.fill();
        }
        let mut hits = vec![(r, SettingsHit::Dropdown)];
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + fit {
            self.top = self.selected + 1 - fit;
        }
        let list = Rect { x: r.x, y: r.y + head_h, w: r.w, h: fit as f64 * row_h };
        scrollbar(cr, s, Rect { x: r.x + r.w - 6.0, y: list.y, w: 3.0, h: list.h }, self.top, fit, rows.len());
        // The sections dropdown isn't a setting: no value to mark.
        let current = if self.key.starts_with("vvim.") { "" } else { s.text(self.key) };
        for (i, (opt, label)) in rows.iter().enumerate().skip(self.top).take(fit) {
            let rr = Rect { x: r.x + 4.0, y: list.y + (i - self.top) as f64 * row_h, w: r.w - 12.0, h: row_h };
            if i == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
            }
            let band = (rr.y, rr.h);
            let (mark, chosen) = match opt {
                Opt::Value(v) if self.multi => (if s.listed_on(self.key, v) { "[ ] " } else { "[■] " }, false),
                Opt::Value(v) => ("", *v == current),
                Opt::Browse(_) => ("", false),
            };
            let mut x = rr.x + 14.0;
            if !mark.is_empty() {
                x += text(cr, &layout, &f, mark, accent, x, band);
            }
            let own;
            let lf = match opt {
                Opt::Value(v) if self.fonts && *v == *label => {
                    own = {
                        let mut own = f.clone();
                        own.set_family(v);
                        own
                    };
                    &own
                }
                Opt::Browse(_) => &bold,
                _ => &f,
            };
            // A theme's four colours, right-aligned: `name        ■ ■ ■ ■`.
            let strip = match opt {
                Opt::Value(v) => self.swatches.iter().find(|(n, _)| n == v).map(|(_, c)| *c),
                Opt::Browse(_) => None,
            };
            let room = if strip.is_some() { 4.0 * 18.0 + 8.0 } else { 0.0 };
            if let Some(colours) = strip {
                for (k, c) in colours[..4].iter().enumerate() {
                    swatch(cr, s, *c, Rect { x: rr.x + rr.w - 12.0 - room + 8.0 + k as f64 * 18.0, y: rr.y + (rr.h - 14.0) / 2.0, w: 14.0, h: 14.0 });
                }
            }
            let lw = clipped(cr, &layout, lf, label, if chosen { accent } else { s.color("colors.fg") }, x, band, rr.w - (x - rr.x) - 12.0 - room);
            if let Opt::Value(v) = opt
                && !label.contains(v.as_str())
            {
                let dx = x + lw + 14.0;
                clipped(cr, &layout, &f, v, s.color("colors.name_tag"), dx, band, rr.x + rr.w - 12.0 - dx);
            }
            hits.push((rr, SettingsHit::Option(i)));
        }
        hits
    }
}

impl SettingsPage {
    /// The plugins page's head: its search field, then the tabs with (Discover) the category
    /// dropdown at their right; `right` shrinks to what is under them. Returns the category
    /// control, which its open dropdown hangs from.
    fn market_head(&mut self, cr: &Context, s: &Settings, right: &mut Rect, hits: &mut Vec<(Rect, SettingsHit)>) -> Option<Rect> {
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let (fg, muted, accent) = (s.color("colors.fg"), s.color("colors.name_tag"), s.color("colors.tools"));
        let say = |t: &str| if crate::chrome::popups003(s) { t.to_string() } else { t.to_lowercase() };
        let radius = s.num("rice.radius").min(8.0);
        let pr = Rect { h: 44.0, ..*right };
        if self.plugin_focus || !self.plugin_query.is_empty() {
            search(cr, s, pr, &self.plugin_query, accent, ("", ""));
        } else {
            search_field(cr, s, pr);
            let band = (pr.y, pr.h);
            let pw = text(cr, &layout, &bold, prompt(s), accent, pr.x + 20.0, band);
            text(cr, &layout, &f, &say("Search plugins"), muted, pr.x + 34.0 + pw, band);
        }
        hits.push((pr, SettingsHit::PluginSearch));
        let counts = [Some(self.plugins.len()), (!self.catalog.is_empty()).then(|| self.cards().len()), self.updates.as_ref().and_then(|u| u.as_ref().ok()).map(Vec::len)];
        let band = (right.y + 54.0, 32.0);
        let mut x = right.x + 4.0;
        for (i, label) in ["Installed", "Discover", "Updates"].iter().enumerate() {
            let on = Tab::ALL[i] == self.tab;
            let t = counts[i].map_or_else(|| say(label), |n| format!("{} {n}", say(label)));
            let font = if on { &bold } else { &f };
            let tr = Rect { x, y: band.0, w: width(&layout, font, &t) + 28.0, h: band.1 };
            if on {
                rgb(cr, s.color("colors.select"));
                crate::chrome::rounded(cr, tr, radius);
                let _ = cr.fill();
            }
            text(cr, &layout, font, &t, if on { fg } else { muted }, x + 14.0, band);
            hits.push((tr, SettingsHit::Tab(i)));
            x += tr.w + 6.0;
        }
        right.y += 96.0;
        right.h -= 96.0;
        if self.tab != Tab::Discover || self.details.is_some() || self.catalog.is_empty() {
            return None;
        }
        // About 80 categories: a menu, not a row of chips (refine-me 4.8, a long list).
        let all = say("All categories");
        let name = self.chip.checked_sub(1).and_then(|i| self.categories().get(i).copied()).map_or(all, str::to_string);
        let w = (width(&layout, &f, &name) + 46.0).min(right.w * 0.45);
        let cr_box = Rect { x: right.x + right.w - w - 4.0, y: band.0, w, h: band.1 };
        if cr_box.x > x + 12.0 {
            field003(cr, s, cr_box);
            clipped(cr, &layout, &f, &name, fg, cr_box.x + 12.0, band, cr_box.w - 36.0);
            chevron(cr, s, cr_box.x + cr_box.w - 12.0, band.0 + band.1 / 2.0, muted);
            hits.push((cr_box, SettingsHit::Chip(usize::MAX)));
            return Some(cr_box);
        }
        None
    }

    /// A note centred in `r` (a picture not there yet, an empty list).
    fn note(cr: &Context, s: &Settings, words: &str, r: Rect) {
        let layout = pangocairo::functions::create_layout(cr);
        let small = crate::chrome::frame(s, s.ui_px("popup.font_size") - 1.5, false);
        let w = width(&layout, &small, words).min(r.w);
        clipped(cr, &layout, &small, words, s.color("colors.name_tag"), r.x + (r.w - w) / 2.0, (r.y + r.h / 2.0 - 12.0, 24.0), r.w);
    }

    /// Discover: the cards, `plugins.card_width` wide at most, each asking for its picture and
    /// facts as it comes into view.
    fn draw_cards(&mut self, cr: &Context, s: &Settings, r: Rect, hits: &mut Vec<(Rect, SettingsHit)>) {
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let small = crate::chrome::frame(s, s.ui_px("popup.font_size") - 1.5, false);
        let (fg, muted) = (s.color("colors.fg"), s.color("colors.name_tag"));
        let cards = self.cards();
        if cards.is_empty() {
            let why = if self.catalog.is_empty() { "loading the plugin catalog (awesome-neovim)…" } else { "no plugins match" };
            return Self::note(cr, s, why, Rect { h: 80.0, ..r });
        }
        let gap = 14.0;
        let cols = (((r.w - 8.0 + gap) / (s.num("plugins.card_width") + gap)).floor() as usize).max(1);
        self.cols = cols;
        let cw = (r.w - 8.0 - gap * (cols - 1) as f64) / cols as f64;
        let pic_h = (cw * 0.5).round();
        let ch = pic_h + 124.0;
        let fit = (((r.h + gap) / (ch + gap)).floor() as usize).max(1);
        self.card_fit = fit;
        self.card = self.card.min(cards.len() - 1);
        let row = self.card / cols;
        if row < self.card_top {
            self.card_top = row;
        } else if row >= self.card_top + fit {
            self.card_top = row + 1 - fit;
        }
        scrollbar(cr, s, Rect { x: r.x + r.w - 4.0, y: r.y, w: 3.0, h: r.h }, self.card_top, fit, cards.len().div_ceil(cols));
        let radius = s.num("rice.radius").min(8.0);
        let thumbs = s.flag("plugins.thumbnails");
        // One more row than fits, cut by the clip: the cue that the list goes on.
        for (k, (d, about)) in cards.iter().enumerate().skip(self.card_top * cols).take((fit + 1) * cols) {
            let (row, col) = (k / cols - self.card_top, k % cols);
            let c = Rect { x: r.x + col as f64 * (cw + gap), y: r.y + row as f64 * (ch + gap), w: cw, h: ch };
            rgb(cr, s.color("colors.popup_bg"));
            crate::chrome::rounded(cr, c, radius);
            let _ = cr.fill();
            let repo = d.label;
            if thumbs {
                self.info.entry(repo.to_string()).or_insert(Shot { image: ShotImage::Ask, facts: None });
                self.seen.push(repo.to_string());
            }
            let pic = Rect { x: c.x + 1.0, y: c.y + 1.0, w: c.w - 2.0, h: pic_h };
            let info = self.info.get(repo);
            let _ = cr.save();
            // The card's rounded top corners, square at the picture's foot.
            crate::chrome::rounded(cr, Rect { h: pic_h + radius, ..pic }, radius);
            cr.clip();
            cr.rectangle(pic.x, pic.y, pic.w, pic.h);
            cr.clip();
            rgb(cr, s.color("colors.bg"));
            let _ = cr.paint();
            match info.map(|i| &i.image) {
                Some(ShotImage::Image(img, _)) => drop(picture(cr, img, pic, true, 1.0)),
                Some(ShotImage::Missing) => Self::note(cr, s, "no picture", pic),
                Some(_) => Self::note(cr, s, "loading…", pic),
                None => Self::note(cr, s, repo, pic),
            }
            let _ = cr.restore();
            if k == self.card && !self.plugin_focus {
                lit(cr, s, c, radius);
            }
            rgb(cr, boundary(s));
            cr.set_line_width(1.0);
            crate::chrome::rounded(cr, Rect { x: c.x + 0.5, y: c.y + 0.5, w: c.w - 1.0, h: c.h - 1.0 }, radius);
            let _ = cr.stroke();
            self.shapes.push((c, c, radius));
            let (owner, name) = repo.split_once('/').unwrap_or(("", repo));
            let (tx, tw) = (c.x + 12.0, c.w - 24.0);
            let y = pic.y + pic.h + 8.0;
            clipped(cr, &layout, &bold, name, fg, tx, (y, 24.0), tw);
            clipped(cr, &layout, &small, owner, muted, tx, (y + 22.0, 20.0), tw);
            wrapped(cr, &layout, &small, about, (fg, tx, y + 44.0), tw, 2);
            let by = c.y + c.h - 38.0;
            let stars = match info.and_then(|i| i.facts.as_ref()) {
                Some(Ok(facts)) => format!("★ {}", crate::settings::stars_text(facts.stars)),
                _ => String::new(),
            };
            text(cr, &layout, &f, &stars, muted, tx, (by, 30.0));
            let added = self.installed(d);
            let label = if added { "Remove" } else { "Install" };
            // Quiet: six primaries on one screen would leave none primary (the details view has the main one).
            let br = page_button(cr, s, c.x + c.w - 12.0 - page_button_w(cr, s, label), by, label, false);
            hits.push((c, SettingsHit::Card(k)));
            hits.push((br, SettingsHit::Install(k)));
        }
    }

    /// The details view: facts, description, buttons and the large picture.
    fn draw_details(&mut self, cr: &Context, s: &Settings, d: &'static crate::settings::Def, r: Rect, hits: &mut Vec<(Rect, SettingsHit)>) {
        let layout = pangocairo::functions::create_layout(cr);
        let f = font(s, false);
        let small = crate::chrome::frame(s, s.ui_px("popup.font_size") - 1.5, false);
        let heading = crate::chrome::frame(s, s.ui_px("popup.font_size") * 1.4, true);
        let (fg, muted) = (s.color("colors.fg"), s.color("colors.name_tag"));
        let repo = self.repo_of(d).unwrap_or(d.label);
        self.seen.push(repo.to_string());
        let to = format!("‹ {}", if self.tab == Tab::Discover { "Discover" } else { "Installed" });
        let back = text(cr, &layout, &f, &to, muted, r.x + 4.0, (r.y, 26.0));
        hits.push((Rect { x: r.x, y: r.y, w: back + 8.0, h: 26.0 }, SettingsHit::Back));
        let mut y = r.y + 32.0;
        // The name alone: the facts line says who made it.
        clipped(cr, &layout, &heading, repo.rsplit('/').next().unwrap_or(repo), fg, r.x + 4.0, (y, 34.0), r.w - 8.0);
        y += 38.0;
        let info = self.info.get(repo);
        let (facts, red) = match info.and_then(|i| i.facts.as_ref()) {
            None => ("looking it up on GitHub…".to_string(), false),
            Some(Ok(facts)) => (facts.line(), facts.archived),
            Some(Err(e)) => (format!("github.com/{repo} · details unavailable ({e})"), false),
        };
        clipped(cr, &layout, &small, &facts, if red { s.color("colors.error") } else { muted }, r.x + 4.0, (y, 22.0), r.w - 8.0);
        y += 26.0;
        let about = self.catalog.iter().find(|(c, _)| c.label == repo).map_or_else(|| d.help.to_string(), |(_, a)| a.clone());
        wrapped(cr, &layout, &f, &about, (fg, r.x + 4.0, y), r.w - 8.0, 2);
        y += 52.0;
        let mut x = r.x + 4.0;
        let buttons = self.detail_buttons(s, d);
        self.act_focus = self.act_focus.min(buttons.len() - 1);
        for (n, (label, i)) in buttons.into_iter().enumerate() {
            let br = page_button(cr, s, x, y, label, i == 0);
            if n == self.act_focus {
                lit(cr, s, br, s.num("rice.radius").min(6.0));
            }
            hits.push((br, SettingsHit::Act(i)));
            x += br.w + 10.0;
        }
        y += 48.0;
        let pic = Rect { x: r.x + 4.0, y, w: r.w - 8.0, h: (r.y + r.h - y - 26.0).max(40.0) };
        match info.map(|i| &i.image) {
            Some(ShotImage::Image(img, _)) => {
                let drawn = picture(cr, img, Rect { h: pic.h + 26.0, ..pic }, false, 2.0);
                hits.push((drawn, SettingsHit::Shot));
            }
            Some(ShotImage::Missing) => drop(text(cr, &layout, &small, "no picture in its README", muted, pic.x, (pic.y, 24.0))),
            _ => drop(text(cr, &layout, &small, "loading its picture from GitHub…", muted, pic.x, (pic.y, 24.0))),
        }
    }

    /// Updates: lazy.nvim's check, one row per plugin with news and "update all" first.
    fn draw_updates(&mut self, cr: &Context, s: &Settings, r: Rect, hits: &mut Vec<(Rect, SettingsHit)>) {
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let small = crate::chrome::frame(s, s.ui_px("popup.font_size") - 1.5, false);
        let (fg, muted) = (s.color("colors.fg"), s.color("colors.name_tag"));
        let names = match &self.updates {
            None => return Self::note(cr, s, "checking for updates (lazy.nvim)…", Rect { h: 80.0, ..r }),
            Some(Err(e)) => return Self::note(cr, s, e, Rect { h: 80.0, ..r }),
            Some(Ok(_)) => self.update_names(),
        };
        if names.is_empty() {
            return Self::note(cr, s, "every plugin is up to date", Rect { h: 80.0, ..r });
        }
        let row_h = 40.0;
        let fit = ((r.h / row_h) as usize).max(1);
        let len = names.len() + 1;
        self.card = self.card.min(len - 1);
        if self.card < self.card_top {
            self.card_top = self.card;
        } else if self.card >= self.card_top + fit {
            self.card_top = self.card + 1 - fit;
        }
        scrollbar(cr, s, Rect { x: r.x + r.w - 4.0, y: r.y, w: 3.0, h: r.h }, self.card_top, fit, len);
        let all = format!("update all {}", names.len());
        for i in (self.card_top..len).take(fit) {
            let rr = Rect { x: r.x, y: r.y + (i - self.card_top) as f64 * row_h, w: r.w - 12.0, h: row_h - 4.0 };
            if i == self.card {
                rgb(cr, s.color("colors.select"));
                crate::chrome::rounded(cr, rr, s.num("rice.radius").min(8.0));
                let _ = cr.fill();
            }
            let (label, font) = if i == 0 { (all.as_str(), &bold) } else { (names[i - 1].as_str(), &f) };
            clipped(cr, &layout, font, label, fg, rr.x + 14.0, (rr.y, rr.h), rr.w - 120.0);
            // The action named on the row it would act on, not on every row.
            if i > 0 && i == self.card {
                let t = "update";
                text(cr, &layout, &small, t, muted, rr.x + rr.w - width(&layout, &small, t) - 14.0, (rr.y, rr.h));
            }
            hits.push((rr, SettingsHit::UpdateRow(i)));
        }
    }

    /// A boxed popup's picture, full size over the page; Esc or a click goes back.
    fn draw_lightbox(&self, cr: &Context, s: &Settings, r: Rect, hits: &mut Vec<(Rect, SettingsHit)>) {
        let Some(img) = self.details.and_then(|d| self.repo_of(d)).and_then(|repo| match &self.info.get(repo)?.image {
            ShotImage::Image(img, _) => Some(img),
            _ => None,
        }) else {
            return;
        };
        rgb(cr, s.color("colors.bg"));
        crate::chrome::rounded(cr, r, s.num("rice.radius"));
        let _ = cr.fill();
        let area = Rect { x: r.x + 24.0, y: r.y + 24.0, w: r.w - 48.0, h: r.h - 72.0 };
        let k = (area.w / img.width().max(1) as f64).min(area.h / img.height().max(1) as f64).min(4.0);
        let (w, h) = (img.width() as f64 * k, img.height() as f64 * k);
        picture(cr, img, Rect { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h) / 2.0, w, h }, false, 4.0);
        let layout = pangocairo::functions::create_layout(cr);
        let small = crate::chrome::frame(s, s.ui_px("popup.font_size") - 1.5, false);
        let hint = "Esc or a click goes back";
        text(cr, &layout, &small, hint, s.color("colors.name_tag"), r.x + (r.w - width(&layout, &small, hint)) / 2.0, (r.y + r.h - 40.0, 28.0));
        hits.push((r, SettingsHit::Lightbox));
    }
}

/// Keyboard focus: the pointer's hover fill (the text colour at 8 %, `App::draw`), so keys and
/// the mouse light things alike (P-2).
fn lit(cr: &Context, s: &Settings, r: Rect, radius: f64) {
    let fg = s.color("colors.fg");
    cr.set_source_rgba(((fg >> 16) & 0xff) as f64 / 255.0, ((fg >> 8) & 0xff) as f64 / 255.0, (fg & 0xff) as f64 / 255.0, 0.08);
    crate::chrome::rounded(cr, r, radius);
    let _ = cr.fill();
}

/// A settings-page button (the setup's, the plugins page's): design 003's, else `[ label ]` on a fill.
fn page_button(cr: &Context, s: &Settings, x: f64, y: f64, label: &str, primary: bool) -> Rect {
    let ink = if primary { s.color("colors.on_fill") } else { s.color("colors.fg") };
    if crate::chrome::popups003(s) {
        return button003(cr, s, x, y, label, "", primary, ink, boundary(s));
    }
    let (layout, f) = (pangocairo::functions::create_layout(cr), font(s, false));
    let t = format!("[ {label} ]");
    let br = Rect { x, y, w: width(&layout, &f, &t) + 24.0, h: 30.0 };
    rgb(cr, s.color(if primary { "colors.run_tag" } else { "colors.select" }));
    cr.rectangle(br.x, br.y, br.w, br.h);
    let _ = cr.fill();
    text(cr, &layout, &f, &t, ink, br.x + 12.0, (br.y, br.h));
    br
}

fn page_button_w(cr: &Context, s: &Settings, label: &str) -> f64 {
    if crate::chrome::popups003(s) { button003_w(cr, s, label, "") } else { width(&pangocairo::functions::create_layout(cr), &font(s, false), &format!("[ {label} ]")) + 24.0 }
}

/// `img` scaled to fit `r` (`cover`: to fill it, cut to it), at most `max` times its size;
/// returns where it was drawn.
fn picture(cr: &Context, img: &gtk4::cairo::ImageSurface, r: Rect, cover: bool, max: f64) -> Rect {
    let (iw, ih) = (img.width().max(1) as f64, img.height().max(1) as f64);
    let k = if cover { (r.w / iw).max(r.h / ih) } else { (r.w / iw).min(r.h / ih).min(max) };
    let drawn = if cover { r } else { Rect { w: iw * k, h: ih * k, ..r } };
    let _ = cr.save();
    cr.rectangle(drawn.x, drawn.y, drawn.w, drawn.h);
    cr.clip();
    cr.translate(r.x + if cover { (r.w - iw * k) / 2.0 } else { 0.0 }, r.y);
    cr.scale(k, k);
    let _ = cr.set_source_surface(img, 0.0, 0.0);
    cr.source().set_filter(gtk4::cairo::Filter::Good);
    let _ = cr.paint();
    let _ = cr.restore();
    drawn
}

/// What a click on the settings page landed on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingsHit {
    /// A narrow tile's section block: its `❯` opens the sections as a dropdown.
    Sections,
    /// A row of the open dropdown, and the rest of its box.
    Option(usize),
    Dropdown,
    /// The plugins section's search box.
    PluginSearch,
    Section(usize),
    Row(usize),
    Control(usize),
    /// The details view's picture: opens it beside the page.
    Shot,
    /// The plugins page: a tab (`Tab::ALL`), the category control (opens its dropdown), a Discover card and its
    /// Install button, an Updates row, the details view's back link and its buttons, and the
    /// full-size picture (a click closes it).
    Tab(usize),
    Chip(usize),
    Card(usize),
    Install(usize),
    UpdateRow(usize),
    Back,
    Act(usize),
    Lightbox,
    /// Design 003: a theme's palette card (its index in `themes`), and the "all themes" link.
    Theme(usize),
    AllThemes,
    /// The setup: close it, keeping what is set ("Start with these defaults", "Start empty").
    Finish,
    /// The setup's last step: "Open a folder".
    Folder,
    /// The setup's keys step: the Vim keys card (`true`) or the plain keys one.
    VimKeys(bool),
}

/// `today 08:51`, `yesterday 17:02` or `Nov 08 14:02`.
fn when(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let (Ok(at), Ok(now)) = (gtk4::glib::DateTime::from_unix_local(secs), gtk4::glib::DateTime::now_local()) else { return String::new() };
    let day = |d: &gtk4::glib::DateTime| (d.year(), d.day_of_year());
    let hm = at.format("%H:%M").map(|s| s.to_string()).unwrap_or_default();
    if day(&at) == day(&now) {
        format!("today {hm}")
    } else if now.add_days(-1).is_ok_and(|y| day(&y) == day(&at)) {
        format!("yesterday {hm}")
    } else {
        at.format("%b %d %H:%M").map(|s| s.to_string()).unwrap_or_default()
    }
}

fn bytes(n: u64) -> String {
    match n {
        n if n < 1024 => format!("{n} B"),
        n if n < 1024 * 1024 => format!("{:.1} KB", n as f64 / 1024.0),
        n => format!("{:.1} MB", n as f64 / 1024.0 / 1024.0),
    }
}

/// The run output (Alt+R).
pub struct Run {
    pub id: u64,
    pub file: String,
    pub command: String,
    pub cwd: PathBuf,
    /// Text and whether it came from stderr.
    pub lines: Vec<(String, bool)>,
    /// Older lines let go of (`Run::push`), so a flood of output can't fill the memory.
    pub dropped: usize,
    pub exit: Option<i32>,
    pub started: Instant,
    pub took: Option<Duration>,
    pub top: usize,
    /// Set by the app: whether new lines keep the view at the bottom.
    pub follow: bool,
}

/// What clicking a run footer button does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RunButton {
    Stop,
    Again,
    Copy,
    Close,
}

/// "1 line", "3 lines".
fn plural(n: usize, word: &str) -> String {
    if n == 1 { format!("1 {word}") } else { format!("{n} {word}s") }
}

pub fn millis(d: Duration) -> String {
    format!("{:.3} ms", d.as_secs_f64() * 1000.0)
}

/// Lines a run keeps; older ones are counted, not kept.
// shortcut: a fixed cap, not a setting; make it one if someone needs more scrollback.
const RUN_KEEP: usize = 100_000;

impl Run {
    pub fn push(&mut self, line: String, err: bool) {
        self.lines.push((line, err));
        // Trimmed in batches so each line stays O(1) on average.
        if self.lines.len() > RUN_KEEP + RUN_KEEP / 4 {
            let gone = self.lines.len() - RUN_KEEP;
            self.lines.drain(..gone);
            self.dropped += gone;
            self.top = self.top.saturating_sub(gone);
        }
    }

    pub fn output(&self) -> String {
        self.lines.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n")
    }

    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        match key {
            gdk::Key::c if ctrl => Outcome::Stop,
            gdk::Key::y => Outcome::Copy(self.output()),
            gdk::Key::j | gdk::Key::Down => {
                self.top = (self.top + 1).min(self.lines.len());
                self.follow = false;
                Outcome::Keep
            }
            gdk::Key::k | gdk::Key::Up => {
                self.top = self.top.saturating_sub(1);
                self.follow = false;
                Outcome::Keep
            }
            gdk::Key::G => {
                self.follow = true;
                Outcome::Keep
            }
            _ => Outcome::Keep,
        }
    }

    pub fn button(&self, b: RunButton) -> Outcome {
        match b {
            RunButton::Stop => Outcome::Stop,
            RunButton::Again => Outcome::RunAgain,
            RunButton::Copy => Outcome::Copy(self.output()),
            RunButton::Close => Outcome::Close,
        }
    }

    /// Design: `run` + file tags, `exit N` (Moss or red), the time; an output box with
    /// stderr in red; the command and folder; buttons. Returns the buttons' rects.
    pub fn draw(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, RunButton)> {
        if crate::chrome::popups003(s) {
            return self.draw003(cr, s, dim, r);
        }
        let took = self.took.unwrap_or_else(|| self.started.elapsed());
        let mut extra = vec![(self.file.clone(), s.color("colors.bar"))];
        match self.exit {
            Some(0) => extra.push(("exit 0".into(), s.color("colors.run_tag"))),
            Some(code) => extra.push((format!("exit {code}"), s.color("colors.error"))),
            None => {}
        }
        let context = if self.exit.is_some() { millis(took) } else { format!("running {:.1}s", took.as_secs_f64()) };
        let head = Header { tag: "run", tag_colour: s.color("colors.run_tag"), extra: &extra, context: &context, key: "Alt+R" };
        let body = shell(cr, s, dim, r, &head, &[]);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let code = code_font(s);
        let out = Rect { h: body.h - 92.0, ..body };
        boxed(cr, s, out, "output", Some(&self.counts()));
        let line_h = 24.0;
        let rows = ((out.h - 30.0) / line_h).max(1.0) as usize;
        let total = self.lines.len() + usize::from(self.exit.is_some());
        if self.follow {
            self.top = total.saturating_sub(rows);
        }
        let _ = cr.save();
        cr.rectangle(out.x + 1.0, out.y + 1.0, out.w - 2.0, out.h - 2.0);
        cr.clip();
        for i in self.top..(self.top + rows).min(total) {
            let y = out.y + 16.0 + (i - self.top) as f64 * line_h;
            match self.lines.get(i) {
                Some((l, err)) => text(cr, &layout, &code, l, s.color(if *err { "colors.error" } else { "colors.fg" }), out.x + 18.0, (y, line_h)),
                None => text(cr, &layout, &code, "— done —", s.color("colors.name_tag"), out.x + 18.0, (y, line_h)),
            };
        }
        let _ = cr.restore();
        let home = std::env::var("HOME").unwrap_or_default();
        let command = if home.is_empty() { self.command.clone() } else { self.command.replace(&home, "~") };
        let cmd = format!("{command}   ·   in {}", short_path(&self.cwd));
        layout.set_width((body.w * pango::SCALE as f64) as i32);
        layout.set_ellipsize(pango::EllipsizeMode::Middle);
        text(cr, &layout, &f, &cmd, s.color("colors.name_tag"), body.x, (out.y + out.h + 12.0, 26.0));
        layout.set_width(-1);
        layout.set_ellipsize(pango::EllipsizeMode::None);

        // Buttons in the footer band: `[ stop  Ctrl+C ]` … `[ close  Esc ]` on the right.
        let fy = buttons_y(s, r);
        let mut x = r.x + 24.0;
        let mut hits = Vec::new();
        for (label, key, b, fill) in [("stop", "Ctrl+C", RunButton::Stop, false), ("run again", "Alt+R", RunButton::Again, true), ("copy output", "y", RunButton::Copy, false), ("close", "Esc", RunButton::Close, false)] {
            let t = format!("[ {label}   {key} ]");
            let tw = width(&layout, if fill { &bold } else { &f }, &t) + 24.0;
            let bx = if b == RunButton::Close { r.x + r.w - 24.0 - tw } else { x };
            let br = Rect { x: bx, y: fy - 2.0, w: tw, h: 32.0 };
            let ink = if fill {
                crate::chrome::select_fill(cr, br, s.num("rice.radius"), s.color("colors.run_tag"));
                s.color("colors.on_fill")
            } else {
                crate::chrome::select_fill(cr, br, s.num("rice.radius"), s.color("colors.select"));
                if b == RunButton::Stop && self.exit.is_some() { s.color("colors.name_tag") } else { s.color("colors.fg") }
            };
            text(cr, &layout, if fill { &bold } else { &f }, &t, ink, br.x + 12.0, (br.y, br.h));
            hits.push((br, b));
            if b != RunButton::Close {
                x += tw + 12.0;
            }
        }
        hits
    }
}

impl Run {
    /// "N lines · M on stderr", with how many were let go.
    fn counts(&self) -> String {
        let errs = self.lines.iter().filter(|l| l.1).count();
        let all = self.lines.len() + self.dropped;
        let lines = plural(all, "line");
        let kept = if self.dropped > 0 { format!(" (last {} kept)", self.lines.len()) } else { String::new() };
        if errs > 0 { format!("{lines}{kept} · {errs} on stderr") } else { format!("{lines}{kept}") }
    }

    /// Design 003: the command and its folder first, the status (an icon and a word) and
    /// "run again" (or "stop" while running) on their right; then the output, stderr lines
    /// with a red bar in the gutter as well as red text. The footer has the file and counts.
    fn draw003(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, RunButton)> {
        let took = self.took.unwrap_or_else(|| self.started.elapsed());
        let context = format!("{} · {}", self.file, self.counts());
        let head = Header { tag: "run", tag_colour: s.color("colors.run_tag"), extra: &[], context: &context, key: "Alt+R" };
        let body = shell(cr, s, dim, r, &head, &[]);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, code) = (font(s, false), code_font(s));
        let small = crate::chrome::frame(s, (s.ui_px("popup.font_size") * 0.85).round(), false);
        let mut hits = Vec::new();
        // The button on the right, then the status left of it.
        let (label, key, b) = if self.exit.is_some() { ("run again", "Alt+R", RunButton::Again) } else { ("stop", "Ctrl+C", RunButton::Stop) };
        let bw = button003_w(cr, s, label, key);
        let br = button003(cr, s, body.x + body.w - bw, body.y + 4.0, label, key, b == RunButton::Again, s.color(if b == RunButton::Again { "colors.on_fill" } else { "colors.fg" }), boundary(s));
        hits.push((br, b));
        let (icon, word, colour) = match self.exit {
            Some(0) => ("pass", "exited 0".to_string(), s.color("colors.run_tag")),
            Some(code) => ("fail", format!("exited {code}"), s.color("colors.error")),
            None => ("run", "running".to_string(), s.color("colors.name_tag")),
        };
        let time = if self.exit.is_some() { format!(" · {:.2} s", took.as_secs_f64()) } else { format!(" · {:.1} s", took.as_secs_f64()) };
        let tw = width(&layout, &code, &time);
        let ww = width(&layout, &crate::chrome::frame(s, s.ui_px("popup.font_size"), true), &word);
        let mut x = br.x - 16.0 - tw - ww - 22.0;
        let band = (br.y, br.h);
        if !crate::chrome::codicon(cr, icon, Rect { x, y: br.y + 7.0, w: 16.0, h: 16.0 }, 14.0, colour) {
            text(cr, &layout, &f, if self.exit == Some(0) { "✓" } else if self.exit.is_some() { "×" } else { "…" }, colour, x, band);
        }
        x += 22.0;
        x += text(cr, &layout, &crate::chrome::frame(s, s.ui_px("popup.font_size"), true), &word, colour, x, band);
        text(cr, &layout, &code, &time, s.color("colors.name_tag"), x, band);
        // The command and where it ran, cut before the status.
        let home = std::env::var("HOME").unwrap_or_default();
        let command = if home.is_empty() { self.command.clone() } else { self.command.replace(&home, "~") };
        let room = (br.x - 16.0 - tw - ww - 40.0 - body.x).max(40.0);
        layout.set_width((room * pango::SCALE as f64) as i32);
        layout.set_ellipsize(pango::EllipsizeMode::Middle);
        text(cr, &layout, &code, &command, s.color("colors.fg"), body.x, (body.y, 22.0));
        text(cr, &layout, &small, &format!("in {}", short_path(&self.cwd)), s.color("colors.name_tag"), body.x, (body.y + 20.0, 20.0));
        layout.set_width(-1);
        layout.set_ellipsize(pango::EllipsizeMode::None);
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(body.x - 16.0, body.y + 52.0, body.w + 32.0, 1.0);
        let _ = cr.fill();

        let out = Rect { y: body.y + 64.0, h: (body.h - 64.0).max(0.0), ..body };
        let line_h = 20.0;
        let rows = (out.h / line_h).max(1.0) as usize;
        let total = self.lines.len();
        if self.follow {
            self.top = total.saturating_sub(rows);
        }
        let _ = cr.save();
        cr.rectangle(out.x - 2.0, out.y, out.w + 2.0, out.h);
        cr.clip();
        for i in self.top..(self.top + rows).min(total) {
            let y = out.y + (i - self.top) as f64 * line_h;
            let (l, err) = &self.lines[i];
            if *err {
                rgb(cr, s.color("colors.error"));
                cr.rectangle(out.x, y, 2.0, line_h);
                let _ = cr.fill();
            }
            text(cr, &layout, &code, l, s.color(if *err { "colors.error" } else { "colors.fg" }), out.x + 12.0, (y, line_h));
        }
        let _ = cr.restore();
        hits
    }
}

impl Unsaved {
    /// Design 003: a centred dialog over the dimmed window. The title says the count and
    /// what happens; files are grouped by workspace; discard sits apart on the left, cancel
    /// and the filled save on the right.
    fn draw003(&self, cr: &Context, s: &Settings, dim: Rect, area: Rect, lines: &[(Option<&UnsavedFile>, &str)], rows: usize) -> Vec<(Rect, usize)> {
        let row_h = 26.0;
        let layout = pangocairo::functions::create_layout(cr);
        let f = font(s, false);
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.55);
        cr.rectangle(dim.x, dim.y, dim.w, dim.h);
        let _ = cr.fill();
        let w = area.w.min(560.0);
        let h = 20.0 + 26.0 + 22.0 + 18.0 + rows as f64 * row_h + 18.0 + 30.0 + 18.0;
        let r = Rect { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h).max(0.0) / 2.0, w, h };
        let radius = s.num("rice.radius");
        crate::chrome::soft_shadow(cr, r, radius);
        rgb(cr, s.color("colors.popup_bg"));
        crate::chrome::rounded(cr, r, radius);
        let _ = cr.fill();
        rgb(cr, s.color("colors.gap"));
        cr.set_line_width(1.0);
        crate::chrome::rounded(cr, Rect { x: r.x + 0.5, y: r.y + 0.5, w: r.w - 1.0, h: r.h - 1.0 }, radius);
        let _ = cr.stroke();
        let (x, inner) = (r.x + 20.0, r.w - 40.0);
        let n = self.files.len();
        let title = format!("{n} {} unsaved changes", if n == 1 { "file has" } else { "files have" });
        text(cr, &layout, &crate::chrome::frame(s, s.ui_px("popup.font_size") + 2.0, true), &title, s.color("colors.fg"), x, (r.y + 20.0, 26.0));
        let what = match self.then {
            Then::Quit => "Quitting closes them. Save them first, or discard the changes.",
            Then::Mode(..) => "The workspace closes them. Save them first, or discard the changes.",
            Then::Close => "Save them, or discard the changes.",
        };
        clipped(cr, &layout, &f, what, s.color("colors.name_tag"), x, (r.y + 46.0, 22.0), inner);
        let list_y = r.y + 46.0 + 22.0 + 12.0;
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(x, list_y, inner, 1.0);
        let _ = cr.fill();
        let code = code_font(s);
        for (i, (file, workspace)) in lines.iter().take(rows).enumerate() {
            let band = (list_y + 6.0 + i as f64 * row_h, row_h);
            let Some(file) = file else {
                caps(cr, s, &layout, workspace, x, band);
                continue;
            };
            let (plus, minus) = (format!("+{}", file.added), format!("−{}", file.removed));
            let mw = width(&layout, &code, &minus);
            let pw = width(&layout, &code, &plus);
            text(cr, &layout, &code, &minus, s.color("colors.error"), x + inner - mw, band);
            text(cr, &layout, &code, &plus, s.color("colors.added"), x + inner - mw - 10.0 - pw, band);
            // The file's badge and name, then its folder in the muted code font.
            let path = Path::new(&file.name);
            let room = inner - mw - pw - 36.0;
            if file.name.is_empty() {
                clipped(cr, &layout, &f, "[no name]", s.color("colors.fg"), x + 12.0, band, room);
                continue;
            }
            crate::tree::icon(cr, s, path, false, false, x + 4.0, band.0 + row_h / 2.0);
            let name = path.file_name().map_or_else(|| file.name.clone(), |n| n.to_string_lossy().into_owned());
            let nw = clipped(cr, &layout, &f, &name, s.color("colors.fg"), x + 28.0, band, room - 16.0);
            let folder = path.parent().and_then(Path::file_name).map(|d| format!("{}/", d.to_string_lossy())).unwrap_or_default();
            clipped(cr, &layout, &code, &folder, s.color("colors.name_tag"), x + 38.0 + nw, band, (room - 26.0 - nw).max(1.0));
        }
        let more = n - lines.iter().take(rows).filter(|(f, _)| f.is_some()).count();
        if more > 0 {
            let t = format!("+{more} more");
            let tw = width(&layout, &f, &t);
            text(cr, &layout, &f, &t, s.color("colors.name_tag"), x + inner - tw, (list_y + 6.0 + rows as f64 * row_h, 16.0));
        }
        let by = r.y + r.h - 18.0 - 30.0;
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(x, by - 14.0, inner, 1.0);
        let _ = cr.fill();
        let list = if matches!(self.then, Then::Mode(..)) { &MODE_BUTTONS } else { &UNSAVED_BUTTONS };
        let (save, discard, cancel) = (list[0], list[1], list[2]);
        let error = s.color("colors.error");
        let mut hits = vec![(button003(cr, s, x, by, discard.0, discard.1, false, error, error), 1)];
        let sw = button003_w(cr, s, save.0, save.1);
        let save_r = button003(cr, s, x + inner - sw, by, save.0, save.1, true, s.color("colors.on_fill"), 0);
        // Save has the keyboard's focus (Enter / y): a light ring around it.
        rgb(cr, s.color("colors.fg"));
        crate::chrome::rounded(cr, Rect { x: save_r.x - 2.5, y: save_r.y - 2.5, w: save_r.w + 5.0, h: save_r.h + 5.0 }, s.num("rice.radius").min(6.0) + 2.5);
        let _ = cr.stroke();
        let cw = button003_w(cr, s, cancel.0, cancel.1);
        hits.push((button003(cr, s, save_r.x - 10.0 - cw, by, cancel.0, cancel.1, false, s.color("colors.fg"), boundary(s)), 2));
        hits.push((save_r, 0));
        hits
    }
}

pub struct UnsavedFile {
    /// Empty for a buffer that has no file yet.
    pub name: String,
    /// `workspace 2 · code`: the group it is listed under.
    pub workspace: String,
    pub added: u64,
    pub removed: u64,
}

/// Unsaved changes (Alt+U, and every quit with modified files): the files and their
/// changed lines; save all, discard & exit, or cancel. y / n / c answer as Vim's prompt did.
pub struct Unsaved {
    /// Grouped by workspace (sorted so).
    pub files: Vec<UnsavedFile>,
    pub then: Then,
}

/// What comes once the unsaved files are saved or discarded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then {
    /// Alt+U: nothing (discard still exits, as before).
    Close,
    /// A quit: VVIM exits.
    Quit,
    /// A mode (`agent`, `browser`) takes workspace (tabpage) over.
    Mode(i64, &'static str),
}

const UNSAVED_BUTTONS: [(&str, &str, &str); 3] = [("save all", "y", "save_all"), ("discard & exit", "n", "discard"), ("cancel", "Esc", "")];
const MODE_BUTTONS: [(&str, &str, &str); 3] = [("save all", "y", "save_all"), ("discard & continue", "n", "discard"), ("cancel", "Esc", "")];

impl Unsaved {
    pub fn key(key: gdk::Key) -> Outcome {
        match key {
            gdk::Key::y | gdk::Key::Y | gdk::Key::s | gdk::Key::Return | gdk::Key::KP_Enter => Self::button(0),
            gdk::Key::n | gdk::Key::N | gdk::Key::d => Self::button(1),
            gdk::Key::c | gdk::Key::C | gdk::Key::q => Self::button(2),
            _ => Outcome::Keep,
        }
    }

    pub fn button(i: usize) -> Outcome {
        match UNSAVED_BUTTONS.get(i) {
            Some((_, _, "")) | None => Outcome::Close,
            Some((_, _, id)) => Outcome::Pick(id),
        }
    }

    /// A frame sized to the list, centred in `area`; returns the buttons' rects.
    pub fn draw(&self, cr: &Context, s: &Settings, dim: Rect, area: Rect) -> Vec<(Rect, usize)> {
        let row_h = 26.0;
        // Each workspace's header, then its files.
        let mut lines: Vec<(Option<&UnsavedFile>, &str)> = Vec::new();
        for f in &self.files {
            if lines.last().is_none_or(|(_, w)| *w != f.workspace) {
                lines.push((None, &f.workspace));
            }
            lines.push((Some(f), &f.workspace));
        }
        let rows = lines.len().min(((area.h - 190.0) / row_h).max(1.0) as usize);
        if crate::chrome::popups003(s) {
            return self.draw003(cr, s, dim, area, &lines, rows);
        }
        let w = area.w.min(760.0);
        let h = 30.0 + 24.0 + rows as f64 * row_h + 32.0 + 24.0 + 32.0 + 16.0 + under_buttons(s);
        let r = Rect { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h).max(0.0) / 3.0, w, h };
        let context = format!("{} {} with unsaved changes", self.files.len(), if self.files.len() == 1 { "file" } else { "files" });
        let head = Header { tag: "unsaved", tag_colour: s.color("colors.modified"), extra: &[], context: &context, key: match self.then {
            Then::Quit => "quit",
            Then::Mode(_, mode) => mode,
            Then::Close => "Alt+U",
        } };
        let body = shell(cr, s, dim, r, &head, &[]);
        let layout = pangocairo::functions::create_layout(cr);
        let f = font(s, false);
        let list = Rect { h: rows as f64 * row_h + 30.0, ..body };
        let more = self.files.len() - lines.iter().take(rows).filter(|(f, _)| f.is_some()).count();
        boxed(cr, s, list, "files", (more > 0).then(|| format!("+{more} more")).as_deref());
        for (i, (file, workspace)) in lines.iter().take(rows).enumerate() {
            let band = (list.y + 15.0 + i as f64 * row_h, row_h);
            let Some(file) = file else {
                clipped(cr, &layout, &font(s, true), workspace, s.color("colors.name_tag"), list.x + 18.0, band, list.w - 36.0);
                continue;
            };
            let counts = format!("+{} −{}", file.added, file.removed);
            let cw = width(&layout, &f, &counts);
            let name = if file.name.is_empty() { "[no name]".to_string() } else { short_path(Path::new(&file.name)) };
            clipped(cr, &layout, &f, &name, s.color("colors.fg"), list.x + 36.0, band, list.w - cw - 72.0);
            text(cr, &layout, &f, &counts, s.color("colors.name_tag"), list.x + list.w - 18.0 - cw, band);
        }
        buttons(cr, s, r, if matches!(self.then, Then::Mode(..)) { &MODE_BUTTONS } else { &UNSAVED_BUTTONS }, "colors.error")
    }
}

/// A dialog's bottom row: the first button filled, the second in `second_ink`, one with
/// an empty id (cancel / quit) on the right. Returns the buttons' rects.
/// Design 003's button width: label, dimmed key, padding.
pub(crate) fn button003_w(cr: &Context, s: &Settings, label: &str, key: &str) -> f64 {
    let layout = pangocairo::functions::create_layout(cr);
    let key_w = if key.is_empty() { 0.0 } else { 10.0 + width(&layout, &code_font(s), key) };
    width(&layout, &font(s, false), label) + key_w + 28.0
}

/// Design 003's button at (x, y): `primary` is filled (one per view); others are outlined
/// in `edge`. `ink` is the label's colour; the key is drawn dimmed after it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn button003(cr: &Context, s: &Settings, x: f64, y: f64, label: &str, key: &str, primary: bool, ink: u32, edge: u32) -> Rect {
    let layout = pangocairo::functions::create_layout(cr);
    let br = Rect { x, y, w: button003_w(cr, s, label, key), h: 30.0 };
    let radius = s.num("rice.radius").min(6.0);
    if primary {
        rgb(cr, s.color("colors.run_tag"));
        crate::chrome::rounded(cr, br, radius);
        let _ = cr.fill();
    } else {
        rgb(cr, edge);
        cr.set_line_width(1.0);
        crate::chrome::rounded(cr, Rect { x: br.x + 0.5, y: br.y + 0.5, w: br.w - 1.0, h: br.h - 1.0 }, radius);
        let _ = cr.stroke();
    }
    let lw = text(cr, &layout, &font(s, false), label, ink, br.x + 14.0, (br.y, br.h));
    let _ = cr.save();
    cr.push_group();
    text(cr, &layout, &code_font(s), key, ink, br.x + 14.0 + lw + 10.0, (br.y, br.h));
    let _ = cr.pop_group_to_source();
    let _ = cr.paint_with_alpha(0.7);
    let _ = cr.restore();
    br
}

fn buttons(cr: &Context, s: &Settings, r: Rect, list: &[(&str, &str, &str)], second_ink: &str) -> Vec<(Rect, usize)> {
    let layout = pangocairo::functions::create_layout(cr);
    let (f, bold) = (font(s, false), font(s, true));
    let fy = buttons_y(s, r);
    let mut x = r.x + 24.0;
    let mut hits = Vec::new();
    let plain = crate::chrome::popups003(s);
    for (i, (label, key, id)) in list.iter().enumerate() {
        if plain {
            // Design 003: the first is the one filled button; a second with its own ink (discard) is outlined in it.
            let tw = button003_w(cr, s, label, key);
            let bx = if id.is_empty() { r.x + r.w - 24.0 - tw } else { x };
            let ink = s.color(match i {
                0 => "colors.on_fill",
                1 => second_ink,
                _ => "colors.fg",
            });
            let edge = if i == 1 && second_ink != "colors.fg" { ink } else { boundary(s) };
            hits.push((button003(cr, s, bx, fy, label, key, i == 0, ink, edge), i));
            x += tw + 10.0;
            continue;
        }
        let t = format!("[ {label}   {key} ]");
        let fill = i == 0;
        let tw = width(&layout, if fill { &bold } else { &f }, &t) + 24.0;
        let bx = if id.is_empty() { r.x + r.w - 24.0 - tw } else { x };
        let br = Rect { x: bx, y: fy - 2.0, w: tw, h: 32.0 };
        crate::chrome::select_fill(cr, br, s.num("rice.radius"), s.color(if fill { "colors.run_tag" } else { "colors.select" }));
        let ink = s.color(match i {
            0 => "colors.on_fill",
            1 => second_ink,
            _ => "colors.fg",
        });
        text(cr, &layout, if fill { &bold } else { &f }, &t, ink, br.x + 12.0, (br.y, br.h));
        hits.push((br, i));
        x += tw + 12.0;
    }
    hits
}

/// The window shown before Neovim starts when there is none to run: download Neovim
/// for VVIM (the default), or install it yourself.
pub enum NeedNeovim {
    /// `found`: why the system's nvim can't be used (missing, too old).
    Ask { found: String },
    Downloading,
    Failed(String),
    Myself,
}

const NEED_ASK: [(&str, &str, &str); 3] = [("download Neovim", "Enter", "download"), ("I'll install it myself", "m", "myself"), ("quit", "Esc", "")];
const NEED_FAILED: [(&str, &str, &str); 3] = [("try again", "Enter", "download"), ("I'll install it myself", "m", "myself"), ("quit", "Esc", "")];
const NEED_QUIT: [(&str, &str, &str); 1] = [("quit", "Esc", "")];

impl NeedNeovim {
    fn buttons(&self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            NeedNeovim::Ask { .. } => &NEED_ASK,
            NeedNeovim::Failed(_) => &NEED_FAILED,
            NeedNeovim::Downloading | NeedNeovim::Myself => &NEED_QUIT,
        }
    }

    pub fn key(&self, key: gdk::Key) -> Outcome {
        let i = match key {
            gdk::Key::Return | gdk::Key::KP_Enter => 0,
            gdk::Key::m | gdk::Key::M => 1,
            gdk::Key::Escape | gdk::Key::q => return Outcome::Close,
            _ => return Outcome::Keep,
        };
        if self.buttons().len() > 1 { self.button(i) } else { Outcome::Keep }
    }

    pub fn button(&self, i: usize) -> Outcome {
        match self.buttons().get(i) {
            Some((_, _, "")) | None => Outcome::Close,
            Some((_, _, id)) => Outcome::Pick(id),
        }
    }

    /// Fills `area`; returns the buttons' rects.
    pub fn draw(&self, cr: &Context, s: &Settings, area: Rect) -> Vec<(Rect, usize)> {
        let w = area.w.min(760.0);
        let h = area.h.min(330.0 + under_buttons(s));
        let r = Rect { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h) / 3.0, w, h };
        let version = vvim_core::neovim::VERSION;
        let (tag, colour, context) = match self {
            NeedNeovim::Failed(_) => ("neovim", s.color("colors.error"), "the download failed"),
            NeedNeovim::Downloading => ("neovim", s.color("colors.modified"), "downloading…"),
            _ => ("neovim", s.color("colors.modified"), "VVIM runs on Neovim"),
        };
        let head = Header { tag, tag_colour: colour, extra: &[], context, key: "first start" };
        let body = shell(cr, s, area, r, &head, &[]);
        let (min, max) = vvim_core::neovim::MINIMUM;
        let text_body = match self {
            NeedNeovim::Ask { found } => format!(
                "{found}\n\nVVIM can download Neovim {version} from Neovim's releases into ~/.local/share/vvim/nvim: about 11 MB, checked against its published checksum, no password. Your system's packages aren't touched; Settings › editor › Neovim switches back to your own later."
            ),
            NeedNeovim::Downloading => format!("Downloading Neovim {version} and checking its checksum… VVIM opens by itself when it is done."),
            NeedNeovim::Failed(e) => format!("{e}\n\nCheck the connection and try again, or install Neovim {min}.{max} or newer yourself."),
            NeedNeovim::Myself => format!("{}\n\nThen start VVIM again.", vvim_core::neovim::manual_hint()),
        };
        let layout = pangocairo::functions::create_layout(cr);
        layout.set_font_description(Some(&font(s, false)));
        layout.set_width(((body.w - 48.0).max(1.0) * pango::SCALE as f64) as i32);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_text(&text_body);
        rgb(cr, s.color("colors.fg"));
        cr.move_to(body.x + 24.0, body.y + 20.0);
        pangocairo::functions::show_layout(cr, &layout);
        buttons(cr, s, r, self.buttons(), "colors.fg")
    }
}

/// The keybinds section's dialog: change or cancel, then press the keys; nothing changes
/// until done. Holds the settings page it returns to.
pub struct Rebind {
    pub page: Box<SettingsPage>,
    pub action: &'static str,
    /// Keys go to `combo` (after "change").
    pub capturing: bool,
    /// The keys pressed: `mods+key`.
    pub combo: Option<String>,
}

pub enum RebindStep {
    Keep,
    /// Back to the settings page, nothing changed.
    Back,
    /// Back, with `action` on these keys.
    Done(String),
}

const MODIFIER_KEYS: &[&str] = &["shift_l", "shift_r", "control_l", "control_r", "alt_l", "alt_r", "meta_l", "meta_r", "super_l", "super_r", "hyper_l", "hyper_r", "iso_level3_shift", "caps_lock"];

/// Design 003: how far a settings row opens while its keys are changed.
pub const REBIND_OPEN: f64 = 104.0;

impl Rebind {
    pub fn new(page: Box<SettingsPage>, action: &'static str) -> Rebind {
        Rebind { page, action, capturing: false, combo: None }
    }

    /// While capturing every key is the combination, except plain Esc (cancel) and
    /// plain Return (done): neither is a bind VVIM takes.
    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> RebindStep {
        let held = gdk::ModifierType::ALT_MASK | gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SUPER_MASK | gdk::ModifierType::SHIFT_MASK;
        let plain = !state.intersects(held);
        match key {
            gdk::Key::Escape if plain || !self.capturing => RebindStep::Back,
            gdk::Key::Return | gdk::Key::KP_Enter if plain || !self.capturing => self.button(0),
            _ if !self.capturing => RebindStep::Keep,
            _ => {
                let name = crate::keys::name(key);
                if !MODIFIER_KEYS.contains(&name.as_str()) {
                    let mods = crate::keys::mods(state);
                    self.combo = Some(if mods.is_empty() { name } else { format!("{mods}+{name}") });
                }
                RebindStep::Keep
            }
        }
    }

    /// 0: change, then done; 1: cancel.
    pub fn button(&mut self, i: usize) -> RebindStep {
        match (i, self.capturing) {
            (0, false) => {
                self.capturing = true;
                RebindStep::Keep
            }
            (0, true) => match self.combo.clone().filter(|c| crate::settings::split_combo(c).is_some()) {
                Some(c) => RebindStep::Done(c),
                None => RebindStep::Keep,
            },
            _ => RebindStep::Back,
        }
    }

    /// Design 003: the row being changed (`row`) opens downward: now, the field that takes
    /// the keys (focused), the conflict note, done and cancel.
    pub fn draw003(&self, cr: &Context, s: &Settings, row: Rect) -> Vec<(Rect, usize)> {
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let label = |c: &str| crate::settings::split_combo(c).map_or_else(|| c.to_string(), |(m, k)| key_label(&m, &k));
        let now = s.combo_of(self.action).map_or_else(|| "none".to_string(), |c| label(&c));
        let panel = Rect { y: row.y + row.h, h: REBIND_OPEN, ..row };
        rgb(cr, s.color("colors.select"));
        crate::chrome::rounded(cr, Rect { y: row.y, h: row.h + panel.h, ..row }, s.num("rice.radius"));
        let _ = cr.fill();
        // A narrow row has no room for the label column: everything starts under the label.
        let x = if row.w < 380.0 + SETTINGS_LABEL_W { row.x + 18.0 } else { row.x + 18.0 + SETTINGS_LABEL_W };
        let w = (row.x + row.w - 16.0 - x).clamp(120.0, 320.0);
        // The row's own label and its current keys, redrawn on the opened fill.
        let (_, words) = describe(self.action);
        clipped(cr, &layout, &bold, &words, s.color("colors.fg"), row.x + 18.0, (row.y + 8.0, 26.0), SETTINGS_LABEL_W - 8.0);
        let now = format!("now {now}");
        let nw = width(&layout, &code_font(s), &now);
        text(cr, &layout, &code_font(s), &now, s.color("colors.name_tag"), (row.x + row.w - 16.0 - nw).max(x), (row.y + 8.0, 26.0));
        let field = Rect { x, y: panel.y - 26.0, w, h: 38.0 };
        let (shown, ink) = match &self.combo {
            Some(c) => (label(c), s.color("colors.fg")),
            None if self.capturing => ("press the keys".to_string(), s.color("colors.name_tag")),
            None => ("Enter to change".to_string(), s.color("colors.name_tag")),
        };
        field003(cr, s, field);
        let sw = width(&layout, &bold, &shown);
        clipped(cr, &layout, &bold, &shown, ink, field.x + ((field.w - sw) / 2.0).max(12.0), (field.y, field.h), field.w - 24.0);
        let note = match &self.combo {
            Some(c) if crate::settings::split_combo(c).is_none() => "needs Alt, Ctrl or Super (or an F key): plain keys are for typing".to_string(),
            Some(c) => match crate::settings::split_combo(c).and_then(|(m, k)| s.action(&m, &k).map(str::to_string)) {
                Some(other) if other != self.action => format!("▲ {} is on {}: it moves here", label(c), describe(&other).1),
                _ => String::new(),
            },
            None if self.capturing => "hold Alt, Ctrl or Super and press a key, or an F key".to_string(),
            None => String::new(),
        };
        clipped(cr, &layout, &f, &note, s.color(if note.starts_with('▲') { "colors.modified" } else { "colors.name_tag" }), x, (field.y + field.h + 6.0, 24.0), row.x + row.w - 16.0 - x);
        let by = field.y + field.h + 40.0;
        let first = if self.capturing { ("done", "Enter") } else { ("change", "Enter") };
        let done = button003(cr, s, x, by, first.0, first.1, true, s.color("colors.on_fill"), 0);
        let cancel = button003(cr, s, done.x + done.w + 10.0, by, "cancel", "Esc", false, s.color("colors.fg"), boundary(s));
        vec![(done, 0), (cancel, 1)]
    }

    pub fn draw(&self, cr: &Context, s: &Settings, dim: Rect, area: Rect) -> Vec<(Rect, usize)> {
        let w = area.w.min(620.0);
        let h = 30.0 + 24.0 + 120.0 + 24.0 + 32.0 + 16.0 + under_buttons(s);
        let r = Rect { x: area.x + (area.w - w) / 2.0, y: area.y + (area.h - h).max(0.0) / 3.0, w, h };
        let (_, words) = describe(self.action);
        let head = Header { tag: "keys", tag_colour: s.color("colors.tools"), extra: &[], context: &words, key: "keybinds" };
        let body = shell(cr, s, dim, r, &head, &[]);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let label = |c: &str| crate::settings::split_combo(c).map_or_else(|| c.to_string(), |(m, k)| key_label(&m, &k));
        let now = s.combo_of(self.action).map_or_else(|| "none".to_string(), |c| label(&c));
        let list = Rect { h: 120.0, ..body };
        boxed(cr, s, list, if self.capturing { "press the keys" } else { "keys" }, None);
        let line = |i: f64| (list.y + 16.0 + i * 30.0, 30.0);
        text(cr, &layout, &f, &format!("now: {now}"), s.color("colors.bar_text"), list.x + 18.0, line(0.0));
        if self.capturing {
            let (shown, colour) = match &self.combo {
                Some(c) => (label(c), s.color("colors.fg")),
                None => ("hold Alt, Ctrl or Super and press a key, or an F key".to_string(), s.color("colors.bar_text")),
            };
            text(cr, &layout, &bold, &shown, colour, list.x + 18.0, line(1.0));
            let note = match &self.combo {
                Some(c) if crate::settings::split_combo(c).is_none() => "needs Alt, Ctrl or Super (or an F key): plain keys are for typing".to_string(),
                Some(c) => match crate::settings::split_combo(c).and_then(|(m, k)| s.action(&m, &k).map(str::to_string)) {
                    Some(other) if other != self.action => format!("{} is on {}: it moves here", label(c), describe(&other).1),
                    _ => String::new(),
                },
                None => String::new(),
            };
            text(cr, &layout, &f, &note, s.color("colors.modified"), list.x + 18.0, line(2.0));
        } else {
            text(cr, &layout, &f, "change these keys?", s.color("colors.fg"), list.x + 18.0, line(1.0));
        }
        let first = if self.capturing { ("done", "Return", "done") } else { ("change", "Return", "change") };
        buttons(cr, s, r, &[first, ("cancel", "Esc", "")], "colors.fg")
    }
}

/// Design 003: the line icon beside a menu item, when VVIM's set has one for its action.
fn menu_icon(id: &str) -> Option<&'static str> {
    Some(match id {
        "new_file" => "new_file",
        "new_folder" => "new_folder",
        "refresh" => "reload",
        "collapse" => "collapse",
        "split" => "vsplit",
        "workspace" => "pop_out",
        "rename" => "rename",
        "move" => "move",
        "copy_path" | "copy_relative" => "copy",
        "terminal" => "terminal",
        "delete" => "trash",
        "open" => "open",
        "duplicate" => "duplicate",
        "reveal" => "external",
        "cd" => "folder",
        "remove_folder" => "close",
        _ => return None,
    })
}

/// A menu item that is a group heading (design 003: small caps, not selectable).
pub const MENU_HEADING: &str = "#";

/// Menu rows whose label ends in " · <detail>": design 003 puts the detail on the right, muted.
fn menu_aside(id: &str) -> bool {
    matches!(id, "py_pick" | "kernel" | "launch")
}

/// A right-click menu: a short list at the pointer. Items are (label, id, danger).
pub struct Menu {
    pub items: Vec<(String, &'static str, bool)>,
    pub at: (f64, f64),
    pub selected: usize,
    /// What the menu acts on (a tree row's path).
    pub path: Option<PathBuf>,
}

impl Menu {
    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        // Nothing to move over or pick (an empty list from Neovim): any key closes it.
        if self.items.is_empty() {
            return Outcome::Close;
        }
        let before = self.selected;
        let outcome = self.step(key, state);
        // Separators and headings are skipped in the direction of travel.
        while matches!(self.items[self.selected].1, "-" | MENU_HEADING) {
            let next = if self.selected > before { self.selected + 1 } else { self.selected.wrapping_sub(1) };
            match self.items.get(next) {
                Some(_) => self.selected = next,
                None => {
                    self.selected = before;
                    break;
                }
            }
        }
        outcome
    }

    fn step(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        match key {
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::l => Outcome::Pick(self.items[self.selected].1),
            gdk::Key::j => {
                self.selected = (self.selected + 1).min(self.items.len() - 1);
                Outcome::Keep
            }
            gdk::Key::k => {
                self.selected = self.selected.saturating_sub(1);
                Outcome::Keep
            }
            _ => {
                list_move(&mut self.selected, self.items.len(), key, state);
                Outcome::Keep
            }
        }
    }

    /// Draws at the pointer, kept inside `bounds`; returns item rects.
    pub fn draw(&self, cr: &Context, s: &Settings, bounds: Rect) -> Vec<(Rect, usize)> {
        let layout = pangocairo::functions::create_layout(cr);
        let f = font(s, false);
        let row_h = 28.0;
        let w = self.items.iter().map(|i| width(&layout, &f, &i.0)).fold(0.0, f64::max) + if crate::chrome::popups003(s) { 96.0 } else { 56.0 };
        let h = self.items.len() as f64 * row_h + 12.0;
        let x = self.at.0.min(bounds.x + bounds.w - w - 14.0).max(bounds.x);
        let y = if self.at.1 + h > bounds.y + bounds.h { (self.at.1 - h).max(bounds.y) } else { self.at.1 };
        if crate::chrome::vrex(s) {
            crate::chrome::soft_shadow(cr, Rect { x, y, w, h }, s.num("rice.radius"));
        } else {
            rgb(cr, s.color("colors.popup_shadow"));
            crate::chrome::shape(cr, Rect { x: x + 6.0, y: y + 6.0, w, h }, s.num("rice.radius"));
            let _ = cr.fill();
        }
        crate::chrome::shape(cr, Rect { x, y, w, h }, s.num("rice.radius"));
        back(cr, s.color("colors.popup_bg"));
        rgb(cr, s.color("colors.box"));
        cr.set_line_width(1.0);
        crate::chrome::shape(cr, Rect { x: x + 0.5, y: y + 0.5, w: w - 1.0, h: h - 1.0 }, s.num("rice.radius"));
        let _ = cr.stroke();
        let mut hits = Vec::new();
        let icons = crate::chrome::popups003(s);
        for (i, (label, id, danger)) in self.items.iter().enumerate() {
            let rr = Rect { x: x + 6.0, y: y + 6.0 + i as f64 * row_h, w: w - 12.0, h: row_h };
            if *id == MENU_HEADING {
                if icons {
                    caps(cr, s, &layout, label, rr.x + 8.0, (rr.y, rr.h));
                } else {
                    text(cr, &layout, &f, label, s.color("colors.name_tag"), rr.x + 18.0, (rr.y, rr.h));
                }
                continue;
            }
            if icons && *id != "-" {
                if i == self.selected {
                    crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
                }
                let colour = if *danger { s.color("colors.error") } else { s.color("colors.fg") };
                let slot = Rect { x: rr.x + 6.0, y: rr.y, w: 20.0, h: rr.h };
                // The Python and launch menus mark the chosen row with "● ": a dot in the icon column.
                let label = if let Some(rest) = label.strip_prefix("● ") {
                    rgb(cr, s.color("colors.focus"));
                    cr.new_path();
                    cr.arc(slot.x + 10.0, slot.y + rr.h / 2.0, 3.5, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();
                    rest
                } else if let Some(name) = menu_icon(id) {
                    crate::chrome::icon(cr, name, slot, if *danger { colour } else { s.color("colors.name_tag") });
                    label.trim_start()
                } else {
                    label.trim_start()
                };
                let (label, aside) = match label.rsplit_once(" · ") {
                    Some((l, a)) if menu_aside(id) => (l, a),
                    _ => (label, ""),
                };
                if !aside.is_empty() {
                    let code = code_font(s);
                    let aw = width(&layout, &code, aside);
                    text(cr, &layout, &code, aside, s.color("colors.name_tag"), rr.x + rr.w - 10.0 - aw, (rr.y, rr.h));
                }
                text(cr, &layout, &f, label, colour, rr.x + 34.0, (rr.y, rr.h));
                hits.push((rr, i));
                continue;
            }
            if *id == "-" {
                rgb(cr, s.color("colors.gap"));
                cr.rectangle(rr.x + 8.0, rr.y + row_h / 2.0, rr.w - 16.0, 1.0);
                let _ = cr.fill();
                continue;
            }
            if i == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"));
            }
            let colour = if *danger { s.color("colors.error") } else { s.color("colors.fg") };
            text(cr, &layout, &f, label, colour, rr.x + 18.0, (rr.y, rr.h));
            hits.push((rr, i));
        }
        hits
    }
}

/// The themes list (Alt+T): moving previews, Enter keeps, Esc goes back.
/// The themes tray (Alt+T): the window dims and a row of colour strips sits
/// above the bottom edge, the selected one large; ←/→ preview live, Enter keeps.
pub struct Themes {
    pub names: Vec<String>,
    /// Each theme's strip colours (`themes::strip`).
    pub strips: Vec<[u32; 5]>,
    pub selected: usize,
    pub original: String,
}

const STRIP_W: f64 = 30.0;
const SELECTED_STRIP: (f64, f64) = (76.0, 120.0);
const STRIP_GAP: f64 = 6.0;
const CAPTION_H: f64 = 34.0;
const TRAY_BOTTOM: f64 = 28.0;
const CAPTION_GAP: f64 = 16.0;

/// Where each strip goes in `bounds`: (rect, distance from the selected one, side −1/0/+1).
/// The row is centred, or follows the selected strip when it is wider than the window.
fn strips(count: usize, selected: usize, bounds: Rect) -> Vec<(Rect, usize, f64)> {
    let bottom = bounds.y + bounds.h - TRAY_BOTTOM - CAPTION_H - CAPTION_GAP;
    let width = |i: usize| if i == selected { SELECTED_STRIP.0 } else { STRIP_W };
    let total = (0..count).map(width).sum::<f64>() + STRIP_GAP * count.saturating_sub(1) as f64;
    let mut x = if total <= bounds.w - 32.0 {
        bounds.x + (bounds.w - total) / 2.0
    } else {
        let before = selected as f64 * (STRIP_W + STRIP_GAP);
        let centred = bounds.x + bounds.w / 2.0 - before - SELECTED_STRIP.0 / 2.0;
        centred.clamp(bounds.x + bounds.w - 16.0 - total, bounds.x + 16.0)
    };
    (0..count)
        .map(|i| {
            let distance = i.abs_diff(selected);
            // Neighbours shrink with distance, like a coverflow seen at an angle.
            let h = if distance == 0 { SELECTED_STRIP.1 } else { (SELECTED_STRIP.1 * (0.78 - 0.03 * distance as f64)).max(56.0) };
            let rect = Rect { x, y: bottom - (SELECTED_STRIP.1 + h) / 2.0, w: width(i), h };
            x += width(i) + STRIP_GAP;
            (rect, distance, (i as f64 - selected as f64).signum())
        })
        .collect()
}

impl Themes {
    /// Design 003: a row of palette cards with their names under them, the selected one
    /// large with a ring in the active colour; one hint line under the row (a temporary mode).
    fn draw003(&self, cr: &Context, s: &Settings, bounds: Rect) -> Vec<(Rect, usize)> {
        let (small, big, gap) = ((84.0, 52.0), (150.0, 92.0), 12.0);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let hint_y = bounds.y + bounds.h - 34.0;
        let names_y = hint_y - 34.0;
        let bottom = names_y - 6.0;
        let count = self.names.len();
        let w = |i: usize| if i == self.selected { big.0 } else { small.0 };
        let total = (0..count).map(w).sum::<f64>() + gap * count.saturating_sub(1) as f64;
        let mut x = if total <= bounds.w - 32.0 {
            bounds.x + (bounds.w - total) / 2.0
        } else {
            let before = self.selected as f64 * (small.0 + gap);
            (bounds.x + bounds.w / 2.0 - before - big.0 / 2.0).clamp(bounds.x + bounds.w - 16.0 - total, bounds.x + 16.0)
        };
        let radius = s.num("rice.radius").min(8.0);
        let mut hits = Vec::new();
        for i in 0..count {
            let selected = i == self.selected;
            let (cw, ch) = if selected { big } else { small };
            let card = Rect { x, y: bottom - ch, w: cw, h: ch };
            x += cw + gap;
            if card.x + card.w < bounds.x || card.x > bounds.x + bounds.w {
                continue;
            }
            let _ = cr.save();
            crate::chrome::rounded(cr, card, radius);
            cr.clip();
            let colours = self.strips[i];
            let band = card.w / colours.len() as f64;
            for (b, c) in colours.iter().enumerate() {
                rgb(cr, *c);
                cr.rectangle(card.x + b as f64 * band, card.y, band + 0.5, card.h);
                let _ = cr.fill();
            }
            if !selected {
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.2);
                cr.paint().ok();
            }
            let _ = cr.restore();
            cr.set_line_width(if selected { 2.0 } else { 1.0 });
            if selected {
                rgb(cr, s.color("colors.focus"));
                crate::chrome::rounded(cr, Rect { x: card.x - 4.0, y: card.y - 4.0, w: card.w + 8.0, h: card.h + 8.0 }, radius + 4.0);
            } else {
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.14);
                crate::chrome::rounded(cr, Rect { x: card.x + 0.5, y: card.y + 0.5, w: card.w - 1.0, h: card.h - 1.0 }, radius);
            }
            let _ = cr.stroke();
            let name = &self.names[i];
            let face = if selected { &bold } else { &f };
            let nw = width(&layout, face, name).min(card.w);
            clipped(cr, &layout, face, name, s.color(if selected { "colors.fg" } else { "colors.name_tag" }), card.x + (card.w - nw) / 2.0, (names_y, 22.0), card.w);
            hits.push((card, i));
        }
        let hint = format!("←/→ preview · Enter keep · Esc back to {}", self.original);
        let code = code_font(s);
        let hw = width(&layout, &code, &hint);
        text(cr, &layout, &code, &hint, s.color("colors.name_tag"), bounds.x + (bounds.w - hw) / 2.0, (hint_y, 22.0));
        hits
    }

    pub fn new(themes: Vec<(String, [u32; 5])>, current: &str) -> Themes {
        let selected = themes.iter().position(|(n, _)| n == current).unwrap_or(0);
        let (names, strips) = themes.into_iter().unzip();
        Themes { names, strips, selected, original: current.to_string() }
    }

    pub fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> Outcome {
        let before = self.selected;
        let last = self.names.len().saturating_sub(1);
        match key {
            gdk::Key::Return | gdk::Key::KP_Enter => return Outcome::Theme(self.names[self.selected].clone()),
            gdk::Key::Right | gdk::Key::l | gdk::Key::j | gdk::Key::Down => self.selected = (self.selected + 1).min(last),
            gdk::Key::Left | gdk::Key::h | gdk::Key::k | gdk::Key::Up => self.selected = self.selected.saturating_sub(1),
            gdk::Key::Home => self.selected = 0,
            gdk::Key::End => self.selected = last,
            _ => {
                list_move(&mut self.selected, self.names.len(), key, state);
            }
        }
        if self.selected != before { Outcome::Preview(Some(self.names[self.selected].clone())) } else { Outcome::Keep }
    }

    /// A click on a strip: the selected one is kept, another one previews.
    pub fn click(&mut self, i: usize) -> Outcome {
        // The rows are from the last frame: the list may have changed since.
        if i >= self.names.len() {
            return Outcome::Keep;
        }
        if i == self.selected {
            return Outcome::Theme(self.names[i].clone());
        }
        self.selected = i;
        Outcome::Preview(Some(self.names[i].clone()))
    }

    /// Draws over the whole window (`bounds`); returns the strips' rects.
    pub fn draw(&self, cr: &Context, s: &Settings, bounds: Rect) -> Vec<(Rect, usize)> {
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.6);
        cr.rectangle(bounds.x, bounds.y, bounds.w, bounds.h);
        let _ = cr.fill();
        if crate::chrome::popups003(s) {
            return self.draw003(cr, s, bounds);
        }
        let mut hits = Vec::new();
        for (i, (rect, distance, side)) in strips(self.names.len(), self.selected, bounds).into_iter().enumerate() {
            if rect.x + rect.w < bounds.x || rect.x > bounds.x + bounds.w {
                continue;
            }
            let _ = cr.save();
            if distance > 0 {
                // A strip turned away from the viewer: its far edge drops (a shear about its centre).
                let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
                cr.translate(cx, cy);
                cr.transform(gtk4::cairo::Matrix::new(1.0, side * 0.12, 0.0, 1.0, 0.0, 0.0));
                cr.translate(-cx, -cy);
            }
            let alpha = if distance == 0 { 1.0 } else { (0.9 - 0.08 * distance as f64).max(0.35) };
            let colours = self.strips[i];
            let band = rect.h / colours.len() as f64;
            for (b, c) in colours.iter().enumerate() {
                cr.set_source_rgba(((c >> 16) & 0xff) as f64 / 255.0, ((c >> 8) & 0xff) as f64 / 255.0, (c & 0xff) as f64 / 255.0, alpha);
                cr.rectangle(rect.x, rect.y + b as f64 * band, rect.w, band + 0.5);
                let _ = cr.fill();
            }
            rgb(cr, s.color("colors.box"));
            cr.set_line_width(1.0);
            cr.rectangle(rect.x + 0.5, rect.y + 0.5, rect.w - 1.0, rect.h - 1.0);
            let _ = cr.stroke();
            if distance == 0 {
                // Hard shadow and a 2px ring in the theme's own Moss.
                rgb(cr, colours[3]);
                cr.set_line_width(2.0);
                cr.rectangle(rect.x - 4.0, rect.y - 4.0, rect.w + 8.0, rect.h + 8.0);
                let _ = cr.stroke();
            }
            let _ = cr.restore();
            hits.push((rect, i));
        }

        // Caption: one BBS bar with a slanted tag, like the popups' header.
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold) = (font(s, false), font(s, true));
        let name = &self.names[self.selected];
        let label = if name == "bbs" { "bbs · design 004".to_string() } else { name.clone() };
        let count = format!("{} / {}", self.selected + 1, self.names.len());
        let keys = [("← →", "browse"), ("Enter", "keep"), ("Esc", "back")];
        let tag_w = width(&layout, &bold, "themes") + 24.0 + SLANT;
        let label_w = width(&layout, &bold, &label);
        let keys_w: f64 = keys.iter().map(|(k, a)| width(&layout, &f, k) + 8.0 + width(&layout, &f, a) + 20.0).sum();
        let w = (tag_w + 14.0 + label_w + 20.0 + width(&layout, &f, &count) + 28.0 + keys_w).min(bounds.w - 32.0);
        let bar = Rect { x: bounds.x + (bounds.w - w) / 2.0, y: bounds.y + bounds.h - TRAY_BOTTOM - CAPTION_H, w, h: CAPTION_H };
        rgb(cr, s.color("colors.popup_shadow"));
        cr.rectangle(bar.x + 8.0, bar.y + 8.0, bar.w, bar.h);
        let _ = cr.fill();
        cr.rectangle(bar.x, bar.y, bar.w, bar.h);
        back(cr, s.color("colors.bar"));
        rgb(cr, s.color("colors.tools"));
        cr.move_to(bar.x, bar.y);
        cr.line_to(bar.x + tag_w, bar.y);
        cr.line_to(bar.x + tag_w - SLANT, bar.y + bar.h);
        cr.line_to(bar.x, bar.y + bar.h);
        cr.close_path();
        let _ = cr.fill();
        let band = (bar.y, bar.h);
        text(cr, &layout, &bold, "themes", s.color("colors.on_fill"), bar.x + 12.0, band);
        let mut x = bar.x + tag_w + 14.0;
        x += text(cr, &layout, &bold, &label, s.color("colors.fg"), x, band) + 20.0;
        x += text(cr, &layout, &f, &count, s.color("colors.bar_text"), x, band) + 28.0;
        for (k, a) in keys {
            x += text(cr, &layout, &f, k, s.color("colors.fg"), x, band) + 8.0;
            x += text(cr, &layout, &f, a, s.color("colors.bar_text"), x, band) + 20.0;
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_named_pipe_is_not_read_for_the_preview() {
        let dir = std::env::temp_dir().join(format!("vvim-fifo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(std::process::Command::new("mkfifo").arg(dir.join("pipe")).status().unwrap().success());
        let mut f = super::Files::new(&dir, Default::default());
        // Reading the pipe would block this test forever.
        f.walked(super::files_of(&dir, &[]));
        assert_eq!(f.preview.as_ref().map(|p| p.1.clone()), Some(vec!["(not a regular file)".to_string()]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_labels_take_any_modifier_text() {
        assert_eq!(super::key_label("alt+shift", "p"), "Alt+Shift+P");
        assert_eq!(super::key_label("é", "x"), "É+X");
    }

    use super::*;

    #[test]
    fn a_run_keeps_its_newest_lines_and_counts_the_rest() {
        let mut r = Run { id: 0, file: String::new(), command: String::new(), cwd: PathBuf::new(), lines: Vec::new(), dropped: 0, exit: None, started: Instant::now(), took: None, top: 0, follow: true };
        for i in 0..RUN_KEEP * 2 {
            r.push(i.to_string(), false);
        }
        assert!(r.lines.len() <= RUN_KEEP + RUN_KEEP / 4);
        assert_eq!(r.lines.len() + r.dropped, RUN_KEEP * 2);
        assert_eq!(r.lines.last().unwrap().0, (RUN_KEEP * 2 - 1).to_string());
    }

    #[test]
    fn the_caret_edits_in_the_middle() {
        let none = gdk::ModifierType::empty();
        let (mut t, mut c) = ("exmple.com/é".to_string(), 0);
        for k in [gdk::Key::Right, gdk::Key::Right] {
            edit_at(&mut t, &mut c, k, none);
        }
        edit_at(&mut t, &mut c, gdk::Key::a, none);
        assert_eq!((t.as_str(), c), ("example.com/é", 3));
        edit_at(&mut t, &mut c, gdk::Key::End, none);
        edit_at(&mut t, &mut c, gdk::Key::BackSpace, none);
        assert_eq!((t.as_str(), c), ("example.com/", 12));
        edit_at(&mut t, &mut c, gdk::Key::Home, none);
        edit_at(&mut t, &mut c, gdk::Key::Delete, none);
        assert_eq!(t, "xample.com/");
        let mut q = "abc".to_string();
        assert!(!edit_query(&mut q, gdk::Key::Left, none));
    }

    #[test]
    fn menus_skip_separators() {
        let item = |id: &'static str| (id.to_string(), id, false);
        let mut m = Menu { items: vec![item("a"), item("-"), item("b")], at: (0.0, 0.0), selected: 0, path: None };
        m.key(gdk::Key::j, gdk::ModifierType::empty());
        assert_eq!(m.selected, 2);
        m.key(gdk::Key::k, gdk::ModifierType::empty());
        assert_eq!(m.selected, 0);
        assert_eq!(m.key(gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Pick("a"));
    }

    #[test]
    fn fuzzy_prefers_the_file_name_and_runs() {
        let (name, hits) = fuzzy("py", "exports/physics.py").unwrap();
        let (dir, _) = fuzzy("py", "pyproject/readme").unwrap();
        assert!(name > dir, "a match in the file name wins");
        assert_eq!(hits, [16, 17], "the `py` of `.py`, in one piece");
        assert_eq!(fuzzy("pys", "a/physics.py").unwrap().1, [2, 4, 5], "else letters in order");
        assert!(fuzzy("zz", "a/b.py").is_none());
        let (run, _) = fuzzy("phys", "a/physics.py").unwrap();
        let (spread, _) = fuzzy("phys", "a/p_h_y_s.py").unwrap();
        assert!(run > spread);
        assert_eq!(fuzzy("", "x").unwrap().0, 0);
        assert_eq!(fuzzy("PH", "a/physics.py").unwrap().1, [2, 3], "case does not matter");
    }

    #[test]
    fn an_empty_menu_closes_on_any_key() {
        let mut m = Menu { items: Vec::new(), at: (0.0, 0.0), selected: 0, path: None };
        for key in [gdk::Key::j, gdk::Key::k, gdk::Key::Return, gdk::Key::Down] {
            assert!(matches!(m.key(key, gdk::ModifierType::empty()), Outcome::Close));
        }
    }

    #[test]
    fn menu_heading_is_skipped_and_folder_buttons_answer() {
        let item = |l: &str, id: &'static str| (l.to_string(), id, false);
        let mut m = Menu { items: vec![item("python for ~/p", MENU_HEADING), item(".venv · python 3.13", "py_pick"), item("-", "-"), item("install", "py_package")], at: (0.0, 0.0), selected: 1, path: None };
        m.key(gdk::Key::k, gdk::ModifierType::empty());
        assert_eq!(m.selected, 1, "k stays off the heading");
        m.key(gdk::Key::j, gdk::ModifierType::empty());
        assert_eq!(m.selected, 3, "j skips the separator");
        let dir = std::env::temp_dir().join(format!("vvim-folder-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a")).unwrap();
        let mut f = Folder::new(Some(&dir.join("a")), "1 a".into(), Vec::new());
        assert!(matches!(f.click_row(FOLDER_NEW), Outcome::Folder(_, true)));
        assert!(matches!(f.click_row(FOLDER_HERE), Outcome::Folder(_, false)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keys_group_repeats_into_one_row() {
        let k = Keys::new(&Settings::default());
        let row = |words: &str| k.rows.iter().find(|r| r.2 == words).map(|r| r.1.clone());
        assert_eq!(row("workspace 1–10").as_deref(), Some("Alt+1 … Alt+0"));
        assert_eq!(row("focus tile").as_deref(), Some("Alt+← → ↑ ↓"));
        assert_eq!(row("new terminal tile").as_deref(), Some("Alt+Enter"));
        assert_eq!(row("start debugging / continue").as_deref(), Some("F5"), "function keys are capitals");
        assert_eq!(k.rows[0].0, "workspaces", "groups in order");
    }

    #[test]
    fn recent_folders_move_to_the_top_once() {
        let text = add_recent("", Path::new("/a"), 10);
        let text = add_recent(&text, Path::new("/b"), 20);
        let text = add_recent(&text, Path::new("/a"), 30);
        assert_eq!(read_recent(&text), vec![(PathBuf::from("/a"), 30), (PathBuf::from("/b"), 20)]);
        assert_eq!(ago(7200), "2h ago");
        assert_eq!(ago(90_000), "yesterday");
    }

    #[test]
    fn selected_strip_is_large_and_the_row_follows_it() {
        let bounds = Rect { x: 0.0, y: 0.0, w: 1440.0, h: 810.0 };
        let s = strips(5, 2, bounds);
        assert_eq!((s[2].0.w, s[2].0.h), SELECTED_STRIP);
        assert!(((s[0].0.x + s[4].0.x + s[4].0.w) / 2.0 - 720.0).abs() < 1e-9, "a short row is centred");
        assert!(s[0].0.h < s[1].0.h, "further strips are smaller");
        let narrow = Rect { w: 600.0, ..bounds };
        let s = strips(40, 30, narrow);
        let mid = s[30].0.x + s[30].0.w / 2.0;
        assert!((mid - 300.0).abs() < 1e-9, "a long row keeps the selected strip in view: {mid}");
    }

    #[test]
    fn hover_leaves_the_half_cut_card_row_alone() {
        let mut p = SettingsPage::new(Vec::new(), Vec::new());
        (p.tab, p.cols, p.card_fit, p.card_top) = (Tab::Discover, 3, 2, 1);
        p.hover(8);
        assert_eq!(p.card, 8, "a card in the last whole row takes the focus");
        p.hover(9);
        assert_eq!(p.card, 8, "the cut row past the fit would scroll the grid");
    }

    #[test]
    fn sections_list_scrolls_on_its_own() {
        use crate::settings::{Settings, SECTIONS};
        let mut p = SettingsPage::new(Vec::new(), Vec::new());
        p.sec_fit = 4;
        p.wheel_sections(100);
        assert_eq!((p.sec_top, p.section), (SECTIONS.len() - 4, 0), "the wheel scrolls, the section stays");
        p.wheel_sections(-100);
        assert_eq!(p.sec_top, 0);
        for _ in 0..5 {
            p.key(&Settings::default(), gdk::Key::Tab, gdk::ModifierType::empty());
        }
        assert_eq!((p.section, p.sec_top), (5, 2), "Tab keeps the section in view");
    }

    #[test]
    fn narrow_sections_dropdown_moves_to_the_picked_section() {
        use crate::settings::Settings;
        let s = Settings::default();
        let mut p = SettingsPage::new(Vec::new(), Vec::new());
        assert_eq!(p.click(&s, SettingsHit::Sections, (0.0, 1.0)), Outcome::Keep);
        assert!(p.drop.is_some(), "the ❯ opens the sections");
        assert_eq!(p.click(&s, SettingsHit::Option(2), (0.0, 1.0)), Outcome::Keep, "no setting changes");
        assert_eq!((p.section, p.drop.is_none()), (2, true));
    }

    #[test]
    fn a_list_that_shrinks_under_the_selection_still_draws() {
        let mut s = crate::settings::Settings::default();
        let mut p = SettingsPage::new(Vec::new(), Vec::new());
        p.neovim = vec![crate::settings::neovim_add_def(), crate::settings::neovim_key_def("n", "<leader>w", "save")];
        for d in &p.neovim {
            s.set_neovim(d, "");
        }
        p.section = crate::settings::SECTIONS.iter().position(|n| *n == "nvim keymaps").unwrap();
        p.selected = 9;
        let img = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 1200, 800).unwrap();
        let cr = Context::new(&img).unwrap();
        let r = Rect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 };
        p.draw(&cr, &s, r, r);
        assert_eq!(p.selected, 1, "the selection moves onto the last row");
    }

    #[test]
    fn only_groups_no_setting_holds_get_a_heading() {
        let def = |k: &str| crate::settings::DEFS.iter().find(|d| d.key == k).unwrap();
        let rows: Vec<&'static crate::settings::Def> = ["tree.open", "tree.width", "tree.side", "tree.font_size", "tree.icon_size", "zen", "theme", "theme.omarchy", "window.opaque"].iter().map(|k| def(k)).collect();
        let headed = headed_groups(&rows);
        assert!(!headed.contains("sidebar"), "the sidebar switch holds its rows");
        assert!(headed.contains("tree sizes"), "sizes have no switch over them");
        assert!(!headed.contains("zen"), "one row is its own heading");
        assert!(headed.contains("colour"), "two switches side by side need a heading");
    }

    #[test]
    fn a_search_puts_the_named_setting_first() {
        let mut p = SettingsPage::new(Vec::new(), Vec::new());
        p.neovim = vec![
            crate::settings::neovim_def("scroll", "displaying text", "Number of lines to scroll", "number", &[], "0"),
            crate::settings::neovim_def("number", "displaying text", "print the line number in front of each line", "boolean", &[], "false"),
        ];
        for typed in ["number", ":set number", "numbers", "NUMBER"] {
            p.query = typed.into();
            assert_eq!(p.rows().first().map(|d| d.key), Some("nvim:number"), "{typed}");
        }
        p.query = "sidebar".into();
        assert!(p.rows().iter().any(|d| d.key == "tree.row_height"), "a section's name finds its rows");
        p.query = "numb".into();
        assert_eq!(p.rows().first().map(|d| d.key), Some("nvim:number"), "a name starting with it beats help mentioning it");
    }

    #[test]
    fn settings_page_steps_toggles_and_cycles() {
        use crate::settings::{Settings, Val, SECTIONS};
        let s = Settings::default();
        let mut p = SettingsPage::new(Vec::new(), Vec::new());
        // The Neovim sections fill when Neovim reports its options (`neovim_rows`).
        assert!(SECTIONS.iter().enumerate().filter(|(_, n)| !n.starts_with("nvim ")).all(|(i, _)| {
            p.section = i;
            !p.rows().is_empty()
        }), "no empty section");
        p.section = SECTIONS.iter().position(|n| *n == "layout").unwrap();
        let layout = p.rows().iter().position(|d| d.key == "layout").unwrap();
        p.selected = layout;
        assert_eq!(p.key(&s, gdk::Key::Right, gdk::ModifierType::empty()), Outcome::Set("layout", Val::Text("niri".into())));
        assert_eq!(p.key(&s, gdk::Key::Left, gdk::ModifierType::empty()), Outcome::Set("layout", Val::Text("vertical".into())));
        p.query = "line height".into();
        p.selected = 0;
        assert_eq!(p.key(&s, gdk::Key::Right, gdk::ModifierType::empty()), Outcome::Set("code.line_height", Val::Num(1.75)));
        p.query = "blink".into();
        assert_eq!(p.key(&s, gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Set("cursor.blink", Val::Bool(false)));
        let mut plugins = SettingsPage::new(Vec::new(), vec![crate::settings::plugin_def("gitsigns.nvim", true)]);
        plugins.section = SECTIONS.iter().position(|n| *n == "plugins").unwrap();
        plugins.selected = plugins.rows().iter().position(|d| d.key == "plugin:gitsigns.nvim").unwrap();
        assert_eq!(plugins.key(&s, gdk::Key::space, gdk::ModifierType::empty()), Outcome::Set("plugins.off", Val::Text("gitsigns.nvim".into())));
        // Discover lists the catalog's plugins lazy.nvim lacks; Enter opens a card's details, Esc closes them.
        plugins.catalog = vec![(crate::settings::catalog_def("lewis6991/gitsigns.nvim", "Git"), "Signs.".into()), (crate::settings::catalog_def("folke/trouble.nvim", "Diagnostics"), "A list.".into())];
        assert!(!plugins.rows().iter().any(|d| d.key.starts_with("github:")), "Installed lists no catalog rows");
        assert!(!plugins.rows().iter().any(|d| d.key == "plugins.off"), "the rows' switches already show the off list");
        plugins.key(&s, gdk::Key::Tab, gdk::ModifierType::CONTROL_MASK);
        assert_eq!(plugins.tab, Tab::Discover);
        assert_eq!(plugins.cards().iter().map(|(d, _)| d.key).collect::<Vec<_>>(), ["github:folke/trouble.nvim"]);
        assert_eq!(plugins.categories(), ["Git", "Diagnostics"]);
        plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty());
        assert_eq!(plugins.details.map(|d| d.key), Some("github:folke/trouble.nvim"));
        assert!(matches!(plugins.info.get("folke/trouble.nvim").map(|i| &i.image), Some(ShotImage::Ask)), "the details view asks for its picture");
        // Round 1: a click on the picture keeps the page open (`OpenBeside`), never `Open`, which closes it.
        let pic = std::env::temp_dir().join("vvim-test-shot.png");
        let img = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, 4, 4).unwrap();
        plugins.info.get_mut("folke/trouble.nvim").unwrap().image = ShotImage::Image(img, pic.clone());
        assert_eq!(plugins.click(&s, SettingsHit::Shot, (0.0, 1.0)), Outcome::OpenBeside(pic.clone()));
        assert!(plugins.details.is_some());
        // ←/→ walk the buttons (Install, README, Open picture, GitHub); Enter presses the focused one.
        plugins.key(&s, gdk::Key::Right, gdk::ModifierType::empty());
        plugins.key(&s, gdk::Key::Right, gdk::ModifierType::empty());
        assert_eq!(plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty()), Outcome::OpenBeside(pic));
        plugins.key(&s, gdk::Key::Right, gdk::ModifierType::empty());
        assert_eq!(plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Web("https://github.com/folke/trouble.nvim".into()));
        plugins.lightbox = true;
        plugins.key(&s, gdk::Key::Escape, gdk::ModifierType::empty());
        assert!(!plugins.lightbox && plugins.details.is_some(), "Esc closes the full-size picture first");
        assert_eq!(plugins.key(&s, gdk::Key::space, gdk::ModifierType::empty()), Outcome::Set("github:folke/trouble.nvim", crate::settings::Val::Bool(true)));
        plugins.key(&s, gdk::Key::Escape, gdk::ModifierType::empty());
        assert!(plugins.details.is_none());
        // A chip narrows Discover to its category.
        plugins.key(&s, gdk::Key::Right, gdk::ModifierType::CONTROL_MASK);
        assert!(plugins.cards().is_empty(), "Git's only plugin is installed");
        plugins.chip = 0;
        // The category menu: its pick filters Discover the same way.
        plugins.click(&s, SettingsHit::Chip(usize::MAX), (0.0, 1.0));
        plugins.key(&s, gdk::Key::Down, gdk::ModifierType::empty());
        plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty());
        assert!(plugins.drop.is_none() && plugins.chip == 1);
        plugins.chip = 0;
        // Typing searches the plugins, not the settings; GitHub's finds join the cards.
        for k in [gdk::Key::g, gdk::Key::i, gdk::Key::t] {
            plugins.key(&s, k, gdk::ModifierType::empty());
        }
        assert!(plugins.plugin_focus);
        assert_eq!((plugins.plugin_query.as_str(), plugins.query.as_str()), ("git", ""));
        plugins.found = vec![crate::settings::github_def("lewis6991/gitsigns.nvim", "", 1), crate::settings::github_def("x/git-blame.nvim", "", 1)];
        assert_eq!(plugins.cards().iter().map(|(d, _)| d.key).collect::<Vec<_>>(), ["github:x/git-blame.nvim"]);
        plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty());
        assert!(!plugins.plugin_focus);
        // Installed: the search filters your plugins; Updates: row 0 updates them all.
        plugins.key(&s, gdk::Key::ISO_Left_Tab, gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK);
        assert_eq!(plugins.tab, Tab::Installed);
        assert_eq!(plugins.rows().iter().map(|d| d.key).collect::<Vec<_>>(), ["plugin:gitsigns.nvim"]);
        plugins.tab = Tab::Updates;
        plugins.updates = Some(Ok(vec!["gitsigns.nvim".into()]));
        plugins.plugin_query.clear();
        assert_eq!(plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Update(None));
        plugins.key(&s, gdk::Key::Down, gdk::ModifierType::empty());
        assert_eq!(plugins.key(&s, gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Update(Some("gitsigns.nvim".into())));
        plugins.tab = Tab::Installed;
        plugins.plugin_query = "git".into();
        plugins.query = "git".into();
        assert!(plugins.rows().iter().all(|d| !d.key.starts_with("github:")), "the settings search never lists GitHub");
        let mut setup = SettingsPage::setup(vec!["bbs".into(), "kanagawa-dragon".into()], vec![crate::settings::plugin_def("gitsigns.nvim", true)]);
        assert!(crate::settings::SETUP_SECTIONS.iter().enumerate().all(|(i, name)| {
            setup.section = i;
            setup.rows().is_empty() == matches!(*name, "welcome" | "done")
        }), "rows on every setup step but welcome and done");
        setup.section = 2;
        setup.key(&s, gdk::Key::F2, gdk::ModifierType::empty());
        assert!(!setup.setup && setup.section == 0, "F2 switches to all settings");
        setup.key(&s, gdk::Key::F2, gdk::ModifierType::empty());
        assert!(setup.setup, "and back to the setup");
        let mut r = Rebind::new(Box::new(SettingsPage::new(Vec::new(), Vec::new())), "zen");
        let none = gdk::ModifierType::empty();
        assert!(matches!(r.key(gdk::Key::y, gdk::ModifierType::ALT_MASK), RebindStep::Keep) && r.combo.is_none(), "keys wait for change");
        assert!(matches!(r.key(gdk::Key::Return, none), RebindStep::Keep) && r.capturing);
        r.key(gdk::Key::Alt_L, gdk::ModifierType::ALT_MASK);
        assert!(r.combo.is_none(), "a modifier alone isn't a combination");
        r.key(gdk::Key::Escape, gdk::ModifierType::ALT_MASK);
        assert_eq!(r.combo.as_deref(), Some("alt+escape"), "held Esc is captured");
        r.key(gdk::Key::q, none);
        assert!(matches!(r.button(0), RebindStep::Keep), "plain keys can't be done");
        r.key(gdk::Key::Y, gdk::ModifierType::ALT_MASK | gdk::ModifierType::SHIFT_MASK);
        assert!(matches!(r.key(gdk::Key::Return, none), RebindStep::Done(c) if c == "alt+shift+y"));
        assert!(matches!(r.key(gdk::Key::Escape, none), RebindStep::Back));
        let mut web = SettingsPage::web(Vec::new(), Vec::new());
        assert!(crate::settings::WEB_SECTIONS.iter().enumerate().all(|(i, _)| {
            web.section = i;
            !web.rows().is_empty()
        }), "no empty browser section");
        web.query = "cookie".into();
        assert!(!web.rows().is_empty() && web.rows().iter().all(|d| d.key.starts_with("browser.")), "the browser page has only the browser's rows");
        let mut all = SettingsPage::new(Vec::new(), Vec::new());
        all.query = "cookie".into();
        assert!(all.rows().iter().all(|d| !d.key.starts_with("browser.")), "and the settings page none of them");
        setup.section = 1;
        assert_eq!(setup.key(&s, gdk::Key::Right, gdk::ModifierType::empty()), Outcome::Set("theme", Val::Text("bbs".into())));
        setup.section = 0;
        assert_eq!(setup.key(&s, gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Close, "Enter on the welcome starts with the defaults");
        setup.query = "tree".into();
        assert!(setup.rows().iter().all(|d| crate::settings::setup_section(d.key).is_some()), "search stays in the setup's rows");
    }

    #[test]
    fn dropdown_offers_typed_text_and_ticks_lists() {
        let s = Settings::default();
        let value = |v: &str| (Opt::Value(v.into()), v.to_string());
        let mut drop = Dropdown { key: "plugins.off", options: vec![value("blink.cmp"), value("gitsigns.nvim")], multi: true, free: true, query: "git".into(), selected: 0, top: 0, fonts: false, swatches: Vec::new() };
        let shown: Vec<String> = drop.shown().into_iter().map(|(_, l)| l).collect();
        assert_eq!(shown, ["add \"git\"", "gitsigns.nvim"]);
        assert_eq!(drop.choose(&s, 1), (Outcome::Set("plugins.off", crate::settings::Val::Text("gitsigns.nvim".into())), false));
        assert!(drop.query.is_empty(), "a tick clears the filter");
        assert_eq!(drop.shown()[drop.selected].1, "gitsigns.nvim", "the highlight stays on the ticked name");
        drop.query = "new.nvim".into();
        drop.choose(&s, 0);
        assert!(drop.shown().iter().any(|(_, l)| l == "new.nvim"), "an added name stays listed");
        drop.query = "gitsigns.nvim".into();
        assert_eq!(drop.shown().len(), 1, "an exact option isn't offered twice");
    }

    #[test]
    fn variables_filter_and_pick() {
        let row = |n: &str, t: &str| [n.to_string(), t.to_string(), String::new(), String::new()];
        let mut v = Variables::new(3, vec![row("df", "DataFrame"), row("g", "float"), row("t", "ndarray")]);
        for k in [gdk::Key::f, gdk::Key::l] {
            v.key(k, gdk::ModifierType::empty());
        }
        assert_eq!(v.picked().as_deref(), Some("g"), "type names match too");
        assert_eq!(v.key(gdk::Key::Return, gdk::ModifierType::empty()), Outcome::Pick("variable"));
    }

    #[test]
    fn query_editing() {
        let mut q = String::from("src/main.rs");
        assert!(edit_query(&mut q, gdk::Key::w, gdk::ModifierType::CONTROL_MASK));
        assert_eq!(q, "src/main.");
        assert!(edit_query(&mut q, gdk::Key::BackSpace, gdk::ModifierType::empty()));
        assert_eq!(q, "src/main");
        assert!(edit_query(&mut q, gdk::Key::a, gdk::ModifierType::empty()));
        assert_eq!(q, "src/maina");
        assert!(!edit_query(&mut q, gdk::Key::p, gdk::ModifierType::ALT_MASK));
    }

    #[test]
    fn paths_shorten_under_home() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(short_path(&home.join("a/b/c/lab/numpy")), "~/…/lab/numpy");
        assert_eq!(short_path(&home.join("x")), "~/x");
        assert_eq!(short_path(Path::new("/tmp/a/b/c/numpy")), "/…/c/numpy");
    }
}
