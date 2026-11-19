// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing: one cairo surface per grid, where only rows Neovim changed are repainted
//! (a scroll shifts the pixels already there); the window then just places the surfaces,
//! letting a scrolled region glide into place. Also the cursor.

use crate::screen::{Attr, Screen, Scroll};
use gtk4::cairo::{self, Context, ImageSurface};
use gtk4::pango;
use std::collections::HashMap;
use std::cell::Cell;
use std::time::Instant;

pub fn rgb(cr: &Context, c: u32) {
    cr.set_source_rgb(((c >> 16) & 0xff) as f64 / 255.0, ((c >> 8) & 0xff) as f64 / 255.0, (c & 0xff) as f64 / 255.0);
}

thread_local! {
    /// How opaque backgrounds are (`window.transparency` turned around); all drawing is on the GTK thread.
    static OPACITY: Cell<f64> = const { Cell::new(1.0) };
}

pub fn set_transparency(share: f64) {
    OPACITY.set(1.0 - share.clamp(0.0, 0.9));
}

pub fn see_through() -> bool {
    OPACITY.get() < 1.0
}

/// Whether `share` is what the backgrounds are drawn with now.
pub fn transparency_is(share: f64) -> bool {
    (OPACITY.get() - (1.0 - share.clamp(0.0, 0.9))).abs() < 1e-9
}

/// Background `c` as the source, replacing what is under it: backgrounds drawn over each
/// other (window, tile, bar) then stay one see-through layer instead of adding up.
fn back_source(cr: &Context, c: u32) {
    cr.set_source_rgba(((c >> 16) & 0xff) as f64 / 255.0, ((c >> 8) & 0xff) as f64 / 255.0, (c & 0xff) as f64 / 255.0, OPACITY.get());
    cr.set_operator(cairo::Operator::Source);
}

/// Fills the current path with background `c`, see-through by `window.transparency`.
pub fn back(cr: &Context, c: u32) {
    back_source(cr, c);
    let _ = cr.fill();
    cr.set_operator(cairo::Operator::Over);
}

/// `back` for the whole clip.
pub fn back_all(cr: &Context, c: u32) {
    back_source(cr, c);
    let _ = cr.paint();
    cr.set_operator(cairo::Operator::Over);
}

pub struct Painter {
    /// Cell width and height in px.
    pub cell: (f64, f64),
    pub font: pango::FontDescription,
    /// Device pixels per px: the display's real scale (1.25…), so placing a surface on
    /// the window copies pixels instead of resampling them every frame.
    pub scale: f64,
    /// Top of the text inside a cell (centres the font's line in the taller cell).
    text_y: f64,
    surfaces: HashMap<u64, ImageSurface>,
    /// Grid 1's rows above the ones VVIM shows (the command line, the global statusline):
    /// its surface holds only the bottom rows, so it isn't a second window-sized picture.
    outer_skip: usize,
    /// Smooth scrolling: how long a scroll glides (ms; 0 = off), and the glides running.
    pub glide_ms: f64,
    glides: HashMap<u64, Glide>,
}

/// A scrolled region on its way: the new picture starts `delta` px off (and the old one,
/// `from`, beside it) and eases to its place.
struct Glide {
    from: ImageSurface,
    top: f64,
    width: f64,
    height: f64,
    delta: f64,
    start: Instant,
    ms: f64,
}

impl Glide {
    fn offset(&self) -> f64 {
        let p = (self.start.elapsed().as_secs_f64() * 1000.0 / self.ms).min(1.0);
        self.delta * (1.0 - p).powi(3)
    }
}

/// Cell size and text offset for `font` at `line_height` × its size.
pub fn metrics(context: &pango::Context, font: &pango::FontDescription, line_height: f64) -> ((f64, f64), f64) {
    let layout = pango::Layout::new(context);
    layout.set_font_description(Some(font));
    layout.set_text(&"M".repeat(100));
    let (_, logical) = layout.extents();
    let w = logical.width() as f64 / pango::SCALE as f64 / 100.0;
    let text_h = logical.height() as f64 / pango::SCALE as f64;
    let size = font.size() as f64 / pango::SCALE as f64;
    let h = (size * line_height).max(text_h).round();
    ((w, h), ((h - text_h) / 2.0).floor())
}

impl Painter {
    pub fn new(context: &pango::Context, font: pango::FontDescription, line_height: f64, scale: f64) -> Painter {
        let ((cw, ch), text_y) = metrics(context, &font, line_height);
        // Rows on whole device pixels: a scroll's shifted rows then stay sharp.
        let cell = (cw, (ch * scale).round() / scale);
        Painter { cell, font, scale, text_y, surfaces: HashMap::new(), outer_skip: 0, glide_ms: 0.0, glides: HashMap::new() }
    }

    /// Drops every picture, so the next `update` paints all rows again (a new transparency).
    pub fn forget(&mut self) {
        self.surfaces.clear();
    }

    pub fn surface(&self, grid: u64) -> Option<&ImageSurface> {
        self.surfaces.get(&grid)
    }

    /// Places `grid`'s surface at `(x, y)`, mid-glide where it scrolled.
    pub fn paint(&self, cr: &Context, grid: u64, x: f64, y: f64) {
        let Some(surface) = self.surfaces.get(&grid) else { return };
        let y = if grid == 1 { y + self.outer_skip as f64 * self.cell.1 } else { y };
        let (x, y) = (self.snap(x), self.snap(y));
        let _ = cr.save();
        // A see-through picture replaces what is under it (its tile's own background).
        cr.set_operator(cairo::Operator::Source);
        if cr.set_source_surface(surface, x, y).is_ok() {
            cr.rectangle(x, y, surface.width() as f64 / self.scale, surface.height() as f64 / self.scale);
            let _ = cr.fill();
        }
        let Some(g) = self.glides.get(&grid) else {
            let _ = cr.restore();
            return;
        };
        let off = self.snap(g.offset());
        if off.abs() < 0.5 {
            let _ = cr.restore();
            return;
        }
        cr.rectangle(x, y + g.top, g.width, g.height);
        cr.clip();
        // The new picture shifted by `off`; the old one fills the rows it hasn't reached.
        if cr.set_source_surface(surface, x, y + off).is_ok() {
            cr.rectangle(x, y + g.top + off, g.width, g.height);
            let _ = cr.fill();
        }
        let old = y + g.top + off - g.delta;
        if cr.set_source_surface(&g.from, x, old).is_ok() {
            cr.rectangle(x, old, g.width, g.height);
            let _ = cr.fill();
        }
        let _ = cr.restore();
    }

    /// `v` on a whole device pixel: off it, cairo resamples the whole surface (slow).
    pub fn snap(&self, v: f64) -> f64 {
        (v * self.scale).round() / self.scale
    }

    /// How far `grid`'s picture is from its place (the cursor rides along).
    pub fn glide_offset(&self, grid: u64) -> f64 {
        self.glides.get(&grid).map_or(0.0, Glide::offset)
    }

    /// Whether a glide still moves (the window keeps redrawing until none does).
    pub fn gliding(&mut self) -> bool {
        self.glides.retain(|_, g| g.start.elapsed().as_secs_f64() * 1000.0 < g.ms);
        !self.glides.is_empty()
    }

    /// Moves the pixels of `scroll` in `id`'s surface; a tile's whole-width scroll also
    /// starts a glide from what is on screen now.
    fn shift(&mut self, id: u64, s: &Scroll, glide: bool) {
        let (cw, ch) = self.cell;
        let scale = self.scale;
        let n = s.rows.unsigned_abs() as usize;
        let span = s.bot.saturating_sub(s.top);
        if n == 0 || n >= span || s.right <= s.left {
            return;
        }
        let (x, width) = (s.left as f64 * cw, (s.right - s.left) as f64 * cw);
        let region = |w: f64, h: f64| {
            let surface = ImageSurface::create(cairo::Format::ARgb32, (w * scale).ceil() as i32, (h * scale).ceil() as i32).ok()?;
            surface.set_device_scale(scale, scale);
            Some(surface)
        };
        if glide {
            let (top, height) = (s.top as f64 * ch, span as f64 * ch);
            if let Some(from) = region(width, height)
                && let Ok(cr) = Context::new(&from)
            {
                self.paint(&cr, id, -x, -top);
                drop(cr);
                let left = self.glides.get(&id).map_or(0.0, Glide::offset);
                let delta = (left + s.rows as f64 * ch).clamp(-height, height);
                self.glides.insert(id, Glide { from, top, width, height, delta, start: Instant::now(), ms: self.glide_ms });
            }
        }
        let keep = (span - n) as f64 * ch;
        let (from, to) = if s.rows > 0 { (s.top + n, s.top) } else { (s.top, s.top + n) };
        let Some(surface) = self.surfaces.get(&id) else { return };
        let Some(tmp) = region(width, keep) else { return };
        if let Ok(cr) = Context::new(&tmp)
            && cr.set_source_surface(surface, -x, -(from as f64) * ch).is_ok()
        {
            let _ = cr.paint();
        }
        if let Ok(cr) = Context::new(surface)
            && cr.set_source_surface(&tmp, x, to as f64 * ch).is_ok()
        {
            cr.set_operator(cairo::Operator::Source);
            cr.rectangle(x, to as f64 * ch, width, keep);
            let _ = cr.fill();
        }
    }

    /// Repaints every grid's dirty rows into its surface, after shifting scrolled pixels;
    /// grid 1 keeps only its last `outer_rows`.
    pub fn update(&mut self, screen: &mut Screen, outer_rows: usize) {
        let Screen { grids, hl, fg, bg, sp, wins, floats, msg, hidden, .. } = screen;
        // Windows on other workspaces keep only their cells: shown again, they get a new surface, fully painted.
        self.surfaces.retain(|g, _| grids.contains_key(g) && !hidden.contains(g));
        self.glides.retain(|g, _| grids.contains_key(g));
        let (cw, ch) = self.cell;
        let scale = self.scale;
        for (&id, grid) in grids.iter_mut() {
            let scrolls = std::mem::take(&mut grid.scrolls);
            if hidden.contains(&id) || !grid.dirty.iter().any(|&d| d) && scrolls.is_empty() && self.surfaces.contains_key(&id) {
                continue;
            }
            let skip = if id == 1 { grid.h.saturating_sub(outer_rows) } else { 0 };
            if id == 1 {
                self.outer_skip = skip;
                grid.dirty[..skip].fill(false);
            }
            let (pw, ph) = ((grid.w as f64 * cw * scale).ceil() as i32, ((grid.h - skip) as f64 * ch * scale).ceil() as i32);
            let fits = self.surfaces.get(&id).is_some_and(|s| s.width() == pw.max(1) && s.height() == ph.max(1));
            if !fits {
                let Ok(surface) = ImageSurface::create(cairo::Format::ARgb32, pw.max(1), ph.max(1)) else { continue };
                surface.set_device_scale(scale, scale);
                // Rounding up leaves a sliver past the last cell: give it the background.
                if let Ok(cr) = Context::new(&surface) {
                    back_all(&cr, *bg);
                }
                self.surfaces.insert(id, surface);
                grid.dirty.fill(true);
            } else if id == 1 {
                // A few rows: repainting them beats shifting pixels by a row offset.
                if !scrolls.is_empty() {
                    grid.dirty[skip..].fill(true);
                }
            } else {
                // Only tiles glide (not floats, the message area or the outer grid).
                let tile = id != 1 && wins.contains_key(&id) && !floats.contains_key(&id) && msg.is_none_or(|(m, _)| m != id);
                for s in &scrolls {
                    self.shift(id, s, tile && self.glide_ms > 0.0 && s.left == 0 && s.right >= grid.w);
                }
            }
            let Ok(cr) = Context::new(&self.surfaces[&id]) else { continue };
            let layout = pangocairo::functions::create_layout(&cr);
            let colours = Colours { fg: *fg, bg: *bg, sp: *sp };
            for r in skip..grid.h {
                if grid.dirty[r] {
                    self.paint_row(&cr, &layout, grid.row(r), (r - skip) as f64 * ch, hl, colours);
                    grid.dirty[r] = false;
                }
            }
        }
    }

    /// One row as runs of one highlight: backgrounds, then text and lines.
    fn paint_row(&self, cr: &Context, layout: &pango::Layout, row: &[(String, u64)], y: f64, hl: &HashMap<u64, Attr>, defaults: Colours) {
        let (cw, ch) = self.cell;
        cr.rectangle(0.0, y, (row.len() + 1) as f64 * cw, ch);
        back(cr, defaults.bg);
        let mut c = 0;
        while c < row.len() {
            let id = row[c].1;
            let start = c;
            let mut text = String::new();
            while c < row.len() && row[c].1 == id {
                text.push_str(&row[c].0);
                c += 1;
            }
            let attr = hl.get(&id).cloned().unwrap_or_default();
            let (fg, bg) = colours(&attr, defaults);
            let (x, w) = (start as f64 * cw, (c - start) as f64 * cw);
            if bg != defaults.bg {
                rgb(cr, bg);
                cr.rectangle(x, y, w, ch);
                let _ = cr.fill();
            }
            if !text.trim().is_empty() {
                self.text(cr, layout, &text, &attr, fg, (x, y, w));
            }
            let line = |cr: &Context, at: f64, colour: u32| {
                rgb(cr, colour);
                cr.rectangle(x, y + at, w, 1.0);
                let _ = cr.fill();
            };
            if attr.underline {
                line(cr, ch - 2.0, attr.sp.unwrap_or(fg));
            }
            if attr.underdouble {
                line(cr, ch - 4.0, attr.sp.unwrap_or(fg));
                line(cr, ch - 2.0, attr.sp.unwrap_or(fg));
            }
            if attr.underdotted {
                rgb(cr, attr.sp.unwrap_or(fg));
                let mut px = x;
                while px < x + w {
                    cr.rectangle(px, y + ch - 2.0, 2.0, 1.0);
                    px += 4.0;
                }
                let _ = cr.fill();
            }
            if attr.strikethrough {
                line(cr, ch / 2.0, fg);
            }
            if attr.undercurl {
                rgb(cr, attr.sp.unwrap_or(defaults.sp));
                cr.set_line_width(1.0);
                let mut px = x;
                cr.move_to(px, y + ch - 2.0);
                while px < x + w {
                    cr.line_to(px + 2.0, y + ch - 3.5);
                    cr.line_to((px + 4.0).min(x + w), y + ch - 1.5);
                    px += 4.0;
                }
                let _ = cr.stroke();
            }
        }
    }

    /// `text` from `(x, y)`, stretched or squeezed to `width` (its cells): the advance cairo
    /// draws with can differ from the measured cell (hinting, fractional scales, fallback
    /// fonts), and the cursor goes by cells.
    fn text(&self, cr: &Context, layout: &pango::Layout, text: &str, attr: &Attr, fg: u32, (x, y, width): (f64, f64, f64)) {
        let mut font = self.font.clone();
        if attr.bold {
            font.set_weight(pango::Weight::Bold);
        }
        if attr.italic {
            font.set_style(pango::Style::Italic);
        }
        layout.set_font_description(Some(&font));
        layout.set_text(text);
        layout.set_attributes(None);
        let natural = layout.extents().1.width() as f64;
        let target = width * pango::SCALE as f64;
        let chars = text.chars().count().max(1) as f64;
        if (natural - target).abs() > 0.5 {
            let attrs = pango::AttrList::new();
            attrs.insert(pango::AttrInt::new_letter_spacing(((target - natural) / chars).round() as i32));
            layout.set_attributes(Some(&attrs));
        }
        rgb(cr, fg);
        cr.move_to(x, y + self.text_y);
        pangocairo::functions::show_layout(cr, layout);
    }

    /// The cursor at `(x, y)`: a block showing the cell's text, a bar in insert and
    /// command-line modes, an underline in replace mode.
    pub fn cursor(&self, cr: &Context, screen: &Screen, x: f64, y: f64) {
        let (grid, row, col) = screen.cursor;
        let (cw, ch) = self.cell;
        let cell = screen.grids.get(&grid).and_then(|g| g.cells.get(row * g.w + col)).cloned();
        let attr = cell.as_ref().map(|c| screen.attr(c.1)).unwrap_or_default();
        let defaults = Colours { fg: screen.fg, bg: screen.bg, sp: screen.sp };
        let (fg, bg) = colours(&attr, defaults);
        let (cx, cy) = (x + col as f64 * cw, y + row as f64 * ch);
        rgb(cr, fg);
        let mode = screen.mode.as_str();
        if mode.starts_with("insert") || mode.starts_with("cmdline") {
            cr.rectangle(cx, cy, 2.0, ch);
        } else if mode.starts_with("replace") {
            cr.rectangle(cx, cy + ch - 2.0, cw, 2.0);
        } else {
            cr.rectangle(cx, cy, cw, ch);
            let _ = cr.fill();
            if let Some((text, _)) = cell.filter(|c| !c.0.trim().is_empty()) {
                let layout = pangocairo::functions::create_layout(cr);
                self.text(cr, &layout, &text, &attr, bg, (cx, cy, cw * text.chars().count() as f64));
            }
            return;
        }
        let _ = cr.fill();
    }
}

#[derive(Clone, Copy)]
struct Colours {
    fg: u32,
    bg: u32,
    sp: u32,
}

fn colours(attr: &Attr, defaults: Colours) -> (u32, u32) {
    let (fg, bg) = (attr.fg.unwrap_or(defaults.fg), attr.bg.unwrap_or(defaults.bg));
    if attr.reverse { (bg, fg) } else { (fg, bg) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn back_to_no_transparency_is_a_change() {
        super::set_transparency(0.4);
        assert!(super::transparency_is(0.4));
        // A slider saved 0 before applying: the painter still draws 0.4, so 0 must apply.
        assert!(!super::transparency_is(0.0));
        super::set_transparency(0.0);
        assert!(super::transparency_is(0.0) && !super::see_through());
    }

    use super::*;
    use rmpv::Value;
    use pangocairo::prelude::FontMapExt;

    fn ev(name: &str, args: Vec<Value>) -> Value {
        Value::Array(vec![name.into(), Value::Array(args)])
    }

    fn line(row: u64, text: &str) -> Value {
        let cells = Value::Array(text.chars().map(|c| Value::Array(vec![c.to_string().into(), 0.into()])).collect());
        ev("grid_line", vec![2.into(), row.into(), 0.into(), cells, false.into()])
    }

    fn pixels(p: &mut Painter) -> Vec<u8> {
        let s = p.surfaces.get_mut(&2).unwrap();
        s.flush();
        s.data().unwrap().to_vec()
    }

    /// Backgrounds over each other stay one see-through layer; other colours stay solid.
    #[test]
    fn layered_backgrounds_do_not_add_up() {
        set_transparency(0.5);
        let mut surface = ImageSurface::create(cairo::Format::ARgb32, 2, 1).unwrap();
        let cr = Context::new(&surface).unwrap();
        back_all(&cr, 0xffffff);
        back_all(&cr, 0xffffff);
        rgb(&cr, 0xffffff);
        cr.rectangle(1.0, 0.0, 1.0, 1.0);
        let _ = cr.fill();
        drop(cr);
        set_transparency(0.0);
        surface.flush();
        let data = surface.data().unwrap();
        assert!((126..=129).contains(&data[3]), "alpha {}", data[3]);
        assert_eq!(data[7], 255);
    }

    /// A scroll shifts the painted rows; the result must equal painting the moved cells anew,
    /// on whole and fractional displays alike.
    #[test]
    fn a_shifted_scroll_matches_a_full_repaint() {
        let context = pangocairo::FontMap::default().create_context();
        let font = pango::FontDescription::from_string("monospace 12px");
        for scale in [1.0, 1.25] {
            let mut painter = Painter::new(&context, font.clone(), 1.5, scale);
            let mut screen = Screen::new();
            screen.apply(&[ev("grid_resize", vec![2.into(), 6.into(), 5.into()])]);
            for (r, t) in ["aaaa", "bbbb", "cccc", "dddd", "eeee"].iter().enumerate() {
                screen.apply(&[line(r as u64, t)]);
            }
            painter.update(&mut screen, usize::MAX);
            // Down one row (an odd one lands between device pixels unless rows are snapped),
            // then Neovim fills the row that came in.
            screen.apply(&[ev("grid_scroll", vec![2.into(), 0.into(), 5.into(), 0.into(), 6.into(), 1.into(), 0.into()]), line(4, "ffff")]);
            painter.update(&mut screen, usize::MAX);
            let shifted = pixels(&mut painter);
            for g in screen.grids.values_mut() {
                g.dirty.fill(true);
            }
            let mut fresh = Painter::new(&context, font.clone(), 1.5, scale);
            fresh.update(&mut screen, usize::MAX);
            assert!(shifted == pixels(&mut fresh), "shifted pixels differ from a repaint at {scale}x");
        }
    }
}
