// SPDX-License-Identifier: GPL-3.0-or-later
//! Neovim's screen as its `redraw` events describe it (ext_linegrid + ext_multigrid):
//! grids of cells, highlights, windows and floats. Rows that changed are marked dirty
//! for the painter.

use rmpv::Value;
use std::collections::HashMap;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Attr {
    pub fg: Option<u32>,
    pub bg: Option<u32>,
    pub sp: Option<u32>,
    pub reverse: bool,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub undercurl: bool,
    pub underdouble: bool,
    /// Dotted or dashed.
    pub underdotted: bool,
    pub strikethrough: bool,
}

pub struct Grid {
    pub w: usize,
    pub h: usize,
    /// Text and highlight id per cell, row by row. A double-width character's second
    /// cell holds "".
    pub cells: Vec<(String, u64)>,
    pub dirty: Vec<bool>,
    /// `grid_scroll`s since the last paint: the painter shifts the pixels the same way, so
    /// only rows that are new or changed get repainted.
    pub scrolls: Vec<Scroll>,
}

/// Rows `top..bot`, columns `left..right` moved up by `rows` (down when negative).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroll {
    pub top: usize,
    pub bot: usize,
    pub left: usize,
    pub right: usize,
    pub rows: i64,
}

impl Grid {
    fn new(w: usize, h: usize) -> Grid {
        Grid { w, h, cells: vec![(" ".into(), 0); w * h], dirty: vec![true; h], scrolls: Vec::new() }
    }

    fn resize(&mut self, w: usize, h: usize) {
        let mut next = Grid::new(w, h);
        for r in 0..h.min(self.h) {
            for c in 0..w.min(self.w) {
                next.cells[r * w + c] = std::mem::take(&mut self.cells[r * self.w + c]);
            }
        }
        *self = next;
    }

    pub fn row(&self, r: usize) -> &[(String, u64)] {
        &self.cells[r * self.w..(r + 1) * self.w]
    }

    fn copy_row(&mut self, from: usize, to: usize, left: usize, right: usize) {
        for c in left..right.min(self.w) {
            self.cells[to * self.w + c] = self.cells[from * self.w + c].clone();
        }
        // The row's pixels move with it (`scrolls`); only a row still to paint stays dirty.
        self.dirty[to] = self.dirty[from];
    }
}

pub struct Float {
    pub anchor: String,
    pub anchor_grid: u64,
    pub row: f64,
    pub col: f64,
    pub z: i64,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Viewport {
    pub top: u64,
    pub bottom: u64,
    pub line: u64,
    pub col: u64,
    pub lines: u64,
}

/// What the window layer must act on after a batch.
#[derive(Debug, PartialEq)]
pub enum Change {
    /// A window shown in a grid for the first time: (grid, window handle, its number).
    Window(u64, Value, i64),
    /// A window's grid stopped being a tile (closed or turned into a float).
    Gone(u64),
    /// Its tabpage was left: the tile stays in its workspace, not drawn.
    Hidden(u64),
    /// A hidden window shows again (its tabpage became current).
    Shown(u64),
    /// The cursor moved to this grid.
    Cursor(u64),
    Flush,
}

#[derive(Default)]
pub struct Screen {
    pub grids: HashMap<u64, Grid>,
    pub hl: HashMap<u64, Attr>,
    pub fg: u32,
    pub bg: u32,
    pub sp: u32,
    pub mode: String,
    pub cursor: (u64, usize, usize),
    /// Tiled window grids → their window handles (hidden ones included).
    pub wins: HashMap<u64, Value>,
    pub hidden: std::collections::HashSet<u64>,
    pub floats: HashMap<u64, Float>,
    /// The message grid and its row on grid 1 (`msg_set_pos`).
    pub msg: Option<(u64, usize)>,
    pub viewports: HashMap<u64, Viewport>,
    /// Text and background for a colour scheme that sets none (transparent themes send -1).
    pub fallback: (u32, u32),
    /// What `default_colors_set` said, `None` for "not set".
    reported: (Option<u32>, Option<u32>),
    /// The colour scheme leaves Normal's background unset (transparent themes); Neovim
    /// still reports black then, so the Lua side says so.
    pub transparent: bool,
}

/// A window handle's number (handles arrive as msgpack ext values).
pub fn handle_number(v: &Value) -> Option<i64> {
    match v {
        Value::Ext(_, bytes) => rmpv::decode::read_value(&mut &bytes[..]).ok()?.as_i64(),
        other => other.as_i64(),
    }
}

impl Screen {
    pub fn new() -> Screen {
        Screen { fg: 0xdcd7c3, bg: 0x0b0d0b, sp: 0xff0000, mode: "normal".into(), fallback: (0xdcd7c3, 0x0b0d0b), ..Screen::default() }
    }

    pub fn set_transparent(&mut self, transparent: bool) {
        self.transparent = transparent;
        self.resolve_defaults();
    }

    pub fn set_fallback(&mut self, fg: u32, bg: u32) {
        self.fallback = (fg, bg);
        self.resolve_defaults();
    }

    fn resolve_defaults(&mut self) {
        let bg = if self.transparent { None } else { self.reported.1 };
        let (fg, bg) = (self.reported.0.unwrap_or(self.fallback.0), bg.unwrap_or(self.fallback.1));
        if (fg, bg) != (self.fg, self.bg) {
            (self.fg, self.bg) = (fg, bg);
            self.all_dirty();
        }
    }

    pub fn attr(&self, hl: u64) -> Attr {
        self.hl.get(&hl).cloned().unwrap_or_default()
    }

    fn all_dirty(&mut self) {
        for g in self.grids.values_mut() {
            g.dirty.fill(true);
        }
    }

    pub fn apply(&mut self, events: &[Value]) -> Vec<Change> {
        let mut changes = Vec::new();
        for event in events {
            let Some(event) = event.as_array() else { continue };
            let Some(name) = event.first().and_then(Value::as_str) else { continue };
            for args in &event[1..] {
                let a = args.as_array().map_or(&[][..], Vec::as_slice);
                self.event(name, a, &mut changes);
            }
        }
        changes
    }

    fn event(&mut self, name: &str, a: &[Value], changes: &mut Vec<Change>) {
        let u = |i: usize| a.get(i).and_then(Value::as_u64).unwrap_or(0);
        let i = |i: usize| a.get(i).and_then(Value::as_i64).unwrap_or(0);
        match name {
            "grid_resize" => {
                let (w, h) = (u(1) as usize, u(2) as usize);
                self.grids.entry(u(0)).and_modify(|g| g.resize(w, h)).or_insert_with(|| Grid::new(w, h));
            }
            "grid_clear" => {
                if let Some(g) = self.grids.get_mut(&u(0)) {
                    *g = Grid::new(g.w, g.h);
                }
            }
            "grid_destroy" => {
                let grid = u(0);
                self.grids.remove(&grid);
                self.viewports.remove(&grid);
                self.floats.remove(&grid);
                self.hidden.remove(&grid);
            }
            "grid_line" => self.grid_line(u(0), u(1) as usize, u(2) as usize, a.get(3)),
            "grid_scroll" => self.grid_scroll(u(0), u(1) as usize, u(2) as usize, u(3) as usize, u(4) as usize, i(5)),
            "grid_cursor_goto" => {
                let old = self.cursor;
                self.cursor = (u(0), u(1) as usize, u(2) as usize);
                if old.0 != self.cursor.0 {
                    changes.push(Change::Cursor(self.cursor.0));
                }
            }
            "hl_attr_define" => {
                let attr = parse_attr(a.get(1));
                if self.hl.insert(u(0), attr.clone()).is_some_and(|old| old != attr) {
                    self.all_dirty();
                }
            }
            "default_colors_set" => {
                let colour = |i: usize| a.get(i).and_then(Value::as_i64).filter(|c| *c >= 0).map(|c| c as u32);
                self.reported = (colour(0), colour(1));
                self.sp = colour(2).unwrap_or(0xff0000);
                self.all_dirty();
                self.resolve_defaults();
            }
            "mode_change" => self.mode = a.first().and_then(Value::as_str).unwrap_or("").to_string(),
            "win_pos" => {
                let grid = u(0);
                self.floats.remove(&grid);
                match self.wins.entry(grid) {
                    std::collections::hash_map::Entry::Occupied(_) => {
                        if self.hidden.remove(&grid) {
                            changes.push(Change::Shown(grid));
                        }
                    }
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        if let Some(handle) = a.get(1) {
                            slot.insert(handle.clone());
                            changes.push(Change::Window(grid, handle.clone(), handle_number(handle).unwrap_or(0)));
                        }
                    }
                }
            }
            "win_float_pos" => {
                let grid = u(0);
                self.hidden.remove(&grid);
                if self.wins.remove(&grid).is_some() {
                    changes.push(Change::Gone(grid));
                }
                let f = |i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
                let anchor = a.get(2).and_then(Value::as_str).unwrap_or("NW").to_string();
                self.floats.insert(grid, Float { anchor, anchor_grid: u(3), row: f(4), col: f(5), z: i(7) });
            }
            "win_hide" => {
                let grid = u(0);
                if self.wins.contains_key(&grid) && self.hidden.insert(grid) {
                    changes.push(Change::Hidden(grid));
                }
            }
            "win_close" => {
                let grid = u(0);
                self.floats.remove(&grid);
                self.hidden.remove(&grid);
                if self.wins.remove(&grid).is_some() {
                    changes.push(Change::Gone(grid));
                }
            }
            "msg_set_pos" => self.msg = Some((u(0), u(1) as usize)),
            "win_viewport" => {
                self.viewports.insert(u(0), Viewport { top: u(2), bottom: u(3), line: u(4), col: u(5), lines: u(6) });
            }
            "flush" => changes.push(Change::Flush),
            _ => {}
        }
    }

    fn grid_line(&mut self, grid: u64, row: usize, mut col: usize, cells: Option<&Value>) {
        let Some(g) = self.grids.get_mut(&grid) else { return };
        if row >= g.h {
            return;
        }
        let mut hl = 0;
        for cell in cells.and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            let Some(c) = cell.as_array() else { continue };
            let text = c.first().and_then(Value::as_str).unwrap_or(" ");
            if let Some(id) = c.get(1).and_then(Value::as_u64) {
                hl = id;
            }
            let repeat = c.get(2).and_then(Value::as_u64).unwrap_or(1);
            for _ in 0..repeat {
                if col < g.w {
                    g.cells[row * g.w + col] = (text.to_string(), hl);
                }
                col += 1;
            }
        }
        g.dirty[row] = true;
    }

    fn grid_scroll(&mut self, grid: u64, top: usize, bot: usize, left: usize, right: usize, rows: i64) {
        let Some(g) = self.grids.get_mut(&grid) else { return };
        let bot = bot.min(g.h);
        g.scrolls.push(Scroll { top, bot, left, right: right.min(g.w), rows });
        let n = rows.unsigned_abs() as usize;
        if rows > 0 {
            for r in top..bot.saturating_sub(n) {
                g.copy_row(r + n, r, left, right);
            }
        } else {
            for r in (top + n..bot).rev() {
                g.copy_row(r - n, r, left, right);
            }
        }
    }
}

fn parse_attr(map: Option<&Value>) -> Attr {
    let mut attr = Attr::default();
    for (k, v) in map.and_then(Value::as_map).map_or(&[][..], Vec::as_slice) {
        let colour = || v.as_u64().map(|c| c as u32);
        match k.as_str().unwrap_or("") {
            "foreground" => attr.fg = colour(),
            "background" => attr.bg = colour(),
            "special" => attr.sp = colour(),
            "reverse" => attr.reverse = true,
            "bold" => attr.bold = true,
            "italic" => attr.italic = true,
            "underline" => attr.underline = true,
            "undercurl" => attr.undercurl = true,
            "underdouble" => attr.underdouble = true,
            "underdotted" | "underdashed" => attr.underdotted = true,
            "strikethrough" => attr.strikethrough = true,
            _ => {}
        }
    }
    attr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn underline_styles_stay_apart() {
        let map = |k: &str| Value::Map(vec![(k.into(), true.into())]);
        assert!(parse_attr(Some(&map("underdotted"))).underdotted && !parse_attr(Some(&map("underdotted"))).undercurl);
        assert!(parse_attr(Some(&map("underdashed"))).underdotted);
        assert!(parse_attr(Some(&map("underdouble"))).underdouble);
        assert!(parse_attr(Some(&map("undercurl"))).undercurl);
    }

    fn ev(name: &str, args: Vec<Value>) -> Value {
        Value::Array(vec![name.into(), Value::Array(args)])
    }

    #[test]
    fn lines_repeat_and_keep_their_highlight() {
        let mut s = Screen::new();
        s.apply(&[ev("grid_resize", vec![2.into(), 5.into(), 2.into()])]);
        let cells = Value::Array(vec![Value::Array(vec!["a".into(), 3.into()]), Value::Array(vec!["b".into()]), Value::Array(vec![" ".into(), 0.into(), 2.into()])]);
        s.grids.get_mut(&2).unwrap().dirty.fill(false);
        s.apply(&[ev("grid_line", vec![2.into(), 1.into(), 0.into(), cells, false.into()])]);
        let g = &s.grids[&2];
        let row: Vec<(&str, u64)> = g.row(1).iter().map(|(t, h)| (t.as_str(), *h)).collect();
        assert_eq!(row, [("a", 3), ("b", 3), (" ", 0), (" ", 0), (" ", 0)]);
        assert_eq!(g.dirty, [false, true]);
    }

    #[test]
    fn scrolling_up_moves_rows_up() {
        let mut s = Screen::new();
        s.apply(&[ev("grid_resize", vec![2.into(), 1.into(), 4.into()])]);
        for r in 0..4u64 {
            let cells = Value::Array(vec![Value::Array(vec![r.to_string().into(), 0.into()])]);
            s.apply(&[ev("grid_line", vec![2.into(), r.into(), 0.into(), cells, false.into()])]);
        }
        s.apply(&[ev("grid_scroll", vec![2.into(), 0.into(), 4.into(), 0.into(), 1.into(), 1.into(), 0.into()])]);
        let col: Vec<&str> = (0..4).map(|r| s.grids[&2].row(r)[0].0.as_str()).collect();
        assert_eq!(col, ["1", "2", "3", "3"], "the last row waits for Neovim's grid_line");
        let g = s.grids.get_mut(&2).unwrap();
        assert_eq!(g.scrolls, [Scroll { top: 0, bot: 4, left: 0, right: 1, rows: 1 }]);
        g.dirty.fill(false);
        g.scrolls.clear();
        s.apply(&[ev("grid_scroll", vec![2.into(), 0.into(), 4.into(), 0.into(), 1.into(), (-1).into(), 0.into()])]);
        assert_eq!(s.grids[&2].dirty, [false; 4], "moved rows keep their pixels; Neovim's grid_line marks the new one");
    }

    #[test]
    fn a_transparent_scheme_gets_the_fallback_colours() {
        let mut s = Screen::new();
        s.set_fallback(0x111111, 0x222222);
        s.apply(&[ev("default_colors_set", vec![(-1).into(), (-1).into(), (-1).into(), 7.into(), 0.into()])]);
        assert_eq!((s.fg, s.bg), (0x111111, 0x222222));
        s.apply(&[ev("default_colors_set", vec![0xabcdef.into(), (-1).into(), (-1).into(), 7.into(), 0.into()])]);
        assert_eq!((s.fg, s.bg), (0xabcdef, 0x222222));
        s.apply(&[ev("default_colors_set", vec![0xabcdef.into(), 0.into(), (-1).into(), 7.into(), 0.into()])]);
        assert_eq!(s.bg, 0, "black is a colour");
        s.set_transparent(true);
        assert_eq!(s.bg, 0x222222, "unless Normal has no background");
    }

    #[test]
    fn windows_come_and_go_once() {
        let mut s = Screen::new();
        let handle = Value::Ext(1, vec![0xcd, 0x03, 0xe8]);
        assert_eq!(handle_number(&handle), Some(1000));
        let pos = || ev("win_pos", vec![4.into(), handle.clone(), 0.into(), 0.into(), 10.into(), 5.into()]);
        assert_eq!(s.apply(&[pos()]), [Change::Window(4, handle.clone(), 1000)]);
        assert!(s.apply(&[pos()]).is_empty(), "a moved window is not new");
        assert_eq!(s.apply(&[ev("win_hide", vec![4.into()])]), [Change::Hidden(4)]);
        assert_eq!(s.apply(&[pos()]), [Change::Shown(4)], "back on its tabpage");
        assert_eq!(s.apply(&[ev("win_close", vec![4.into()])]), [Change::Gone(4)]);
    }
}
