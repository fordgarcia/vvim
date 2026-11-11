// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing: one cairo surface per grid, where only rows Neovim changed are repainted;
//! the window then just places the surfaces. Also the cursor.

use crate::screen::{Attr, Screen};
use gtk4::cairo::{self, Context, ImageSurface};
use gtk4::pango;
use std::collections::HashMap;

pub fn rgb(cr: &Context, c: u32) {
    cr.set_source_rgb(((c >> 16) & 0xff) as f64 / 255.0, ((c >> 8) & 0xff) as f64 / 255.0, (c & 0xff) as f64 / 255.0);
}

pub struct Painter {
    /// Cell width and height in px.
    pub cell: (f64, f64),
    pub font: pango::FontDescription,
    pub scale: i32,
    /// Top of the text inside a cell (centres the font's line in the taller cell).
    text_y: f64,
    surfaces: HashMap<u64, ImageSurface>,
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
    pub fn new(context: &pango::Context, font: pango::FontDescription, line_height: f64, scale: i32) -> Painter {
        let (cell, text_y) = metrics(context, &font, line_height);
        Painter { cell, font, scale, text_y, surfaces: HashMap::new() }
    }

    pub fn surface(&self, grid: u64) -> Option<&ImageSurface> {
        self.surfaces.get(&grid)
    }

    /// Repaints every grid's dirty rows into its surface.
    pub fn update(&mut self, screen: &mut Screen) {
        let Screen { grids, hl, fg, bg, sp, .. } = screen;
        self.surfaces.retain(|g, _| grids.contains_key(g));
        let (cw, ch) = self.cell;
        let scale = self.scale.max(1);
        for (&id, grid) in grids.iter_mut() {
            if !grid.dirty.iter().any(|&d| d) {
                continue;
            }
            let (pw, ph) = (((grid.w as f64 * cw) * scale as f64).ceil() as i32, ((grid.h as f64 * ch) * scale as f64).ceil() as i32);
            let fits = self.surfaces.get(&id).is_some_and(|s| s.width() == pw.max(1) && s.height() == ph.max(1));
            if !fits {
                let Ok(surface) = ImageSurface::create(cairo::Format::Rgb24, pw.max(1), ph.max(1)) else { continue };
                surface.set_device_scale(scale as f64, scale as f64);
                // Rounding up leaves a sliver past the last cell: give it the background.
                if let Ok(cr) = Context::new(&surface) {
                    rgb(&cr, *bg);
                    let _ = cr.paint();
                }
                self.surfaces.insert(id, surface);
                grid.dirty.fill(true);
            }
            let Ok(cr) = Context::new(&self.surfaces[&id]) else { continue };
            let layout = pangocairo::functions::create_layout(&cr);
            let colours = Colours { fg: *fg, bg: *bg, sp: *sp };
            for r in 0..grid.h {
                if grid.dirty[r] {
                    self.paint_row(&cr, &layout, grid.row(r), r as f64 * ch, hl, colours);
                    grid.dirty[r] = false;
                }
            }
        }
    }

    /// One row as runs of one highlight: backgrounds, then text and lines.
    fn paint_row(&self, cr: &Context, layout: &pango::Layout, row: &[(String, u64)], y: f64, hl: &HashMap<u64, Attr>, defaults: Colours) {
        let (cw, ch) = self.cell;
        rgb(cr, defaults.bg);
        cr.rectangle(0.0, y, (row.len() + 1) as f64 * cw, ch);
        let _ = cr.fill();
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
