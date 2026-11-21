// SPDX-License-Identifier: GPL-3.0-or-later
//! The file tree (design 004 §9–10): the workspace folder's entries as rows with guides,
//! filled icons and git marks. The model is plain data; `draw` paints it.

use crate::render::{back, rgb};
use crate::settings::Settings;
use gtk4::cairo::Context;
use gtk4::pango;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use vvim_core::tiles::Rect;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub dir: bool,
    pub open: bool,
    /// For each level down to this row: whether that ancestor (and last, this row) is
    /// the last of its siblings; draws `│ ` / `  ` and `├ ` / `└ `.
    pub lasts: Vec<bool>,
    pub kind: Kind,
}

/// What a row is: a file or folder, one of the workspace's folders (a collapsible parent),
/// or an `Item` (a page or a minimized tile) listed at the folders' level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Entry,
    Root,
    Item(usize),
}

/// A row after the folders: a page (settings, find file…) or a minimized tile.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub label: String,
    /// `settings`, `picker`, `terminal`, `file` (then `path` gives its icon).
    pub icon: &'static str,
    pub path: Option<PathBuf>,
    pub minimized: bool,
}

#[derive(Default)]
pub struct Tree {
    /// The workspace's first folder (Neovim's), then the ones added (Alt+Shift+D).
    pub root: PathBuf,
    pub extra: Vec<PathBuf>,
    /// Folders (roots) folded shut.
    collapsed: HashSet<PathBuf>,
    /// Agent mode: a root's row names its agent instead of the folder.
    /// shortcut: keyed by folder, so two agents in one folder share a row's label and fold, until that is seen used.
    pub labels: HashMap<PathBuf, String>,
    pub items: Vec<Item>,
    expanded: HashSet<PathBuf>,
    pub rows: Vec<Row>,
    pub selected: usize,
    /// First row shown.
    pub top: usize,
    /// Path → `M`, `A` or `?` from `git status`.
    pub git: HashMap<PathBuf, char>,
    pub show_hidden: bool,
    /// vrex: a lone folder is the panel's heading, so it gets no row and its entries sit at the top.
    pub flat: bool,
}

/// A directory's entries: folders first, then by name ignoring case; `.git` never shows.
fn list(dir: &Path, hidden: bool) -> Vec<(PathBuf, bool)> {
    let mut out: Vec<(PathBuf, bool)> = std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(Result::ok)
                .filter(|e| {
                    let name = e.file_name();
                    let name = name.to_string_lossy();
                    name != ".git" && (hidden || !name.starts_with('.'))
                })
                .map(|e| {
                    let path = e.path();
                    let dir = path.is_dir();
                    (path, dir)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|(p, dir)| (!dir, p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()));
    out
}

impl Tree {
    pub fn set_root(&mut self, root: &Path) {
        if self.root != root {
            self.root = root.to_path_buf();
            self.expanded.clear();
            self.collapsed.clear();
            self.selected = 0;
            self.top = 0;
            self.git.clear();
            self.rebuild();
        }
    }

    /// Every folder of the workspace, the first one first.
    pub fn roots(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.root).filter(|r| !r.as_os_str().is_empty()).chain(&self.extra)
    }

    /// The folder (root) `path` is in: the deepest one, as roots can nest.
    pub fn root_of(&self, path: &Path) -> Option<&PathBuf> {
        self.roots().filter(|r| path.starts_with(r)).max_by_key(|r| r.components().count())
    }

    pub fn rebuild(&mut self) {
        let selected = self.rows.get(self.selected).map(|r| r.path.clone());
        self.rows.clear();
        let roots: Vec<PathBuf> = self.roots().cloned().collect();
        if self.flat && roots.len() == 1 && self.labels.is_empty() {
            self.walk(&roots[0], &mut Vec::new());
        } else {
            self.root_rows(roots);
        }
        for (i, item) in self.items.iter().enumerate() {
            self.rows.push(Row { path: item.path.clone().unwrap_or_default(), dir: false, open: false, lasts: Vec::new(), kind: Kind::Item(i) });
        }
        self.selected = selected.and_then(|p| self.rows.iter().position(|r| r.path == p)).unwrap_or(0).min(self.rows.len().saturating_sub(1));
    }

    fn root_rows(&mut self, roots: Vec<PathBuf>) {
        for root in roots {
            let open = !self.collapsed.contains(&root);
            self.rows.push(Row { path: root.clone(), dir: true, open, lasts: Vec::new(), kind: Kind::Root });
            if open {
                self.walk(&root, &mut Vec::new());
            }
        }
    }

    fn walk(&mut self, dir: &Path, lasts: &mut Vec<bool>) {
        let entries = list(dir, self.show_hidden);
        let n = entries.len();
        for (i, (path, is_dir)) in entries.into_iter().enumerate() {
            lasts.push(i + 1 == n);
            let open = is_dir && self.expanded.contains(&path);
            self.rows.push(Row { path: path.clone(), dir: is_dir, open, lasts: lasts.clone(), kind: Kind::Entry });
            if open {
                self.walk(&path, lasts);
            }
            lasts.pop();
        }
    }

    pub fn selected_row(&self) -> Option<&Row> {
        self.rows.get(self.selected)
    }

    pub fn move_by(&mut self, delta: isize) {
        if !self.rows.is_empty() {
            self.selected = self.selected.saturating_add_signed(delta).min(self.rows.len() - 1);
        }
    }

    /// Opens or closes the folder at row `i`.
    pub fn toggle(&mut self, i: usize) {
        let Some(row) = self.rows.get(i).filter(|r| r.dir) else { return };
        let path = row.path.clone();
        let set = if row.kind == Kind::Root { &mut self.collapsed } else { &mut self.expanded };
        if !set.remove(&path) {
            set.insert(path);
        }
        self.selected = i;
        self.rebuild();
    }

    /// `h`: closes the selected folder, else goes to its parent folder's row.
    pub fn collapse(&mut self) {
        let Some(row) = self.selected_row() else { return };
        if row.open {
            self.toggle(self.selected);
        } else if let Some(parent) = row.path.parent().map(Path::to_path_buf)
            && let Some(i) = self.rows.iter().position(|r| r.path == parent)
        {
            self.selected = i;
        }
    }

    pub fn collapse_all(&mut self) {
        self.expanded.clear();
        self.rebuild();
    }

    /// Keeps the selected row among `visible` rows from `top`.
    pub fn scroll_to_selected(&mut self, visible: usize) {
        if self.selected < self.top {
            self.top = self.selected;
        } else if visible > 0 && self.selected >= self.top + visible {
            self.top = self.selected + 1 - visible;
        }
    }

    /// Agent mode's roots: the instances' folders with their agents' names.
    pub fn set_agents(&mut self, roots: Vec<(PathBuf, String)>) {
        let extra: Vec<PathBuf> = roots.iter().map(|(f, _)| f.clone()).collect();
        let labels: HashMap<PathBuf, String> = roots.into_iter().collect();
        if !self.root.as_os_str().is_empty() || self.extra != extra || self.labels != labels {
            self.root = PathBuf::new();
            self.extra = extra;
            self.labels = labels;
            self.rebuild();
        }
    }

    /// Sets the rows after the folders (pages, minimized tiles); rebuilds when they changed.
    pub fn set_items(&mut self, items: Vec<Item>) {
        if self.items != items {
            self.items = items;
            self.rebuild();
        }
    }

    pub fn guides(row: &Row) -> String {
        let mut out = String::new();
        for (i, &last) in row.lasts.iter().enumerate() {
            let own = i + 1 == row.lasts.len();
            out.push_str(match (own, last) {
                (true, true) => "└ ",
                (true, false) => "├ ",
                (false, true) => "  ",
                (false, false) => "│ ",
            });
        }
        out
    }
}

/// `git status --porcelain=v1 -z` → path → `M`, `A` or `?` (files only).
pub fn parse_git_status(root: &Path, out: &[u8]) -> HashMap<PathBuf, char> {
    let mut marks = HashMap::new();
    let mut fields = out.split(|&b| b == 0).filter(|f| f.len() > 3);
    while let Some(f) = fields.next() {
        let (xy, path) = (&f[..2], String::from_utf8_lossy(&f[3..]).into_owned());
        let mark = if xy.contains(&b'?') {
            '?'
        } else if xy.contains(&b'A') {
            'A'
        } else {
            'M'
        };
        // A rename lists the old path next; skip it.
        if xy.contains(&b'R') {
            fields.next();
        }
        marks.insert(root.join(path.trim_end_matches('/')), mark);
    }
    marks
}

pub fn git_status(root: &Path) -> HashMap<PathBuf, char> {
    let out = std::process::Command::new("git").arg("-C").arg(root).args(["status", "--porcelain=v1", "-z"]).output();
    match out {
        Ok(o) if o.status.success() => {
            // Paths are relative to the repository's top, which may be above `root`.
            let top = std::process::Command::new("git").arg("-C").arg(root).args(["rev-parse", "--show-toplevel"]).output().ok().map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()));
            parse_git_status(&top.unwrap_or_else(|| root.to_path_buf()), &o.stdout)
        }
        _ => HashMap::new(),
    }
}

/// Header buttons, left to right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    NewFile,
    NewFolder,
    Refresh,
    CollapseAll,
}

/// A click target in the drawn tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Row(usize),
    Button(Button),
    /// The × a folder or item row shows while hovered.
    Close(usize),
}

pub fn ui_font(s: &Settings, bold: bool) -> pango::FontDescription {
    let mut f = pango::FontDescription::from_string(&format!("{} {}px", s.ui_family(), s.ui_px("tree.font_size")));
    if bold {
        f.set_weight(pango::Weight::Bold);
    }
    f
}

/// Rows that fit under the header.
pub fn visible_rows(s: &Settings, r: Rect) -> usize {
    ((r.h - s.num("tree.header_height")) / s.num("tree.row_height")).max(0.0) as usize
}

/// Design 004 §9: header (folder name + four buttons), then rows: each folder of the
/// workspace (a parent that folds), then pages and minimized tiles. A folder or item row
/// shows its × while the pointer (`hover`) is on it. Returns click targets.
pub fn draw(cr: &Context, s: &Settings, tree: &Tree, r: Rect, title: &str, focused: bool, hover: Option<(f64, f64)>) -> Vec<(Rect, Hit)> {
    let mut hits = Vec::new();
    cr.rectangle(r.x, r.y, r.w, r.h);
    back(cr, s.color(if crate::chrome::vrex(s) { "colors.window" } else { "colors.bg" }));
    let layout = pangocairo::functions::create_layout(cr);
    let (font, bold) = (ui_font(s, false), ui_font(s, true));
    let header = s.num("tree.header_height");
    let text = |layout: &pango::Layout, f: &pango::FontDescription, t: &str, colour: u32, x: f64, y: f64, h: f64| {
        layout.set_font_description(Some(f));
        layout.set_text(t);
        let (w, th) = layout.pixel_size();
        rgb(cr, colour);
        cr.move_to(x, y + (h - th as f64) / 2.0);
        pangocairo::functions::show_layout(cr, layout);
        w as f64
    };
    let _ = cr.save();
    cr.rectangle(r.x, r.y, r.w - 4.0 * 28.0 - 12.0, header);
    cr.clip();
    // Design 003: the folder's name is a small uppercase heading, as "WORKSPACES" above it.
    if crate::chrome::vrex(s) {
        crate::popup::caps(cr, s, &layout, title, r.x + 16.0, (r.y, header));
    } else {
        text(&layout, &bold, title, s.color("colors.fg"), r.x + 16.0, r.y, header);
    }
    let _ = cr.restore();
    let buttons = [Button::NewFile, Button::NewFolder, Button::Refresh, Button::CollapseAll];
    for (i, b) in buttons.into_iter().enumerate() {
        let br = Rect { x: r.x + r.w - 12.0 - (4 - i) as f64 * 28.0, y: r.y + (header - 28.0) / 2.0, w: 28.0, h: 28.0 };
        // Design 002 §6: the header's icons muted.
        button_icon(cr, b, br, s.color(if crate::chrome::vrex(s) { "colors.name_tag" } else { "colors.bar_text" }));
        hits.push((br, Hit::Button(b)));
    }

    let row_h = s.num("tree.row_height");
    let visible = visible_rows(s, r);
    for (n, row) in tree.rows.iter().enumerate().skip(tree.top).take(visible) {
        let y = r.y + header + (n - tree.top) as f64 * row_h;
        let rr = Rect { x: r.x + 8.0, y, w: r.w - 16.0, h: row_h };
        let selected = n == tree.selected;
        if selected {
            crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color(if focused { "colors.select" } else { "colors.tree_select_idle" }));
        }
        let mut x = rr.x + 4.0;
        let size = s.num("tree.icon_size");
        let hovered = hover.is_some_and(|(hx, hy)| hx >= rr.x && hx < rr.x + rr.w && hy >= rr.y && hy < rr.y + rr.h);
        if row.kind != Kind::Entry {
            let (label, colour) = match row.kind {
                Kind::Item(i) => {
                    let item = &tree.items[i];
                    let at = Rect { x, y: y + (row_h - 16.0) / 2.0, w: 16.0, h: 16.0 };
                    match (item.icon, &item.path) {
                        ("terminal", _) => {
                            text(&layout, &font, ">_", s.color("colors.name_tag"), x, y, row_h);
                        }
                        // A page: its kind names the icon.
                        (kind, None) => crate::chrome::page_icon(cr, at, kind, s.color("colors.mode_visual")),
                        (_, Some(path)) => crate::chrome::scaled(cr, size / 16.0, (x, y + row_h / 2.0), || icon(cr, s, path, false, false, x, y + row_h / 2.0)),
                    }
                    // A minimized tile's name is muted until it comes back.
                    (item.label.clone(), s.color(if item.minimized { "colors.name_tag" } else { "colors.fg" }))
                }
                _ => {
                    // A folder of the workspace (or an agent instance): its chevron, then its icon.
                    let chevron = if row.open { "chevron_down" } else { "chevron_right" };
                    if crate::chrome::codicon(cr, chevron, Rect { x, y, w: 14.0, h: row_h }, 14.0, s.color("colors.name_tag")) {
                        x += 18.0;
                    } else {
                        x += text(&layout, &font, if row.open { "▾" } else { "▸" }, s.color("colors.name_tag"), x, y, row_h) + 4.0;
                    }
                    let folder = row.path.file_name().map_or_else(|| row.path.display().to_string(), |n| n.to_string_lossy().into_owned());
                    match tree.labels.get(&row.path) {
                        Some(agent) => {
                            text(&layout, &bold, "✳", s.color("colors.mode_insert"), x + 1.0, y, row_h);
                            (format!("{agent} · {folder}"), s.color("colors.fg"))
                        }
                        None => {
                            crate::chrome::scaled(cr, size / 16.0, (x, y + row_h / 2.0), || icon(cr, s, &row.path, true, row.open, x, y + row_h / 2.0));
                            (folder, s.color("colors.fg"))
                        }
                    }
                }
            };
            x += size + 8.0;
            let _ = cr.save();
            cr.rectangle(x, y, (rr.x + rr.w - 28.0 - x).max(0.0), row_h);
            cr.clip();
            text(&layout, &bold, &label, colour, x, y, row_h);
            let _ = cr.restore();
            hits.push((rr, Hit::Row(n)));
            if hovered {
                let close = Rect { x: rr.x + rr.w - 26.0, y: y + (row_h - 24.0) / 2.0, w: 24.0, h: 24.0 };
                crate::chrome::icon(cr, "close", close, s.color("colors.name_tag"));
                hits.push((close, Hit::Close(n)));
            }
            continue;
        }
        // Guides off keeps their room, so children stay indented under their folder.
        let guides = Tree::guides(row);
        if s.flag("tree.guides") {
            x += text(&layout, &font, &guides, s.color("colors.tree_guide"), x, y, row_h);
        } else {
            layout.set_font_description(Some(&font));
            layout.set_text(&guides);
            x += layout.pixel_size().0 as f64;
        }
        crate::chrome::scaled(cr, size / 16.0, (x, y + row_h / 2.0), || icon(cr, s, &row.path, row.dir, row.open, x, y + row_h / 2.0));
        x += size + 8.0;
        let label = row.path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let colour = if row.dir || selected { s.color("colors.fg") } else { s.color("colors.bar_text") };
        let _ = cr.save();
        cr.rectangle(x, y, (rr.x + rr.w - 24.0 - x).max(0.0), row_h);
        cr.clip();
        text(&layout, if selected { &bold } else { &font }, &label, colour, x, y, row_h);
        let _ = cr.restore();
        if s.flag("tree.git_marks")
            && let Some(&mark) = tree.git.get(&row.path)
        {
            let key = match mark {
                'A' => "colors.added",
                '?' => "colors.name_tag",
                _ => "colors.modified",
            };
            text(&layout, &font, &mark.to_string(), s.color(key), rr.x + rr.w - 16.0, y, row_h);
        }
        hits.push((rr, Hit::Row(n)));
    }
    hits
}

fn button_icon(cr: &Context, b: Button, r: Rect, ink: u32) {
    let name = match b {
        Button::NewFile => "new_file",
        Button::NewFolder => "new_folder",
        Button::Refresh => "reload",
        Button::CollapseAll => "collapse",
    };
    crate::chrome::icon(cr, name, r, ink);
}

/// Design 004 §10: filled 16px icons on a 24-unit grid, marks in the fill's ink colour.
pub fn icon(cr: &Context, s: &Settings, path: &Path, dir: bool, open: bool, x: f64, cy: f64) {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // vrex (design 003): folders and plain files are Codicons; the coloured file badges stay.
    if crate::chrome::nerd_file_icon(cr, s, &ext, dir, open, vvim_core::tiles::Rect { x, y: cy - 8.0, w: 16.0, h: 16.0 }) {
        return;
    }
    let badged = matches!(ext.as_str(), "py" | "ipynb" | "csv" | "tsv" | "md" | "markdown" | "lua" | "pdf");
    if crate::chrome::vrex(s) && (dir || !badged) {
        let (name, colour) = if dir { (if open { "open" } else { "folder" }, "colors.icon_folder") } else { ("file", "colors.icon_file") };
        if crate::chrome::codicon(cr, name, vvim_core::tiles::Rect { x, y: cy - 8.0, w: 16.0, h: 16.0 }, 16.0, s.color(colour)) {
            return;
        }
    }
    let _ = cr.save();
    cr.translate(x, cy - 8.0);
    cr.scale(16.0 / 24.0, 16.0 / 24.0);
    let ink = s.color("colors.on_fill");
    let rounded = |cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64| {
        cr.new_sub_path();
        cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
        cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
        cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
        cr.arc(x + r, y + r, r, PI, 1.5 * PI);
        cr.close_path();
    };
    let mark_text = |cr: &Context, t: &str, size: f64, y: f64| {
        let layout = pangocairo::functions::create_layout(cr);
        let mut f = pango::FontDescription::from_string(&format!("{} {}px", s.text("ui.font"), size));
        f.set_weight(pango::Weight::Bold);
        layout.set_font_description(Some(&f));
        layout.set_text(t);
        let (w, h) = layout.pixel_size();
        rgb(cr, ink);
        cr.move_to(12.0 - w as f64 / 2.0, y - h as f64 / 2.0);
        pangocairo::functions::show_layout(cr, &layout);
    };
    if dir && open {
        rgb(cr, s.color("colors.icon_folder_back"));
        cr.move_to(2.0, 5.5);
        cr.line_to(9.0, 4.0);
        cr.line_to(11.0, 6.5);
        cr.line_to(20.5, 6.5);
        cr.line_to(20.5, 10.0);
        cr.line_to(6.5, 10.0);
        cr.line_to(3.0, 19.0);
        cr.line_to(2.0, 19.0);
        cr.close_path();
        let _ = cr.fill();
        rgb(cr, s.color("colors.icon_folder"));
        cr.move_to(6.5, 10.0);
        cr.line_to(23.0, 10.0);
        cr.line_to(19.5, 20.0);
        cr.line_to(3.0, 20.0);
        cr.close_path();
        let _ = cr.fill();
    } else if dir {
        rgb(cr, s.color("colors.icon_folder"));
        cr.move_to(2.0, 5.5);
        cr.line_to(9.0, 4.0);
        cr.line_to(11.0, 6.5);
        cr.line_to(22.0, 6.5);
        cr.line_to(22.0, 20.0);
        cr.line_to(2.0, 20.0);
        cr.close_path();
        let _ = cr.fill();
    } else {
        match ext.as_str() {
            "py" => {
                rgb(cr, s.color("colors.icon_py"));
                rounded(cr, 2.0, 2.0, 20.0, 20.0, 4.0);
                let _ = cr.fill();
                mark_text(cr, "py", 11.0, 12.0);
            }
            "ipynb" => {
                rgb(cr, s.color("colors.icon_ipynb"));
                rounded(cr, 4.0, 2.0, 16.0, 20.0, 2.0);
                let _ = cr.fill();
                rgb(cr, ink);
                cr.set_line_width(1.6);
                cr.move_to(8.5, 2.0);
                cr.line_to(8.5, 22.0);
                let _ = cr.stroke();
                for y in [8.5, 15.5] {
                    cr.arc(14.5, y, 1.7, 0.0, 2.0 * PI);
                    let _ = cr.fill();
                }
            }
            "csv" | "tsv" => {
                rgb(cr, s.color("colors.icon_csv"));
                rounded(cr, 2.0, 3.0, 20.0, 18.0, 2.0);
                let _ = cr.fill();
                rgb(cr, ink);
                cr.set_line_width(1.6);
                for (a, b, c, d) in [(2.0, 9.0, 22.0, 9.0), (2.0, 15.0, 22.0, 15.0), (9.0, 3.0, 9.0, 21.0)] {
                    cr.move_to(a, b);
                    cr.line_to(c, d);
                }
                let _ = cr.stroke();
            }
            "md" | "markdown" => {
                rgb(cr, s.color("colors.icon_md"));
                rounded(cr, 1.0, 5.0, 22.0, 14.0, 2.0);
                let _ = cr.fill();
                mark_text(cr, "M↓", 9.0, 12.0);
            }
            "lua" => {
                rgb(cr, s.color("colors.icon_lua"));
                cr.arc(11.0, 13.0, 8.0, 0.0, 2.0 * PI);
                let _ = cr.fill();
                cr.arc(20.5, 3.5, 2.2, 0.0, 2.0 * PI);
                let _ = cr.fill();
                rgb(cr, ink);
                cr.arc(14.0, 10.0, 2.4, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
            // Design 002 §14: a page with a folded corner and two lines, in red-text.
            "pdf" => {
                rgb(cr, s.color("colors.error"));
                cr.move_to(5.0, 2.0);
                cr.line_to(15.0, 2.0);
                cr.line_to(19.0, 6.0);
                cr.line_to(19.0, 22.0);
                cr.line_to(5.0, 22.0);
                cr.close_path();
                let _ = cr.fill();
                rgb(cr, ink);
                cr.set_line_width(1.6);
                cr.move_to(8.0, 13.0);
                cr.line_to(16.0, 13.0);
                cr.move_to(8.0, 17.0);
                cr.line_to(13.0, 17.0);
                let _ = cr.stroke();
            }
            _ => {
                rgb(cr, s.color("colors.icon_file"));
                cr.move_to(5.0, 2.0);
                cr.line_to(14.0, 2.0);
                cr.line_to(19.0, 7.0);
                cr.line_to(19.0, 22.0);
                cr.line_to(5.0, 22.0);
                cr.close_path();
                let _ = cr.fill();
            }
        }
    }
    let _ = cr.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own per test (they run in parallel).
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vvim-tree-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["data", "exports", ".git", ".cache"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for f in ["README.md", "b.py", "data/set.csv", ".env"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        dir
    }

    #[test]
    fn folders_first_git_hidden_and_guides() {
        let dir = scratch("guides");
        let mut t = Tree { show_hidden: true, ..Tree::default() };
        t.set_root(&dir);
        let names: Vec<String> = t.rows.iter().skip(1).map(|r| r.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(t.rows[0].kind, Kind::Root);
        assert_eq!(names, [".cache", "data", "exports", ".env", "b.py", "README.md"]);
        t.toggle(2);
        assert_eq!(t.rows[3].path, dir.join("data/set.csv"));
        assert_eq!(Tree::guides(&t.rows[3]), "│ └ ");
        assert_eq!(Tree::guides(t.rows.last().unwrap()), "└ ");
        t.collapse();
        assert_eq!(t.selected, 2, "h on a file goes to its folder");
        t.collapse();
        assert_eq!(t.rows.len(), 7, "h on an open folder closes it");
        t.collapse();
        assert_eq!(t.selected, 0, "h on a top entry goes to its root");
        t.collapse();
        assert_eq!(t.rows.len(), 1, "h on a root folds it");
        t.toggle(0);
        t.show_hidden = false;
        t.rebuild();
        assert_eq!(t.rows.len(), 5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_lone_folder_has_no_row_when_flat() {
        let dir = scratch("flat");
        let mut t = Tree { flat: true, ..Tree::default() };
        t.set_root(&dir);
        assert!(t.rows.iter().all(|r| r.kind == Kind::Entry) && !t.rows.is_empty());
        t.extra.push(dir.join("data"));
        t.rebuild();
        assert_eq!(t.rows[0].kind, Kind::Root, "two folders keep their rows");
    }

    #[test]
    fn several_roots_then_items() {
        let dir = scratch("roots");
        let mut t = Tree::default();
        t.set_root(&dir.join("data"));
        t.extra = vec![dir.join("exports")];
        t.set_items(vec![Item { label: "settings".into(), icon: "settings", path: None, minimized: false }]);
        let kinds: Vec<Kind> = t.rows.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, [Kind::Root, Kind::Entry, Kind::Root, Kind::Item(0)]);
        assert_eq!(t.root_of(&dir.join("data/set.csv")), Some(&dir.join("data")));
        assert_eq!(t.root_of(&dir.join("b.py")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn git_marks_parse() {
        let out = b" M src/a.rs\0A  new.py\0?? notes/\0R  b.rs\0old.rs\0";
        let m = parse_git_status(Path::new("/r"), out);
        assert_eq!(m[Path::new("/r/src/a.rs")], 'M');
        assert_eq!(m[Path::new("/r/new.py")], 'A');
        assert_eq!(m[Path::new("/r/notes")], '?');
        assert_eq!(m[Path::new("/r/b.rs")], 'M');
        assert!(!m.contains_key(Path::new("/r/old.rs")));
    }

    #[test]
    fn scrolling_keeps_the_selection_in_sight() {
        let mut t = Tree { rows: (0..30).map(|i| Row { path: PathBuf::from(i.to_string()), dir: false, open: false, lasts: vec![false], kind: Kind::Entry }).collect(), ..Tree::default() };
        t.selected = 25;
        t.scroll_to_selected(10);
        assert_eq!(t.top, 16);
        t.move_by(-100);
        t.scroll_to_selected(10);
        assert_eq!((t.selected, t.top), (0, 0));
    }
}
