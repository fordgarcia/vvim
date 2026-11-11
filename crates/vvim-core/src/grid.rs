// SPDX-License-Identifier: GPL-3.0-or-later
//! Equal grid (VVIM design 004 §4): one tile fills the region, two or three sit side by
//! side, four make 2 × 2, then ⌊√n⌋ rows. The last tile of a short last row takes the
//! rest of that row (five tiles: the fifth spans two cells). Columns and rows start
//! equal; resizing (keys or a gap drag) gives them weights.

use crate::tiles::{Direction, Rect, TileId};

#[derive(Debug, Clone, Default)]
pub struct Grid {
    ids: Vec<TileId>,
    focused: Option<TileId>,
    /// Column and row weights; missing ones are 1.
    col_weights: Vec<f64>,
    row_weights: Vec<f64>,
}

/// A column or row keeps at least this share of the two a border divides.
const MIN_SHARE: f64 = 0.1;

/// Rows and columns for `n` tiles.
fn shape(n: usize) -> (usize, usize) {
    let rows = (n as f64).sqrt().floor() as usize;
    (rows, n.div_ceil(rows))
}

/// `total` px split by `weights` into `count` parts.
fn sizes(weights: &[f64], count: usize, total: f64) -> Vec<f64> {
    let w: Vec<f64> = (0..count).map(|i| weights.get(i).copied().unwrap_or(1.0)).collect();
    let sum: f64 = w.iter().sum();
    w.iter().map(|v| total * v / sum).collect()
}

impl Grid {
    pub fn from_ids(ids: &[TileId], focused: Option<TileId>) -> Grid {
        Grid { ids: ids.to_vec(), focused: focused.or(ids.first().copied()), ..Grid::default() }
    }

    pub fn focused(&self) -> Option<TileId> {
        self.focused
    }

    pub fn focus(&mut self, id: TileId) {
        if self.ids.contains(&id) {
            self.focused = Some(id);
        }
    }

    pub fn ids(&self) -> Vec<TileId> {
        self.ids.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Adds `id` after the focused tile and focuses it.
    pub fn insert(&mut self, id: TileId) {
        let at = self.focused.and_then(|f| self.ids.iter().position(|&i| i == f)).map_or(self.ids.len(), |i| i + 1);
        self.ids.insert(at, id);
        self.focused = Some(id);
    }

    /// Removes a tile; focus moves to the one before it (or the new first).
    pub fn close(&mut self, id: TileId) -> bool {
        let Some(i) = self.ids.iter().position(|&t| t == id) else { return false };
        self.ids.remove(i);
        if self.focused == Some(id) {
            self.focused = self.ids.get(i.saturating_sub(1)).copied();
        }
        true
    }

    pub fn layout(&self, area: Rect, gap: f64) -> Vec<(TileId, Rect)> {
        let n = self.ids.len();
        if n == 0 {
            return Vec::new();
        }
        let (rows, cols) = shape(n);
        let widths = sizes(&self.col_weights, cols, (area.w - gap * (cols - 1) as f64).max(0.0));
        let heights = sizes(&self.row_weights, rows, (area.h - gap * (rows - 1) as f64).max(0.0));
        let start = |sizes: &[f64], i: usize| sizes[..i].iter().sum::<f64>() + i as f64 * gap;
        self.ids
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let (c, r) = (i % cols, i / cols);
                let x = area.x + start(&widths, c);
                let w = if i == n - 1 { area.x + area.w - x } else { widths[c] };
                (id, Rect { x, y: area.y + start(&heights, r), w, h: heights[r] })
            })
            .collect()
    }

    pub fn focus_direction(&mut self, direction: Direction, area: Rect, gap: f64) {
        if let Some(next) = self.focused.and_then(|f| nearest(&self.layout(area, gap), f, direction)) {
            self.focused = Some(next);
        }
    }

    /// Moves a border of the focused tile in `direction` by `amount` of the two parts it
    /// divides: the one after its column/row, or before it for the last one.
    pub fn resize_focused(&mut self, direction: Direction, amount: f64) {
        let Some(i) = self.focused.and_then(|f| self.ids.iter().position(|&t| t == f)) else { return };
        let (rows, cols) = shape(self.ids.len());
        let (weights, at, count, forward) = match direction {
            Direction::Right => (&mut self.col_weights, i % cols, cols, true),
            Direction::Left => (&mut self.col_weights, i % cols, cols, false),
            Direction::Down => (&mut self.row_weights, i / cols, rows, true),
            Direction::Up => (&mut self.row_weights, i / cols, rows, false),
        };
        if count < 2 {
            return;
        }
        if weights.len() < count {
            weights.resize(count, 1.0);
        }
        let (a, b) = if at + 1 < count { (at, at + 1) } else { (at - 1, at) };
        let pair = weights[a] + weights[b];
        // Forward moves the border right/down: `a` grows from `b`.
        let (from, to) = if forward { (b, a) } else { (a, b) };
        let moved = (amount * pair).min(weights[from] - MIN_SHARE * pair).max(0.0);
        weights[from] -= moved;
        weights[to] += moved;
    }

    /// Swaps the focused tile with its neighbour in `direction`.
    pub fn move_focused(&mut self, direction: Direction, area: Rect, gap: f64) {
        let Some(f) = self.focused else { return };
        let Some(other) = nearest(&self.layout(area, gap), f, direction) else { return };
        let (a, b) = (self.ids.iter().position(|&i| i == f), self.ids.iter().position(|&i| i == other));
        if let (Some(a), Some(b)) = (a, b) {
            self.ids.swap(a, b);
        }
    }
}

/// The closest tile wholly on `direction`'s side of `from`, preferring ones in line with it.
pub fn nearest(rects: &[(TileId, Rect)], from: TileId, direction: Direction) -> Option<TileId> {
    let r = rects.iter().find(|(id, _)| *id == from)?.1;
    let centre = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (cx, cy) = centre(&r);
    rects
        .iter()
        .filter(|(id, o)| {
            *id != from
                && match direction {
                    Direction::Left => o.x + o.w <= r.x + 0.5,
                    Direction::Right => o.x >= r.x + r.w - 0.5,
                    Direction::Up => o.y + o.h <= r.y + 0.5,
                    Direction::Down => o.y >= r.y + r.h - 0.5,
                }
        })
        .min_by(|a, b| {
            let cost = |o: &Rect| {
                let (ox, oy) = centre(o);
                match direction {
                    Direction::Left | Direction::Right => (ox - cx).abs() + 2.0 * (oy - cy).abs(),
                    Direction::Up | Direction::Down => (oy - cy).abs() + 2.0 * (ox - cx).abs(),
                }
            };
            cost(&a.1).total_cmp(&cost(&b.1))
        })
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect { x: 0.0, y: 0.0, w: 900.0, h: 601.0 };

    fn grid(n: u32) -> Grid {
        Grid::from_ids(&(0..n).collect::<Vec<_>>(), None)
    }

    fn shape(n: u32) -> Vec<(f64, f64, f64, f64)> {
        grid(n).layout(AREA, 1.0).into_iter().map(|(_, r)| (r.x.round(), r.y.round(), r.w.round(), r.h.round())).collect()
    }

    #[test]
    fn counts_follow_the_design_table() {
        assert_eq!(shape(1), [(0.0, 0.0, 900.0, 601.0)]);
        assert_eq!(shape(2).iter().map(|r| r.1).collect::<Vec<_>>(), [0.0, 0.0], "two columns");
        assert_eq!(shape(3).len(), 3);
        assert!(shape(3).iter().all(|r| r.1 == 0.0), "three columns");
        assert_eq!(shape(4).iter().filter(|r| r.1 > 0.0).count(), 2, "2 × 2");
        let five = shape(5);
        assert_eq!(five[4].2, 900.0 - five[4].0, "the fifth spans the rest of its row");
        assert!(five[4].2 > five[3].2 * 1.9);
        assert_eq!(shape(6).iter().filter(|r| r.1 > 0.0).count(), 3, "3 × 2");
    }

    #[test]
    fn borders_move_with_resizes_and_stop_at_the_minimum() {
        let mut g = grid(2);
        g.focus(0);
        g.resize_focused(Direction::Right, 0.1);
        let r = g.layout(AREA, 1.0);
        assert!(r[0].1.w > r[1].1.w, "the left column grew");
        assert_eq!(r[1].1.x + r[1].1.w, 900.0, "still fills the area");
        g.focus(1);
        g.resize_focused(Direction::Right, 0.1);
        let back = g.layout(AREA, 1.0);
        assert!(back[1].1.x > r[1].1.x, "the last column moves its left border right");
        for _ in 0..50 {
            g.resize_focused(Direction::Left, 0.1);
        }
        let min = g.layout(AREA, 1.0);
        assert!(min[0].1.w >= 899.0 * MIN_SHARE - 1e-6, "{}", min[0].1.w);
    }

    #[test]
    fn focus_and_moves_follow_the_picture() {
        let mut g = grid(4);
        g.focus(0);
        g.focus_direction(Direction::Down, AREA, 1.0);
        assert_eq!(g.focused(), Some(2));
        g.focus_direction(Direction::Right, AREA, 1.0);
        assert_eq!(g.focused(), Some(3));
        g.focus_direction(Direction::Right, AREA, 1.0);
        assert_eq!(g.focused(), Some(3), "nothing further right");
        g.move_focused(Direction::Up, AREA, 1.0);
        assert_eq!(g.ids(), [0, 3, 2, 1]);
        g.insert(9);
        assert_eq!(g.ids(), [0, 3, 9, 2, 1], "new tiles follow the focused one");
        assert!(g.close(9));
        assert_eq!(g.focused(), Some(3));
    }
}
