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
use crate::contents::{At, Heading};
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
    index_new: unsafe extern "C" fn(Obj) -> Ptr,
    index_child: unsafe extern "C" fn(Ptr) -> Ptr,
    index_next: unsafe extern "C" fn(Ptr) -> c_int,
    index_action: unsafe extern "C" fn(Ptr) -> *mut GotoDest,
    index_free: unsafe extern "C" fn(Ptr),
    action_free: unsafe extern "C" fn(*mut GotoDest),
    find_dest: unsafe extern "C" fn(Obj, *const c_char) -> *mut Dest,
    dest_free: unsafe extern "C" fn(*mut Dest),
    text: unsafe extern "C" fn(Obj) -> *mut c_char,
    text_attributes: unsafe extern "C" fn(Obj) -> *mut glib::ffi::GList,
    free_text_attributes: unsafe extern "C" fn(*mut glib::ffi::GList),
}

/// PopplerActionGotoDest, the bookmark kind that points into the document (poppler-action.h).
#[repr(C)]
struct GotoDest {
    kind: c_int,
    title: *const c_char,
    dest: *mut Dest,
}

const ACTION_GOTO_DEST: c_int = 2;

/// PopplerDest: a page (from 1) and, for some kinds, the place's top in points from the page's bottom.
#[allow(dead_code)] // poppler's C layout: every field keeps the ones read in place.
#[repr(C)]
struct Dest {
    kind: c_int,
    page_num: c_int,
    left: f64,
    bottom: f64,
    right: f64,
    top: f64,
    zoom: f64,
    named: *const c_char,
}

const DEST_NAMED: c_int = 9;

/// PopplerTextAttributes: the font of characters `start..=end` of the page's text.
#[allow(dead_code)] // poppler's C layout: every field keeps the ones read in place.
#[repr(C)]
struct TextAttributes {
    font_name: *const c_char,
    font_size: f64,
    underlined: c_int,
    color: PopplerColor,
    start: c_int,
    end: c_int,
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
            index_new: sym!("poppler_index_iter_new"),
            index_child: sym!("poppler_index_iter_get_child"),
            index_next: sym!("poppler_index_iter_next"),
            index_action: sym!("poppler_index_iter_get_action"),
            index_free: sym!("poppler_index_iter_free"),
            action_free: sym!("poppler_action_free"),
            find_dest: sym!("poppler_document_find_dest"),
            dest_free: sym!("poppler_dest_free"),
            text: sym!("poppler_page_get_text"),
            text_attributes: sym!("poppler_page_get_text_attributes"),
            free_text_attributes: sym!("poppler_page_free_text_attributes"),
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
    /// A contents jump to this page: the cursor it moves there doesn't scroll the view again
    /// (its place is estimated from the text, and could pull the heading off the top).
    hold: Option<usize>,
}

impl Default for Scroll {
    fn default() -> Scroll {
        Scroll { top: 0.0, seen: None, wheel: 0.0, jump: None, zoom: 1.0, left: 0.0, hold: None }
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

/// `document.color_mode`'s choices, as ReadEra names them.
pub const COLOR_MODES: &[&str] = &["day", "night", "night_contrast", "sepia", "sepia_contrast", "twilight", "console"];

/// A colour mode's paper and ink (white and black turn into them, the greys between) and
/// whether its greys are steepened first; `None`: the page as printed.
fn ink(mode: &str) -> Option<(u32, u32, bool)> {
    Some(match mode {
        "night" => (0x000000, 0xffffff, false),
        "night_contrast" => (0x000000, 0xffffff, true),
        "sepia" => (0xf4ecd8, 0x5b4636, false),
        "sepia_contrast" => (0xf4ecd8, 0x2b1d10, true),
        "twilight" => (0x2b2b2b, 0xa8a8a8, false),
        "console" => (0x000000, 0x33ff33, false),
        _ => return None,
    })
}

/// One page in `r` in colour mode `mode`: white paper, the page drawn on it (`surface`, at
/// `scale` px per px), then recoloured. Pictures are recoloured too, as in other readers.
pub fn paper(cr: &Context, r: Rect, surface: Option<&ImageSurface>, scale: f64, mode: &str) {
    use gtk4::cairo::Operator;
    let fill = |op: Operator, colour: u32| {
        cr.set_operator(op);
        rgb(cr, colour);
        cr.rectangle(r.x, r.y, r.w, r.h);
        let _ = cr.fill();
    };
    let _ = cr.save();
    fill(Operator::Over, 0xffffff);
    let paints = match ink(mode) {
        Some((_, _, true)) => 2,
        _ => 1,
    };
    if let Some(surface) = surface {
        let _ = cr.save();
        cr.translate(r.x, r.y);
        cr.scale(1.0 / scale, 1.0 / scale);
        // The second paint overlays the page on itself: darks darker, lights lighter.
        for op in [Operator::Over, Operator::Overlay].into_iter().take(paints) {
            cr.set_operator(op);
            if cr.set_source_surface(surface, 0.0, 0.0).is_ok() {
                let _ = cr.paint();
            }
        }
        let _ = cr.restore();
    }
    if let Some((bg, fg, _)) = ink(mode) {
        let (lo, hi, dark) = if bg < fg { (bg, fg, true) } else { (fg, bg, false) };
        if dark {
            fill(Operator::Difference, 0xffffff);
        }
        // Per channel: c·(hi − lo) + lo puts white at one colour and black at the other.
        let span = [16, 8, 0].iter().fold(0, |acc, s| acc | ((((hi >> s) & 0xff).saturating_sub((lo >> s) & 0xff)) << s));
        if span != 0xffffff {
            fill(Operator::Multiply, span);
        }
        if lo != 0 {
            fill(Operator::Add, lo);
        }
    }
    let _ = cr.restore();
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
    /// Per file, so a PDF shows the place it was left at when it comes back to a tile.
    /// shortcut: two tiles on the same PDF share one scroll; key by (window, file) if both are read at once.
    scroll: HashMap<String, Scroll>,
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

fn open(lib: &Lib, path: &str) -> Option<glib::Object> {
    let uri = CString::new(glib::filename_to_uri(path, None).ok()?.as_str()).ok()?;
    let mut error = std::ptr::null_mut();
    let raw = unsafe { (lib.open)(uri.as_ptr(), std::ptr::null(), &mut error) };
    if raw.is_null() {
        if !error.is_null() {
            drop(unsafe { glib::Error::from_glib_full(error) });
        }
        return None;
    }
    Some(unsafe { glib::Object::from_glib_full(raw) })
}

fn page_of(lib: &Lib, doc: &glib::Object, i: c_int) -> glib::Object {
    unsafe { glib::Object::from_glib_full((lib.page)(doc.as_ptr().cast(), i)) }
}

fn page_size(lib: &Lib, doc: &glib::Object, i: c_int) -> (f64, f64) {
    let page = page_of(lib, doc, i);
    let (mut w, mut h) = (0.0, 0.0);
    unsafe { (lib.size)(page.as_ptr().cast(), &mut w, &mut h) };
    (w.max(1.0), h.max(1.0))
}

/// A PDF's headings: its bookmarks, or else the lines set larger than its body text.
/// Opens its own copy of the document, so it can run on a thread.
pub fn outline(path: &str) -> Vec<Heading> {
    let Some(lib) = lib() else { return Vec::new() };
    let Some(doc) = open(lib, path) else { return Vec::new() };
    let mut out = Vec::new();
    let iter = unsafe { (lib.index_new)(doc.as_ptr().cast()) };
    if !iter.is_null() {
        bookmarks(lib, &doc, iter, 1, &mut out);
        unsafe { (lib.index_free)(iter) };
    }
    if out.is_empty() {
        out = by_font_size(lib, &doc);
    }
    out
}

fn bookmarks(lib: &Lib, doc: &glib::Object, iter: Ptr, level: u8, out: &mut Vec<Heading>) {
    loop {
        let action = unsafe { (lib.index_action)(iter) };
        if !action.is_null() {
            let a = unsafe { &*action };
            if a.kind == ACTION_GOTO_DEST && !a.title.is_null() {
                let text = unsafe { std::ffi::CStr::from_ptr(a.title) }.to_string_lossy().trim().to_string();
                if let Some((page, frac)) = destination(lib, doc, a.dest).filter(|_| !text.is_empty()) {
                    out.push(Heading { level, text, at: At::Page(page, frac) });
                }
            }
            unsafe { (lib.action_free)(action) };
        }
        let child = unsafe { (lib.index_child)(iter) };
        if !child.is_null() {
            bookmarks(lib, doc, child, level.saturating_add(1), out);
            unsafe { (lib.index_free)(child) };
        }
        if unsafe { (lib.index_next)(iter) } == 0 {
            break;
        }
    }
}

/// A bookmark's page (from 0) and how far down it; a named one is looked up first.
fn destination(lib: &Lib, doc: &glib::Object, dest: *mut Dest) -> Option<(usize, f64)> {
    if dest.is_null() {
        return None;
    }
    let d = unsafe { &*dest };
    if d.kind != DEST_NAMED {
        return place(lib, doc, d);
    }
    if d.named.is_null() {
        return None;
    }
    let found = unsafe { (lib.find_dest)(doc.as_ptr().cast(), d.named) };
    if found.is_null() {
        return None;
    }
    let at = place(lib, doc, unsafe { &*found });
    unsafe { (lib.dest_free)(found) };
    at
}

fn place(lib: &Lib, doc: &glib::Object, d: &Dest) -> Option<(usize, f64)> {
    let page = usize::try_from(d.page_num.checked_sub(1)?).ok()?;
    let h = page_size(lib, doc, page as c_int).1;
    // Kinds without a top (fit the page) report 0: the page's top.
    let frac = if d.top > 0.0 { (1.0 - d.top / h).clamp(0.0, 1.0) } else { 0.0 };
    Some((page, frac))
}

/// shortcut: PDFs without bookmarks are read up to this many pages for larger-type headings; raise it if long reports lose theirs.
const HEADING_PAGES: c_int = 400;

/// Headings of a PDF without bookmarks: lines set larger than the body text.
fn by_font_size(lib: &Lib, doc: &glib::Object) -> Vec<Heading> {
    let n = unsafe { (lib.n_pages)(doc.as_ptr().cast()) }.min(HEADING_PAGES);
    let mut pages = Vec::new();
    for i in 0..n {
        let page = page_of(lib, doc, i);
        let raw = unsafe { (lib.text)(page.as_ptr().cast()) };
        if raw.is_null() {
            pages.push(Vec::new());
            continue;
        }
        let chars: Vec<char> = unsafe { glib::GString::from_glib_full(raw) }.chars().collect();
        let mut sizes = vec![0.0; chars.len()];
        let list = unsafe { (lib.text_attributes)(page.as_ptr().cast()) };
        let mut node = list;
        while !node.is_null() {
            let a = unsafe { &*((*node).data as *const TextAttributes) };
            let (from, to) = (a.start.max(0) as usize, (a.end.max(0) as usize).min(chars.len().saturating_sub(1)));
            for size in sizes.iter_mut().take(to + 1).skip(from) {
                *size = a.font_size;
            }
            node = unsafe { (*node).next };
        }
        unsafe { (lib.free_text_attributes)(list) };
        pages.push(lines_with_sizes(&chars, &sizes));
    }
    headings_by_size(&pages)
}

/// A page's lines with the largest font size among their letters.
fn lines_with_sizes(chars: &[char], sizes: &[f64]) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let (mut text, mut size) = (String::new(), 0.0f64);
    for (c, s) in chars.iter().zip(sizes) {
        if *c == '\n' {
            out.push((std::mem::take(&mut text), size));
            size = 0.0;
        } else {
            text.push(*c);
            if !c.is_whitespace() {
                size = size.max(*s);
            }
        }
    }
    out.push((text, size));
    out
}

/// Lines (per page: text and font size) set clearly larger than the body's most common size,
/// as headings: a size per level, largest first (3 levels at most); a line wrapped onto the
/// next in the same size joins it; text repeated on more than two pages (running heads) is left out.
fn headings_by_size(pages: &[Vec<(String, f64)>]) -> Vec<Heading> {
    let key = |size: f64| (size * 2.0).round() as i64;
    let mut weight: HashMap<i64, usize> = HashMap::new();
    for (text, size) in pages.iter().flatten() {
        *weight.entry(key(*size)).or_default() += text.chars().filter(|c| !c.is_whitespace()).count();
    }
    let Some(body) = weight.iter().max_by_key(|(k, n)| (**n, -**k)).map(|(k, _)| *k as f64 / 2.0) else { return Vec::new() };
    let big = |size: f64| size >= body + 1.0 && size >= body * 1.15;
    let mut found: Vec<(usize, f64, String, f64)> = Vec::new();
    for (p, lines) in pages.iter().enumerate() {
        let mut last: Option<usize> = None;
        for (i, (text, size)) in lines.iter().enumerate() {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if !big(*size) || text.is_empty() {
                last = None;
                continue;
            }
            match last.and_then(|l| found.get_mut(l)).filter(|h| key(h.3) == key(*size)) {
                Some(h) if h.2.len() + text.len() < 160 => h.2 = format!("{} {text}", h.2),
                _ => {
                    found.push((p, i as f64 / lines.len().max(1) as f64, text, *size));
                    last = Some(found.len() - 1);
                }
            }
        }
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for h in &found {
        *seen.entry(h.2.as_str()).or_default() += 1;
    }
    let kept: Vec<&(usize, f64, String, f64)> = found.iter().filter(|h| seen[h.2.as_str()] <= 2 && h.2.chars().count() <= 160 && h.2.chars().any(char::is_alphabetic)).collect();
    let mut levels: Vec<i64> = kept.iter().map(|h| key(h.3)).collect();
    levels.sort_unstable_by(|a, b| b.cmp(a));
    levels.dedup();
    kept.into_iter().map(|(page, frac, text, size)| Heading { level: (levels.iter().position(|l| *l == key(*size)).unwrap_or(0) + 1).min(3) as u8, text: text.clone(), at: At::Page(*page, *frac) }).collect()
}

/// Rendered pages are kept up to this many bytes (a page at fit width on a 1080p tile is ~3 MB, zoomed 3× ~30 MB).
const KEEP_BYTES: usize = 96 << 20;
const BAR: f64 = 10.0;
/// Room left above a heading the contents jump to, in pages; the heading being read is
/// looked for this far below the view's top too.
pub const ROOM: f64 = 0.03;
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
                let doc = open(lib, path)?;
                let sizes = (0..unsafe { (lib.n_pages)(doc.as_ptr().cast()) }).map(|i| page_size(lib, &doc, i)).collect();
                Some(Doc { doc, sizes })
            })
            .as_ref()
    }

    /// Forgets closed windows' views, and the documents no window shows any more.
    pub fn keep(&mut self, open: impl Fn(i64) -> bool) {
        self.views.retain(|win, _| open(*win));
        let views = &self.views;
        self.docs.retain(|path, _| views.values().any(|v| &v.path == path));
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

    /// Window `win`'s scroll: its file's.
    fn scroll_of(&mut self, win: i64) -> &mut Scroll {
        let path = self.views.get(&win).map_or_else(String::new, |v| v.path.clone());
        self.scroll.entry(path).or_default()
    }

    /// The wheel over window `win`: `px` down (negative: up), or right with `sideways`.
    pub fn wheel(&mut self, win: i64, px: f64, sideways: bool) {
        let st = self.scroll_of(win);
        if sideways { st.left += px } else { st.wheel += px }
    }

    /// Alt+= / Alt+-: window `win`'s pages `factor` times wider; `false` when it shows no pages.
    pub fn zoom(&mut self, win: i64, factor: f64) -> bool {
        if !self.drawn.contains_key(&win) {
            return false;
        }
        let st = self.scroll_of(win);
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
                self.scroll_of(win).jump = Some(((y - grab - shown.r.y) / room).clamp(0.0, 1.0));
                true
            }
            Some(Drag::Select) => {
                let Some(win) = self.selection.as_ref().map(|s| s.win) else { return false };
                // Dragging past the top or bottom edge scrolls.
                if let Some(r) = self.drawn.get(&win).map(|d| d.r) {
                    let past = if y < r.y { y - r.y } else if y > r.y + r.h { y - r.y - r.h } else { 0.0 };
                    self.scroll_of(win).wheel += past / 2.0;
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
    pub fn draw(&mut self, cr: &Context, r: Rect, win: i64, scale: f64, (mark, caret): (u32, u32), mode: &str) -> bool {
        let Some(v) = self.views.get(&win).cloned() else { return false };
        let Some(sizes) = self.doc(&v.path).map(|d| d.sizes.clone()) else { return false };
        let st = self.scroll_of(win);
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
            let held = st.hold.take() == Some(v.page);
            if !held && (cy < top || cy > top + r.h) {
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
                let surface = self.page(&v.path, i, (width * scale).round() as i32, k * scale);
                paper(cr, Rect { x: x0, y, w: width, h }, surface.as_ref(), scale, mode);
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
        let track = Rect { x: r.x + r.w - BAR + 2.0, y: r.y, w: BAR - 4.0, h: r.h };
        let thumb = (total > r.h).then(|| {
            let (pos, size) = (top / max_top.max(1.0), r.h / total);
            crate::chrome::scrollbar(cr, (mark, caret), track, pos, size);
            let t = crate::chrome::thumb(track, pos, size);
            (t.y, t.h)
        });
        self.drawn.insert(win, Shown { r, pages, thumb });
        let keep: Vec<String> = self.views.values().flat_map(|v| v.found.iter().cloned()).collect();
        self.found.retain(|(_, _, t), _| keep.contains(t));
        true
    }

    /// Window `win`'s pages: how many, and the top of its view in pages (2.5: halfway down
    /// the third) once it has been drawn.
    pub fn pages(&self, win: i64) -> Option<(usize, f64)> {
        let path = &self.views.get(&win)?.path;
        let n = self.docs.get(path)?.as_ref()?.sizes.len();
        Some((n, self.scroll.get(path).map_or(0.0, |s| s.top)))
    }

    /// The contents panel's jump: `page` at `frac` goes to the top of window `win`'s view.
    pub fn show_at(&mut self, win: i64, page: usize, frac: f64) {
        let st = self.scroll_of(win);
        // A little room above: a heading's place from the text is estimated and can fall just below it.
        (st.top, st.wheel, st.jump, st.hold) = (page as f64 + (frac - ROOM).max(0.0), 0.0, None, Some(page));
    }

    /// Window `win`'s pages as a column of thumbnails `w` px wide, centred in `r` and scrolled
    /// `top` px; each thumbnail's rect and page, the column's height (`label` px under each),
    /// and page `follow`'s top and height in the column.
    pub fn thumbs(&mut self, cr: &Context, r: Rect, win: i64, (w, label, top): (f64, f64, f64), follow: usize, (scale, mode): (f64, &str)) -> (Vec<(Rect, usize)>, f64, (f64, f64)) {
        let Some(path) = self.views.get(&win).map(|v| v.path.clone()) else { return (Vec::new(), 0.0, (0.0, 0.0)) };
        let Some(sizes) = self.doc(&path).map(|d| d.sizes.clone()) else { return (Vec::new(), 0.0, (0.0, 0.0)) };
        let mut followed = (0.0, 0.0);
        let x = r.x + (r.w - w) / 2.0;
        let mut y = r.y + GAP - top;
        let mut out = Vec::new();
        for (i, (pw, ph)) in sizes.iter().enumerate() {
            let h = ph * w / pw;
            if i == follow {
                followed = (y + top - r.y, h + label);
            }
            if y < r.y + r.h && y + h > r.y {
                let surface = self.page(&path, i, (w * scale).round() as i32, w / pw * scale);
                paper(cr, Rect { x, y, w, h }, surface.as_ref(), scale, mode);
                out.push((Rect { x, y, w, h }, i));
            }
            y += h + label + GAP;
        }
        (out, y + top - r.y, followed)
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
    fn larger_type_lines_become_headings_by_size() {
        let page = |lines: &[(&str, f64)]| lines.iter().map(|(t, s)| (t.to_string(), *s)).collect::<Vec<_>>();
        let body = "a long line of ordinary body text";
        let pages = [
            page(&[("Running head", 14.0), ("Guide", 20.0), (body, 11.0), ("Install", 15.0), (body, 11.0), (body, 11.0)]),
            page(&[("Running head", 14.0), ("A heading wrapped", 15.0), ("onto two lines", 15.0), (body, 11.0)]),
            page(&[("Running head", 14.0), (body, 11.0), ("12", 15.0)]),
        ];
        let found: Vec<(u8, String, usize)> = headings_by_size(&pages).into_iter().map(|h| (h.level, h.text, match h.at { At::Page(p, _) => p, At::Row(_) => 99 })).collect();
        assert_eq!(found, [(1, "Guide".to_string(), 0), (2, "Install".into(), 0), (2, "A heading wrapped onto two lines".into(), 1)], "running heads (3 pages) and bare numbers are left out");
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
