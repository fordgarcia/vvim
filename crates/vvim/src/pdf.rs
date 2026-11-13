// SPDX-License-Identifier: GPL-3.0-or-later
//! PDF tiles: the window's buffer is the PDF's text (`vvim.lua`, pdftotext), so Neovim's
//! `/`, `n`, `j`, `k` move through it; VVIM draws the pages over that window with
//! poppler-glib, opened with dlopen on the first PDF, from the cursor's page down.

use crate::render::rgb;
use gtk4::cairo::{Context, Format, ImageSurface};
use gtk4::glib;
use gtk4::glib::translate::FromGlibPtrFull;
use gtk4::prelude::ObjectType;
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::OnceLock;
use vvim_core::tiles::Rect;

type Obj = *mut glib::gobject_ffi::GObject;
type Ptr = *mut c_void;

struct Lib {
    open: unsafe extern "C" fn(*const c_char, *const c_char, *mut *mut glib::ffi::GError) -> Obj,
    n_pages: unsafe extern "C" fn(Obj) -> c_int,
    page: unsafe extern "C" fn(Obj, c_int) -> Obj,
    size: unsafe extern "C" fn(Obj, *mut f64, *mut f64),
    render: unsafe extern "C" fn(Obj, Ptr),
    find: unsafe extern "C" fn(Obj, *const c_char) -> *mut glib::ffi::GList,
    rect_free: unsafe extern "C" fn(Ptr),
    render_selection: unsafe extern "C" fn(Obj, Ptr, *mut PopplerRect, *mut PopplerRect, c_int, *mut PopplerColor, *mut PopplerColor),
    selected_text: unsafe extern "C" fn(Obj, c_int, *mut PopplerRect) -> *mut c_char,
}

/// PopplerColor: 16 bits per channel.
#[repr(C)]
struct PopplerColor {
    red: u16,
    green: u16,
    blue: u16,
}

fn poppler_color(rgb: u32) -> PopplerColor {
    let c = |shift: u32| ((rgb >> shift) & 0xff) as u16 * 257;
    PopplerColor { red: c(16), green: c(8), blue: c(0) }
}

/// PopplerRectangle: PDF points; y from the page's bottom for found text, from its top for selections.
#[repr(C)]
struct PopplerRect {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        // Never closed: poppler registers GObject types.
        let h = unsafe { libc::dlopen(c"libpoppler-glib.so.8".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
        if h.is_null() {
            return None;
        }
        macro_rules! sym {
            ($name:literal) => {{
                let p = unsafe { libc::dlsym(h, concat!($name, "\0").as_ptr().cast()) };
                if p.is_null() {
                    return None;
                }
                crate::browser::cast(p)
            }};
        }
        Some(Lib {
            open: sym!("poppler_document_new_from_file"),
            n_pages: sym!("poppler_document_get_n_pages"),
            page: sym!("poppler_document_get_page"),
            size: sym!("poppler_page_get_size"),
            render: sym!("poppler_page_render"),
            find: sym!("poppler_page_find_text"),
            rect_free: sym!("poppler_rectangle_free"),
            render_selection: sym!("poppler_page_render_selection"),
            selected_text: sym!("poppler_page_get_selected_text"),
        })
    })
    .as_ref()
}

/// Where a PDF window's cursor is: its page, how far down it (0…1), and the search's matched texts.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub path: String,
    pub page: usize,
    pub frac: f64,
    pub found: Vec<String>,
}

struct Doc {
    doc: glib::Object,
    /// Each page's size in points.
    sizes: Vec<(f64, f64)>,
}

/// A window's own scroll: pages move under the wheel without moving Neovim's cursor.
struct Scroll {
    /// The view's top, in pages (2.5: halfway down the third page).
    top: f64,
    /// The cursor place last followed; a new one scrolls it into view.
    seen: Option<f64>,
    /// Wheel px not drawn yet.
    wheel: f64,
    /// The scrollbar was dragged here: 0 top … 1 bottom, drawn next frame.
    jump: Option<f64>,
    /// Page width: 1 fits the tile (Alt+= / Alt+-).
    zoom: f64,
    /// Px panned right when zoomed wider than the tile (Shift+wheel).
    left: f64,
}

impl Default for Scroll {
    fn default() -> Scroll {
        Scroll { top: 0.0, seen: None, wheel: 0.0, jump: None, zoom: 1.0, left: 0.0 }
    }
}

/// A page on screen: its place and size in px, and px per PDF point.
#[derive(Clone, Copy)]
struct Placed {
    page: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    k: f64,
}

/// A window as drawn this frame: its area, its pages, its scrollbar thumb (top y, height).
struct Shown {
    r: Rect,
    pages: Vec<Placed>,
    thumb: Option<(f64, f64)>,
}

/// A place on a page, in points from its top left.
#[derive(Clone, Copy, PartialEq)]
struct Spot {
    page: usize,
    x: f64,
    y: f64,
}

/// Text being or been selected with the mouse, in one window.
struct Selection {
    win: i64,
    from: Spot,
    to: Spot,
}

enum Drag {
    Select,
    /// The scrollbar's thumb, held this far below its top.
    Bar { win: i64, grab: f64 },
}

/// What a mouse release did.
pub enum Released {
    /// A click (no drag) on a page: the cursor goes there.
    Click(i64, usize, f64),
    /// Text selected by a drag.
    Selected(String),
}

#[derive(Default)]
pub struct Pdfs {
    /// Per Neovim window handle.
    pub views: HashMap<i64, View>,
    scroll: HashMap<i64, Scroll>,
    /// Drawn this frame, for the mouse.
    drawn: HashMap<i64, Shown>,
    selection: Option<Selection>,
    drag: Option<Drag>,
    /// `None`: the file didn't open (the window keeps its text).
    docs: HashMap<String, Option<Doc>>,
    /// Pages drawn at a width, newest last; a few only, they are the big part.
    rendered: Vec<(String, usize, i32, ImageSurface)>,
    /// Matches per (file, page, text), in points from the page's top.
    found: HashMap<(String, usize, String), Vec<[f64; 4]>>,
}

/// Rendered pages are kept up to this many bytes (a page at fit width on a 1080p tile is ~3 MB, zoomed 3× ~30 MB).
const KEEP_BYTES: usize = 96 << 20;
const BAR: f64 = 10.0;
const GAP: f64 = 8.0;

/// Where place `p` (in pages) is, in px down the document, pages `heights` px tall.
fn y_of(heights: &[f64], p: f64) -> f64 {
    let i = (p.max(0.0).floor() as usize).min(heights.len().saturating_sub(1));
    heights[..i].iter().map(|h| h + GAP).sum::<f64>() + (p - i as f64).clamp(0.0, 1.0) * heights.get(i).copied().unwrap_or(0.0)
}

/// The place (in pages) `y` px down the document; the gap below a page counts as its end.
fn p_of(heights: &[f64], y: f64) -> f64 {
    let mut start = 0.0;
    for (i, h) in heights.iter().enumerate() {
        if y < start + h + GAP || i + 1 == heights.len() {
            return i as f64 + ((y - start) / h).clamp(0.0, 1.0);
        }
        start += h + GAP;
    }
    0.0
}

impl Pdfs {
    fn doc(&mut self, path: &str) -> Option<&Doc> {
        self.docs
            .entry(path.to_string())
            .or_insert_with(|| {
                let lib = lib()?;
                let uri = CString::new(glib::filename_to_uri(path, None).ok()?.as_str()).ok()?;
                let mut error = std::ptr::null_mut();
                let raw = unsafe { (lib.open)(uri.as_ptr(), std::ptr::null(), &mut error) };
                if raw.is_null() {
                    if !error.is_null() {
                        drop(unsafe { glib::Error::from_glib_full(error) });
                    }
                    return None;
                }
                let doc = unsafe { glib::Object::from_glib_full(raw) };
                let sizes = (0..unsafe { (lib.n_pages)(raw) })
                    .map(|i| {
                        let page = unsafe { glib::Object::from_glib_full((lib.page)(raw, i)) };
                        let (mut w, mut h) = (0.0, 0.0);
                        unsafe { (lib.size)(page.as_ptr().cast(), &mut w, &mut h) };
                        (w.max(1.0), h.max(1.0))
                    })
                    .collect();
                Some(Doc { doc, sizes })
            })
            .as_ref()
    }

    /// A new frame: what the mouse can hit is drawn again.
    pub fn frame(&mut self) {
        self.drawn.clear();
    }

    /// The PDF window under `(x, y)`, and the place clicked: (window, page, how far down it).
    pub fn at(&self, x: f64, y: f64) -> Option<(i64, usize, f64)> {
        let (win, shown) = self.drawn.iter().find(|(_, d)| x >= d.r.x && x < d.r.x + d.r.w && y >= d.r.y && y < d.r.y + d.r.h)?;
        let p = shown.pages.iter().find(|p| y < p.y + p.h).or(shown.pages.last())?;
        Some((*win, p.page, ((y - p.y) / p.h).clamp(0.0, 1.0)))
    }

    /// `(x, y)` on window `win`'s pages, as a spot on the nearest page.
    fn spot(&self, win: i64, x: f64, y: f64) -> Option<Spot> {
        let shown = self.drawn.get(&win)?;
        let p = shown.pages.iter().find(|p| y < p.y + p.h).or(shown.pages.last())?;
        Some(Spot { page: p.page, x: ((x - p.x) / p.k).clamp(0.0, p.w / p.k), y: ((y - p.y) / p.k).clamp(0.0, p.h / p.k) })
    }

    /// The wheel over window `win`: `px` down (negative: up), or right with `sideways`.
    pub fn wheel(&mut self, win: i64, px: f64, sideways: bool) {
        let st = self.scroll.entry(win).or_default();
        if sideways { st.left += px } else { st.wheel += px }
    }

    /// Alt+= / Alt+-: window `win`'s pages `factor` times wider; `false` when it shows no pages.
    pub fn zoom(&mut self, win: i64, factor: f64) -> bool {
        if !self.drawn.contains_key(&win) {
            return false;
        }
        let st = self.scroll.entry(win).or_default();
        // shortcut: pages are rendered whole, so zoom stops at 3× (a page is then ~30 MB); render visible strips if more is wanted.
        st.zoom = (st.zoom * factor).clamp(0.25, 3.0);
        true
    }

    /// A left press: on a scrollbar it grabs it, on a page it starts a selection; `false` elsewhere.
    pub fn press(&mut self, x: f64, y: f64) -> bool {
        let Some((win, ..)) = self.at(x, y) else { return false };
        let shown = &self.drawn[&win];
        if x >= shown.r.x + shown.r.w - BAR {
            if let Some((top, h)) = shown.thumb {
                // On the thumb it is held where it was grabbed; elsewhere its middle jumps there.
                let grab = if (top..top + h).contains(&y) { y - top } else { h / 2.0 };
                self.drag = Some(Drag::Bar { win, grab });
                self.motion(x, y);
                return true;
            }
        }
        let Some(spot) = self.spot(win, x, y) else { return false };
        self.selection = Some(Selection { win, from: spot, to: spot });
        self.drag = Some(Drag::Select);
        true
    }

    /// The pointer moved; `true` when a drag changed what is drawn.
    pub fn motion(&mut self, x: f64, y: f64) -> bool {
        match self.drag {
            Some(Drag::Bar { win, grab }) => {
                let Some(shown) = self.drawn.get(&win) else { return false };
                let Some((_, h)) = shown.thumb else { return false };
                let room = (shown.r.h - h).max(1.0);
                self.scroll.entry(win).or_default().jump = Some(((y - grab - shown.r.y) / room).clamp(0.0, 1.0));
                true
            }
            Some(Drag::Select) => {
                let Some(win) = self.selection.as_ref().map(|s| s.win) else { return false };
                // Dragging past the top or bottom edge scrolls.
                if let Some(r) = self.drawn.get(&win).map(|d| d.r) {
                    let past = if y < r.y { y - r.y } else if y > r.y + r.h { y - r.y - r.h } else { 0.0 };
                    self.scroll.entry(win).or_default().wheel += past / 2.0;
                }
                let spot = self.spot(win, x, y);
                if let (Some(sel), Some(spot)) = (self.selection.as_mut(), spot) {
                    sel.to = spot;
                }
                true
            }
            None => false,
        }
    }

    /// The left button let go: a click, a selection, or nothing (a scrollbar drag, no drag on).
    pub fn release(&mut self) -> Option<Released> {
        match self.drag.take()? {
            Drag::Bar { .. } => None,
            Drag::Select => {
                let sel = self.selection.as_ref()?;
                if sel.from == sel.to {
                    let (win, Spot { page, y, .. }) = (sel.win, sel.from);
                    let h = self.drawn.get(&win)?.pages.iter().find(|p| p.page == page).map_or(1.0, |p| p.h / p.k);
                    self.selection = None;
                    return Some(Released::Click(win, page, (y / h).clamp(0.0, 1.0)));
                }
                let win = sel.win;
                self.selected_text(win).map(Released::Selected)
            }
        }
    }

    /// Window `win`'s selected text, pages joined by newlines.
    pub fn selected_text(&mut self, win: i64) -> Option<String> {
        let (from, to) = self.selection.as_ref().filter(|s| s.win == win).map(|s| (s.from, s.to))?;
        let path = self.views.get(&win)?.path.clone();
        let parts = selection_rects(from, to, |i| self.docs.get(&path).and_then(Option::as_ref).and_then(|d| d.sizes.get(i).copied()).unwrap_or((0.0, 0.0)));
        let (lib, doc) = (lib()?, self.doc(&path)?);
        let mut out = Vec::new();
        for (i, mut rect) in parts {
            let page = unsafe { glib::Object::from_glib_full((lib.page)(doc.doc.as_ptr().cast(), i as c_int)) };
            let raw = unsafe { (lib.selected_text)(page.as_ptr().cast(), 0, &mut rect) };
            if !raw.is_null() {
                out.push(unsafe { glib::GString::from_glib_full(raw) }.to_string());
            }
        }
        let text = out.join("\n");
        (!text.trim().is_empty()).then_some(text)
    }

    /// Draws `win`'s pages in `r`; `false` (nothing drawn) when it has none or the file won't open.
    pub fn draw(&mut self, cr: &Context, r: Rect, win: i64, scale: f64, (mark, caret): (u32, u32), dark: bool) -> bool {
        let Some(v) = self.views.get(&win).cloned() else { return false };
        let Some(sizes) = self.doc(&v.path).map(|d| d.sizes.clone()) else { return false };
        let st = self.scroll.entry(win).or_default();
        let fit = (r.w - 2.0 * GAP - BAR).max(1.0);
        let width = fit * st.zoom;
        let heights: Vec<f64> = sizes.iter().map(|(w, h)| h * width / w).collect();
        let total: f64 = heights.iter().map(|h| h + GAP).sum::<f64>() + GAP;
        let max_top = (total - r.h).max(0.0);
        let cursor = v.page.min(sizes.len().saturating_sub(1)) as f64 + v.frac;
        let mut top = match st.jump.take() {
            Some(f) => f * max_top,
            None => y_of(&heights, st.top) + std::mem::take(&mut st.wheel),
        };
        let cy = y_of(&heights, cursor);
        if st.seen != Some(cursor) {
            st.seen = Some(cursor);
            if cy < top || cy > top + r.h {
                top = cy - r.h / 3.0;
            }
        }
        let top = top.clamp(0.0, max_top);
        st.top = p_of(&heights, top);
        st.left = st.left.clamp(0.0, (width - fit).max(0.0));
        let x0 = r.x + GAP + ((fit - width) / 2.0).max(0.0) - st.left;
        let (red, green, blue) = (((mark >> 16) & 0xff) as f64 / 255.0, ((mark >> 8) & 0xff) as f64 / 255.0, (mark & 0xff) as f64 / 255.0);
        let selection = self.selection.as_ref().filter(|s| s.win == win).map(|s| selection_rects(s.from, s.to, |i| sizes[i]));
        let mut pages = Vec::new();
        let mut y = r.y + GAP - top;
        for (i, (&(pw, _), &h)) in sizes.iter().zip(&heights).enumerate() {
            if y >= r.y + r.h {
                break;
            }
            if y + h > r.y {
                let k = width / pw;
                // Pages are drawn on white paper, as printed: their text is usually black.
                rgb(cr, 0xffffff);
                cr.rectangle(x0, y, width, h);
                let _ = cr.fill();
                if let Some(surface) = self.page(&v.path, i, (width * scale).round() as i32, k * scale) {
                    let _ = cr.save();
                    cr.translate(x0, y);
                    cr.scale(1.0 / scale, 1.0 / scale);
                    if cr.set_source_surface(&surface, 0.0, 0.0).is_ok() {
                        let _ = cr.paint();
                    }
                    let _ = cr.restore();
                }
                if dark {
                    // White minus the page: dark paper, light text; pictures come out as negatives.
                    let _ = cr.save();
                    cr.set_operator(gtk4::cairo::Operator::Difference);
                    rgb(cr, 0xffffff);
                    cr.rectangle(x0, y, width, h);
                    let _ = cr.fill();
                    let _ = cr.restore();
                }
                if let Some(mut rect) = selection.as_ref().and_then(|parts| parts.iter().find(|(p, _)| *p == i)).map(|(_, rect)| PopplerRect { ..*rect })
                    && let (Some(lib), Some(doc)) = (lib(), self.doc(&v.path))
                {
                    let page = unsafe { glib::Object::from_glib_full((lib.page)(doc.doc.as_ptr().cast(), i as c_int)) };
                    let mut none = PopplerRect { x1: 0.0, y1: 0.0, x2: 0.0, y2: 0.0 };
                    // Selected text in black or white, whichever reads on the selection colour.
                    let light = (red * 0.299 + green * 0.587 + blue * 0.114) > 0.5;
                    let (mut glyph, mut back) = (poppler_color(if light { 0x000000 } else { 0xffffff }), poppler_color(mark));
                    let _ = cr.save();
                    cr.translate(x0, y);
                    cr.scale(k, k);
                    unsafe { (lib.render_selection)(page.as_ptr().cast(), cr.to_raw_none().cast(), &mut rect, &mut none, 0, &mut glyph, &mut back) };
                    let _ = cr.restore();
                }
                cr.set_source_rgba(red, green, blue, 0.45);
                for needle in &v.found {
                    for [x, mt, w, mh] in self.matches(&v.path, i, needle) {
                        cr.rectangle(x0 + x * k, y + mt * k, w * k, mh * k);
                    }
                }
                let _ = cr.fill();
                pages.push(Placed { page: i, x: x0, y, w: width, h, k });
            }
            y += h + GAP;
        }
        // The cursor's place, in the left margin.
        rgb(cr, caret);
        cr.rectangle(r.x + 2.0, r.y + GAP - top + cy - 6.0, 3.0, 12.0);
        let _ = cr.fill();
        let thumb = (total > r.h).then(|| {
            let h = (r.h * r.h / total).max(24.0).min(r.h);
            (r.y + (r.h - h) * top / max_top.max(1.0), h)
        });
        if let Some((ty, th)) = thumb {
            cr.set_source_rgba(red, green, blue, 0.25);
            cr.rectangle(r.x + r.w - BAR + 2.0, r.y, BAR - 4.0, r.h);
            let _ = cr.fill();
            rgb(cr, caret);
            cr.rectangle(r.x + r.w - BAR + 2.0, ty, BAR - 4.0, th);
            let _ = cr.fill();
        }
        self.drawn.insert(win, Shown { r, pages, thumb });
        let keep: Vec<String> = self.views.values().flat_map(|v| v.found.iter().cloned()).collect();
        self.found.retain(|(_, _, t), _| keep.contains(t));
        true
    }

    /// Page `i` drawn `px` wide (`k` device px per point), from the cache when it is there.
    fn page(&mut self, path: &str, i: usize, px: i32, k: f64) -> Option<ImageSurface> {
        if let Some(at) = self.rendered.iter().position(|(p, n, w, _)| p == path && *n == i && *w == px) {
            let hit = self.rendered.remove(at);
            let surface = hit.3.clone();
            self.rendered.push(hit);
            return Some(surface);
        }
        let lib = lib()?;
        let doc = self.doc(path)?;
        let (w, h) = doc.sizes[i];
        let page = unsafe { glib::Object::from_glib_full((lib.page)(doc.doc.as_ptr().cast(), i as c_int)) };
        let surface = ImageSurface::create(Format::ARgb32, px.max(1), (h * px as f64 / w).ceil().max(1.0) as i32).ok()?;
        {
            let cr = Context::new(&surface).ok()?;
            cr.scale(k, k);
            unsafe { (lib.render)(page.as_ptr().cast(), cr.to_raw_none().cast()) };
        }
        self.rendered.push((path.to_string(), i, px, surface.clone()));
        let bytes = |r: &[(String, usize, i32, ImageSurface)]| r.iter().map(|(.., s)| s.stride() as usize * s.height() as usize).sum::<usize>();
        // The pages on screen stay: the newest four are never dropped.
        while self.rendered.len() > 4 && bytes(&self.rendered) > KEEP_BYTES {
            self.rendered.remove(0);
        }
        Some(surface)
    }

    /// `needle`'s places on page `i`: [x, top, w, h] in points.
    fn matches(&mut self, path: &str, i: usize, needle: &str) -> Vec<[f64; 4]> {
        let key = (path.to_string(), i, needle.to_string());
        if let Some(found) = self.found.get(&key) {
            return found.clone();
        }
        let mut out = Vec::new();
        if let (Some(lib), Some(doc), Ok(text)) = (lib(), self.doc(path), CString::new(needle)) {
            let ph = doc.sizes[i].1;
            let page = unsafe { glib::Object::from_glib_full((lib.page)(doc.doc.as_ptr().cast(), i as c_int)) };
            let list = unsafe { (lib.find)(page.as_ptr().cast(), text.as_ptr()) };
            let mut node = list;
            while !node.is_null() {
                let rect = unsafe { (*node).data as *mut PopplerRect };
                let r = unsafe { &*rect };
                out.push([r.x1, ph - r.y2, r.x2 - r.x1, r.y2 - r.y1]);
                unsafe {
                    (lib.rect_free)(rect.cast());
                    node = (*node).next;
                }
            }
            unsafe { glib::ffi::g_list_free(list) };
        }
        self.found.insert(key, out.clone());
        out
    }
}

/// The selection from `a` to `b` (either order) as one rectangle per page, in points from
/// each page's top left; pages between them whole. `size(i)` is page i's size.
fn selection_rects(a: Spot, b: Spot, size: impl Fn(usize) -> (f64, f64)) -> Vec<(usize, PopplerRect)> {
    let (from, to) = if (a.page, a.y, a.x) <= (b.page, b.y, b.x) { (a, b) } else { (b, a) };
    (from.page..=to.page)
        .map(|i| {
            let (w, h) = size(i);
            let start = if i == from.page { (from.x, from.y) } else { (0.0, 0.0) };
            let end = if i == to.page { (to.x, to.y) } else { (w, h) };
            (i, PopplerRect { x1: start.0, y1: start.1, x2: end.0, y2: end.1 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selections_span_pages_in_reading_order() {
        let size = |_| (600.0, 800.0);
        let spot = |page, x, y| Spot { page, x, y };
        // Dragged upwards from page 2 to page 0: page 0 from the press, page 1 whole, page 2 to the start.
        let parts = selection_rects(spot(2, 50.0, 100.0), spot(0, 300.0, 700.0), size);
        let flat: Vec<(usize, [f64; 4])> = parts.iter().map(|(i, r)| (*i, [r.x1, r.y1, r.x2, r.y2])).collect();
        assert_eq!(flat, vec![(0, [300.0, 700.0, 600.0, 800.0]), (1, [0.0, 0.0, 600.0, 800.0]), (2, [0.0, 0.0, 50.0, 100.0])]);
        assert_eq!(selection_rects(spot(1, 10.0, 20.0), spot(1, 90.0, 20.0), size).len(), 1);
    }

    #[test]
    fn places_and_px_round_trip() {
        let heights = [100.0, 200.0, 50.0];
        assert_eq!(y_of(&heights, 0.0), 0.0);
        assert_eq!(y_of(&heights, 1.5), 100.0 + GAP + 100.0);
        assert_eq!(y_of(&heights, 2.0), 300.0 + 2.0 * GAP);
        for p in [0.0, 0.25, 1.0, 1.5, 2.75] {
            assert!((p_of(&heights, y_of(&heights, p)) - p).abs() < 1e-9, "{p}");
        }
        assert_eq!(p_of(&heights, 100.0 + GAP / 2.0), 1.0, "the gap below a page is its end");
        assert_eq!(p_of(&heights, 1e9), 3.0);
    }
}
