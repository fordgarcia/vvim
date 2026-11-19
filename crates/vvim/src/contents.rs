// SPDX-License-Identifier: GPL-3.0-or-later
//! The contents panel (Alt+Shift+O): at a document tile's left, its headings (PDF bookmarks or
//! larger type, Markdown `#` lines, a notebook's outline) and a PDF's pages as thumbnails;
//! a click goes there.

use crate::chrome::{frame, label, select_fill};
use crate::render::rgb;
use crate::settings::Settings;
use gtk4::cairo::Context;
use vvim_core::tiles::Rect;

/// Where a heading is: a buffer row (Markdown, notebooks), or a PDF page and how far down it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    Row(u64),
    Page(usize, f64),
}

/// A document heading: level 1 is the largest.
#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub at: At,
}

/// A tile's open panel: which tab shows and how far its list is scrolled (px).
#[derive(Default)]
pub struct Panel {
    pub pages: bool,
    pub top: f64,
    /// The page the thumbnails last followed, so they keep up with the reading.
    pub seen: Option<usize>,
    /// The list's height last drawn, for the wheel.
    pub height: f64,
    /// The heading last clicked and the view's top it left (set on the next draw): it stays
    /// the current one until the view moves, as the room above it would light the one before.
    pub picked: Option<(usize, Option<f64>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Tab(bool),
    Heading(usize),
    Page(usize),
    Close,
}

/// The tab row's height, and the room under each thumbnail for its page number.
pub const HEAD: f64 = 34.0;
pub const LABEL: f64 = 18.0;

/// The panel's background over the tile's `bg`, and its edge line on the right.
pub fn back(cr: &Context, s: &Settings, r: Rect, bg: u32) {
    let shade = if crate::chrome::vrex(s) { s.color("colors.window") } else { s.color("colors.bar") };
    rgb(cr, crate::themes::mix(bg, shade, 0.5));
    cr.rectangle(r.x, r.y, r.w, r.h);
    let _ = cr.fill();
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x + r.w - 1.0, r.y, 1.0, r.h);
    let _ = cr.fill();
}

/// The tab row: "headings", "pages" (a PDF only), the chosen one underlined; × closes the panel.
pub fn head(cr: &Context, s: &Settings, r: Rect, pdf: bool, on_pages: bool) -> Vec<(Rect, Hit)> {
    let layout = pangocairo::functions::create_layout(cr);
    let mut hits = Vec::new();
    let mut x = r.x + 12.0;
    let tabs: &[(&str, bool)] = if pdf { &[("headings", false), ("pages", true)] } else { &[("headings", false)] };
    for (name, pages) in tabs {
        let on = *pages == on_pages;
        let font = frame(s, s.ui_px("tree.font_size"), on);
        let w = label(cr, &layout, &font, name, s.color(if on { "colors.fg" } else { "colors.name_tag" }), x, (r.y, HEAD - 2.0));
        if on {
            rgb(cr, s.color("colors.focus"));
            cr.rectangle(x, r.y + HEAD - 6.0, w, 2.0);
            let _ = cr.fill();
        }
        hits.push((Rect { x: x - 6.0, y: r.y, w: w + 12.0, h: HEAD }, Hit::Tab(*pages)));
        x += w + 18.0;
    }
    let close = Rect { x: r.x + r.w - 31.0, y: r.y + (HEAD - 24.0) / 2.0, w: 24.0, h: 24.0 };
    crate::chrome::icon(cr, "close", close, s.color("colors.name_tag"));
    hits.push((close, Hit::Close));
    rgb(cr, s.color("colors.gap"));
    cr.rectangle(r.x, r.y + HEAD - 1.0, r.w - 1.0, 1.0);
    let _ = cr.fill();
    hits
}

/// The headings under the tab row, scrolled `top` px, indented by level, the one being read
/// (`current`) filled; `None`: still being read. Returns the rows' hits and the list's height.
pub fn headings(cr: &Context, s: &Settings, r: Rect, list: Option<&[Heading]>, current: Option<usize>, top: f64, empty: &str) -> (Vec<(Rect, Hit)>, f64) {
    let layout = pangocairo::functions::create_layout(cr);
    let muted = s.color("colors.name_tag");
    let Some(list) = list.filter(|l| !l.is_empty()) else {
        let font = frame(s, s.ui_px("tree.font_size") - 1.0, false);
        layout.set_width(((r.w - 24.0).max(1.0) * gtk4::pango::SCALE as f64) as i32);
        layout.set_wrap(gtk4::pango::WrapMode::WordChar);
        label(cr, &layout, &font, if list.is_none() { "Reading headings…" } else { empty }, muted, r.x + 12.0, (r.y + 8.0, 40.0));
        return (Vec::new(), 0.0);
    };
    let row = s.num("tree.row_height");
    let (font, bold) = (frame(s, s.ui_px("tree.font_size"), false), frame(s, s.ui_px("tree.font_size"), true));
    let mut hits = Vec::new();
    let _ = cr.save();
    cr.rectangle(r.x, r.y, r.w, r.h);
    cr.clip();
    for (i, h) in list.iter().enumerate() {
        let y = r.y + 6.0 + i as f64 * row - top;
        if y + row < r.y || y > r.y + r.h {
            continue;
        }
        let rr = Rect { x: r.x + 6.0, y, w: r.w - 13.0, h: row };
        if current == Some(i) {
            select_fill(cr, rr, s.num("rice.radius").min(6.0), s.color("colors.select"), Some(s.color("colors.focus")));
        }
        let x = rr.x + 10.0 + (h.level.clamp(1, 6) - 1) as f64 * 14.0;
        let _ = cr.save();
        cr.rectangle(x, y, (rr.x + rr.w - 6.0 - x).max(0.0), row);
        cr.clip();
        layout.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        layout.set_width(((rr.x + rr.w - 6.0 - x).max(1.0) * gtk4::pango::SCALE as f64) as i32);
        let colour = if h.level == 1 || current == Some(i) { s.color("colors.fg") } else { s.color("colors.bar_text") };
        label(cr, &layout, if h.level == 1 { &bold } else { &font }, &h.text, colour, x, (y, row));
        let _ = cr.restore();
        hits.push((rr, Hit::Heading(i)));
    }
    let _ = cr.restore();
    (hits, list.len() as f64 * row + 12.0)
}

/// Under each thumbnail `Pdfs::thumbs` drew: its page number, and a ring round the page being read.
pub fn page_labels(cr: &Context, s: &Settings, thumbs: &[(Rect, usize)], current: usize) -> Vec<(Rect, Hit)> {
    let layout = pangocairo::functions::create_layout(cr);
    let font = frame(s, s.ui_px("tree.font_size") - 1.0, false);
    let mut hits = Vec::new();
    for (r, page) in thumbs {
        let on = *page == current;
        if on {
            rgb(cr, s.color("colors.focus"));
            cr.set_line_width(2.0);
            cr.rectangle(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0);
            let _ = cr.stroke();
        }
        let n = (page + 1).to_string();
        layout.set_font_description(Some(&font));
        layout.set_text(&n);
        let w = layout.pixel_size().0 as f64;
        label(cr, &layout, &font, &n, s.color(if on { "colors.fg" } else { "colors.name_tag" }), r.x + (r.w - w) / 2.0, (r.y + r.h + 2.0, LABEL));
        hits.push((Rect { h: r.h + LABEL, ..*r }, Hit::Page(*page)));
    }
    hits
}

/// The heading being read: the last one at or before `here`.
pub fn current(list: &[Heading], here: At) -> Option<usize> {
    let before = |at: &At| match (at, here) {
        (At::Row(r), At::Row(h)) => *r <= h,
        (At::Page(p, f), At::Page(hp, hf)) => (*p, *f) <= (hp, hf + 1e-6),
        _ => false,
    };
    list.iter().rposition(|h| before(&h.at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heading_being_read_is_the_last_one_above() {
        let h = |at| Heading { level: 1, text: String::new(), at };
        let list = [h(At::Page(0, 0.1)), h(At::Page(2, 0.0)), h(At::Page(2, 0.5))];
        assert_eq!(current(&list, At::Page(0, 0.0)), None);
        assert_eq!(current(&list, At::Page(2, 0.2)), Some(1));
        assert_eq!(current(&list, At::Page(9, 0.0)), Some(2));
        assert_eq!(current(&[h(At::Row(4)), h(At::Row(9))], At::Row(9)), Some(1));
    }
}
