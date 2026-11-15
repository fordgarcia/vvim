// SPDX-License-Identifier: GPL-3.0-or-later
//! VVIM: Neovim (`nvim --embed`) in a tiling window. Neovim edits; VVIM lays its windows
//! out as tiles (`vvim_core::layout`), draws them (design 004) and owns the Alt keys.
//! Arguments go to Neovim unchanged (`vvim file.py`, `vvim --clean`).

mod blocklist;
mod audio;
mod browser;
mod chrome;
mod debug;
mod keys;
mod pdf;
mod popup;
mod pytest;
mod testing;
mod render;
mod rice;
mod rpc;
mod vscode;
mod screen;
mod settings;
mod themes;
mod tree;

use gtk4::prelude::*;
use gtk4::{gdk, gio, glib, pango};
use render::Painter;
use rmpv::Value;
use rpc::{Incoming, Rpc};
use screen::{Change, Screen};
use settings::{Settings, Val};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vvim_core::layout::{Layout, LayoutKind};
use vvim_core::tiles::{Axis, Direction, Rect, TileId};

const RUNTIME: &str = include_str!("../runtime/vvim.lua");
const DISTRO: &str = include_str!("../runtime/distro.lua");
const THEME: &str = include_str!("../runtime/theme.lua");
const NOTEBOOK: &str = include_str!("../runtime/notebook.lua");
const BRIDGE: &str = include_str!("../runtime/bridge.py");
/// The init.lua written on first start, like NvChad's starter.
const INIT_TEMPLATE: &str = "-- VVIM's Neovim config (NVIM_APPNAME=vvim): yours to edit. VVIM's settings are in\n-- vvim.lua next to this file; add plugins as lazy.nvim specs in lua/plugins/*.lua.\nrequire(\"vvim.distro\").setup()\n";

/// What the Lua side reports about one tile's window.
#[derive(Default, Clone)]
struct WinInfo {
    name: String,
    modified: bool,
    filetype: String,
    buftype: String,
    /// An unnamed, untouched buffer: the tile shows the welcome.
    empty: bool,
    branch: Option<String>,
    git: Option<(u64, u64, u64)>,
    errors: u64,
    warnings: u64,
    lsp: String,
    /// A notebook's kernel, its state, cell n of m, and whether CELL mode is on.
    nb: Option<Notebook>,
}

#[derive(Debug, Clone, Default)]
struct Notebook {
    kernel: String,
    state: String,
    cell: u64,
    cells: u64,
    cell_mode: bool,
}

/// A plot in a notebook window, as `notebook.lua` reports it: its first row in the
/// window (may be negative while scrolling off the top) and the rows kept for it.
struct Plot {
    row: f64,
    rows: f64,
    path: String,
}

/// Before the first report: nothing known about the window.
static NO_WIN: WinInfo = WinInfo { name: String::new(), modified: false, filetype: String::new(), buftype: String::new(), empty: false, branch: None, git: None, errors: 0, warnings: 0, lsp: String::new(), nb: None };

/// One workspace = one Neovim tabpage, with its own tile layout.
struct Workspace {
    /// Tabpage handle number; 0 until the first report names the start-up tabpage.
    tab: i64,
    layout: Layout,
    tiles: HashMap<TileId, u64>,
}

struct App {
    rpc: Rpc,
    screen: Screen,
    settings: Settings,
    painter: Painter,
    workspaces: Vec<Workspace>,
    current: usize,
    /// Window grid → its workspace's tabpage and tile.
    grid_tile: HashMap<u64, (i64, TileId)>,
    /// Window number → how its split was made and its tabpage (the Lua side says, before
    /// its `win_pos`).
    splits: HashMap<i64, (Axis, i64)>,
    /// Workspace names by tabpage, in Neovim's order.
    tab_names: Vec<(i64, String)>,
    /// Window number → what its buffer is.
    wins: HashMap<i64, WinInfo>,
    cwd: String,
    /// The welcome's quote last drawn, so the blink timer redraws when it changes.
    quote: Option<(&'static str, &'static str)>,
    /// The current workspace was made new and has no folder yet.
    nofolder: bool,
    /// A first start: the setup popup opens once the config is read.
    setup: bool,
    /// Size last asked of each window grid, so relayouts only send changes.
    asked: HashMap<u64, (usize, usize)>,
    window: gtk4::ApplicationWindow,
    area: gtk4::DrawingArea,
    visualizer: std::rc::Rc<audio::Visualizer>,
    size: (f64, f64),
    attached: bool,
    /// Neovim's `cmdheight` and `laststatus`: which bottom rows of grid 1 are what.
    rows: (u64, u64),
    /// lazy.nvim's plugins as settings rows (reported once by `distro.lua`).
    plugins: Vec<&'static settings::Def>,
    /// Notebook plots per window (`win` → text column offset, plots), and loaded PNGs.
    plots: HashMap<i64, (f64, Vec<Plot>)>,
    /// PDF windows' pages (`pdf.rs`).
    pdfs: pdf::Pdfs,
    pngs: HashMap<String, Option<gtk4::cairo::ImageSurface>>,
    /// The cell size last told to Neovim (`g:vvim_cell`, for the notebook's plot rows).
    cell_sent: (f64, f64),
    debug: debug::Debug,
    /// The last pytest run (Alt+Shift+R) and its generation counter.
    tests: Option<testing::Tests>,
    test_generation: u64,
    /// The launch config Alt+L picked, by workspace (tabpage).
    launch_pick: HashMap<i64, String>,
    /// The config names the Alt+L menu lists, in its order.
    launch_shown: Vec<String>,
    /// The notebook (its buffer) and kernel names the kernel menu lists, in its order.
    kernel_shown: Option<(Value, Vec<String>)>,
    /// The environment menu's project and the Pythons it lists, in order.
    python_shown: Option<(PathBuf, Vec<PathBuf>)>,
    /// The statusline's Python label for a file, so drawing never walks the disk.
    python_label: std::cell::RefCell<Option<(String, String)>>,
    /// The glide timer runs (`keep_gliding`).
    gliding: bool,
    /// `editor.relative_numbers` as last pushed to Neovim.
    rel_sent: Option<bool>,
    /// The last `editor.vim_keys` sent to Neovim, negated (`vvim.modeless`).
    modeless_sent: Option<bool>,
    /// The last gutter / bold / italic styles sent to Neovim (`vvim.styles`).
    styles_sent: Option<[bool; 3]>,
    /// A VVIM message (config errors, failed commands) shown on the message line.
    notice: Option<String>,
    /// Clickable parts of the chrome, from the last draw.
    hits: Vec<(Rect, chrome::Hit)>,
    cursor_on: bool,
    last_input: Instant,
    pointer: (f64, f64),
    /// The mouse button held on a grid, for drags and the release.
    held: Option<(&'static str, u64)>,
    tile_drag: Option<TileDrag>,
    /// The keys just pressed (`keystrokes.show`) and when the last came.
    strokes: Vec<String>,
    stroke_at: Instant,
    /// The statusline's empty middle as last drawn: the command line's place when it is there.
    cmd_slot: std::cell::Cell<Option<Rect>>,
    /// The workspace (tabpage) browser mode belongs to; other workspaces show their tiles.
    browser_tab: Option<i64>,
    /// Pointer shape last set (a resize arrow over a gap), so motion only changes it once.
    pointer_shape: Option<&'static str>,
    state_file: PathBuf,
    vvim_lua: PathBuf,
    _omarchy_watch: Option<gio::FileMonitor>,
    /// `window.opaque` as last told to the compositor.
    opaque_told: Option<bool>,
    tree: tree::Tree,
    browser: browser::Browser,
    /// `None` until settings arrive (then `tree.open`); toggled by Alt+B.
    tree_open: Option<bool>,
    /// Keys go to the tree, not Neovim.
    tree_focus: bool,
    /// When the tree last re-read the disk and git.
    tree_scanned: Instant,
    popup: Option<popup::Popup>,
    popup_hits: Vec<(Rect, PopupHit)>,
    /// The running program, for Ctrl+C; one run at a time.
    run_child: std::sync::Arc<std::sync::Mutex<Option<std::process::Child>>>,
    run_id: u64,
    /// The last run, kept while its popup is closed.
    last_run: Option<popup::Run>,
}

/// A mouse drag on the tiles themselves (design 004 §8).
#[derive(Clone, Copy)]
enum TileDrag {
    /// The gap after `tile`: its right edge (`vertical`) or its bottom edge.
    Border { tile: TileId, vertical: bool },
    /// Alt+drag: the tile goes where it is dropped.
    Move { tile: TileId },
    /// The file tree's right edge: its width.
    Tree,
}

/// A click target inside a popup.
#[derive(Clone, Copy)]
enum PopupHit {
    FileRow(usize),
    Setting(popup::SettingsHit),
    Run(popup::RunButton),
    Item(usize),
}

/// What a run's threads report.
enum RunEvent {
    Line(String, bool),
    Exit(i32),
    Failed(String),
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    /// Where the browser's pages go (the tiles' area), read while GTK lays the overlay out.
    static WEB_RECT: std::cell::Cell<(i32, i32, i32, i32)> = const { std::cell::Cell::new((0, 0, 1, 1)) };
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with_borrow_mut(|a| a.as_mut().map(f))
}

fn layout_kind(name: &str) -> LayoutKind {
    match name {
        "niri" => LayoutKind::Columns,
        "hyprland" => LayoutKind::Dwindle,
        "vertical" => LayoutKind::Stack,
        _ => LayoutKind::Grid,
    }
}

fn direction(name: &str) -> Option<Direction> {
    match name {
        "left" => Some(Direction::Left),
        "right" => Some(Direction::Right),
        "up" => Some(Direction::Up),
        "down" => Some(Direction::Down),
        _ => None,
    }
}

fn error_text(e: &Value) -> String {
    let text = e.as_array().and_then(|a| a.get(1)).and_then(Value::as_str).map_or_else(|| e.to_string(), str::to_string);
    // Lua wraps Vim's error: `Lua: [string "<nvim>"]:1: Vim:E472: Command failed` and a traceback.
    let line = text.lines().next().unwrap_or("");
    line.find("Vim:").map_or(line, |i| &line[i + 4..]).to_string()
}

/// A notebook image (plots are PNG; Markdown cells may show JPEG, GIF…) as a cairo surface.
fn image_surface(path: &Path) -> Option<gtk4::cairo::ImageSurface> {
    if let Some(png) = std::fs::File::open(path).ok().and_then(|mut f| gtk4::cairo::ImageSurface::create_from_png(&mut f).ok()) {
        return Some(png);
    }
    let pixbuf = gtk4::gdk_pixbuf::Pixbuf::from_file(path).ok()?;
    let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, pixbuf.width(), pixbuf.height()).ok()?;
    let cr = gtk4::cairo::Context::new(&surface).ok()?;
    cr.set_source_pixbuf(&pixbuf, 0.0, 0.0);
    cr.paint().ok()?;
    drop(cr);
    Some(surface)
}

fn field<'a>(map: &'a Value, key: &str) -> Option<&'a Value> {
    map.as_map()?.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v)
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
}

fn font(s: &Settings) -> pango::FontDescription {
    pango::FontDescription::from_string(&format!("{} {}px", s.text("code.font"), s.num("code.size")))
}

/// The display's real scale (`scale_factor` rounds 1.25 up to 2); whole until it is shown.
fn scale(area: &gtk4::DrawingArea) -> f64 {
    area.native().and_then(|n| n.surface()).map_or(area.scale_factor() as f64, |s| s.scale())
}

impl App {
    fn gap(&self) -> f64 {
        self.settings.num("tiles.gap")
    }

    fn message_h(&self) -> f64 {
        if self.settings.flag("message_line") && !self.zen() && !self.message_in_bar() { self.painter.cell.1 } else { 0.0 }
    }

    /// Neovim's message line drawn in the middle of VVIM's statusline (one bottom bar).
    fn message_in_bar(&self) -> bool {
        self.settings.flag("statusline.commandline") && self.statusline() == "vvim"
    }

    /// Where `grid` goes so its last row (the command line) sits in the statusline's middle,
    /// moved left so the cursor stays in view while a long command is typed. Grid 1 and a
    /// one-row message grid move there; a taller message grid (long messages) stays above it.
    fn bar_origin(&self, grid: u64) -> Option<(f64, f64)> {
        let slot = self.cmd_slot.get().filter(|_| self.message_in_bar())?;
        let outer = self.screen.grids.get(&1)?.h;
        // The row of `grid` on the command line: grid 1's last; the message grid's first, when it starts there.
        let row = match self.screen.msg {
            _ if grid == 1 => outer.saturating_sub(1),
            Some((msg, at)) if msg == grid && at + 1 >= outer => 0,
            _ => return None,
        };
        let (cw, ch) = self.painter.cell;
        let (at, _, col) = self.screen.cursor;
        let shift = if at == grid { ((col as f64 + 2.0) * cw - slot.w).max(0.0) } else { 0.0 };
        Some((slot.x - shift, slot.y + (slot.h - ch) / 2.0 - row as f64 * ch))
    }

    /// Zen mode hides the bars, name tags and tree.
    fn zen(&self) -> bool {
        self.settings.flag("zen")
    }

    fn statusline(&self) -> &str {
        if self.zen() { "off" } else { self.settings.text("statusline.source") }
    }

    fn status_h(&self) -> f64 {
        match self.statusline() {
            "vvim" => self.settings.num("statusline.height") + self.wave_h(),
            "nvim" => self.painter.cell.1,
            _ => 0.0,
        }
    }

    /// The visualizer's room above VVIM's statusline, kept while it is on so the tiles
    /// don't resize each time sound starts or stops.
    fn wave_h(&self) -> f64 {
        let on = self.statusline() == "vvim" && self.settings.flag("statusline.visualizer");
        if on { self.settings.num("statusline.visualizer_height") } else { 0.0 }
    }

    fn top_h(&self) -> f64 {
        if self.topbar_shown() { self.settings.num("topbar.height") } else { 0.0 }
    }

    /// Browser mode always shows it (its search bar is there); leaving it, the setting rules again.
    fn topbar_shown(&self) -> bool {
        self.browser.on || self.settings.flag("topbar.show") && !self.zen()
    }

    /// The tree shows when open, unless this workspace has no folder yet.
    fn tree_shown(&self) -> bool {
        (if self.browser.on { self.browser.tabs_shown } else { self.tree_open.unwrap_or(false) && !self.nofolder }) && !self.zen()
    }

    /// Left of the tiles: the tree panel and its 1px line.
    fn tree_area(&self) -> Option<Rect> {
        let (_, h) = self.size;
        let top = self.top_h();
        self.tree_shown().then(|| Rect { x: 0.0, y: top, w: self.settings.num("tree.width").min(self.size.0 / 2.0), h: (h - top - self.status_h() - self.message_h()).max(0.0) })
    }

    fn tiles_area(&self) -> Rect {
        let (w, h) = self.size;
        let top = self.top_h();
        let left = self.tree_area().map_or(0.0, |r| r.w + 1.0);
        let right = self.debug_area().map_or(0.0, |r| r.w);
        Rect { x: left, y: top, w: (w - left - right).max(0.0), h: (h - top - self.status_h() - self.message_h()).max(0.0) }
    }

    fn ws(&self) -> &Workspace {
        &self.workspaces[self.current]
    }

    /// The workspace for tabpage `tab`, made when new.
    fn workspace(&mut self, tab: i64) -> usize {
        if let Some(i) = self.workspaces.iter().position(|w| w.tab == tab) {
            return i;
        }
        let mut layout = Layout::new(layout_kind(self.settings.text("layout")), 0.5);
        layout.set_peek(self.settings.num("tiles.peek"), self.tiles_area(), self.gap());
        self.workspaces.push(Workspace { tab, layout, tiles: HashMap::new() });
        self.workspaces.len() - 1
    }

    fn switch_to(&mut self, i: usize) {
        if i != self.current && i < self.workspaces.len() {
            self.current = i;
            // The tree's keyboard focus belongs to the workspace it was given in.
            self.tree_focus = false;
            self.relayout();
        }
    }

    /// Grid 1 (Neovim's outer grid) spans the window, bottom-aligned: its last row is the
    /// message line, the one above Neovim's own statusline.
    fn outer(&self) -> (usize, usize) {
        let (cw, ch) = self.painter.cell;
        (((self.size.0 / cw) as usize).max(10), ((self.size.1 / ch) as usize).max(3))
    }

    /// Bottom-aligned by the rows Neovim really gave grid 1, so its last row is the
    /// message line whatever size was last asked.
    fn outer_top(&self) -> f64 {
        let rows = self.screen.grids.get(&1).map_or(self.outer().1, |g| g.h);
        self.size.1 - rows as f64 * self.painter.cell.1
    }

    /// The current workspace's tiles: grid and rect.
    fn rects(&self) -> Vec<(u64, Rect)> {
        let ws = self.ws();
        ws.layout.layout(self.tiles_area(), self.gap(), ws.layout.scroll()).into_iter().filter_map(|(id, r)| Some((*ws.tiles.get(&id)?, r))).collect()
    }

    fn focused_grid(&self) -> Option<u64> {
        let ws = self.ws();
        ws.layout.focused().and_then(|t| ws.tiles.get(&t)).copied()
    }

    fn win_info(&self, grid: u64) -> Option<&WinInfo> {
        self.wins.get(&screen::handle_number(self.screen.wins.get(&grid)?)?)
    }

    /// Height of the tiles' title bars (vertical layout); 0 without them.
    fn title_h(&self) -> f64 {
        let on = self.ws().layout.kind() == LayoutKind::Stack && self.settings.flag("tiles.title_bar") && !self.zen();
        if on { (self.settings.ui_px("tiles.name_tag_size") * 2.6).round() } else { 0.0 }
    }

    /// Room above a tile's text: the title bar and the top padding.
    fn pad_top(&self) -> f64 {
        self.title_h() + self.settings.num("tiles.padding_top")
    }

    /// Lays tiles out and asks each window grid to take its tile's size in cells.
    fn relayout(&mut self) {
        // Browser mode shows only on its own workspace; its tabs stay as they are elsewhere.
        let here = self.browser_tab.is_some() && self.browser_tab == self.workspaces.get(self.current).map(|w| w.tab);
        if here != self.browser.on {
            if here {
                self.browser.show(&self.settings);
            } else {
                self.browser.hide();
                self.area.grab_focus();
            }
        }
        let (area, gap) = (self.tiles_area(), self.gap());
        let current = self.current;
        self.workspaces[current].layout.fit(area, gap);
        let (cw, ch) = self.painter.cell;
        if self.cell_sent != (cw, ch) {
            self.cell_sent = (cw, ch);
            self.rpc.call("nvim_set_var", vec!["vvim_cell".into(), Value::Array(vec![cw.into(), ch.into()])]);
        }
        let pad = self.pad_top();
        for (grid, r) in self.rects() {
            let side = self.side_padding(grid);
            let want = ((((r.w - 2.0 * side) / cw).floor() as usize).max(1), (((r.h - pad) / ch).floor() as usize).max(1));
            if self.asked.get(&grid) != Some(&want) {
                self.asked.insert(grid, want);
                self.rpc.call("nvim_ui_try_resize_grid", vec![grid.into(), (want.0 as u64).into(), (want.1 as u64).into()]);
            }
        }
        self.area.queue_draw();
    }

    fn resize_outer(&mut self) {
        if self.attached {
            let (cols, rows) = self.outer();
            self.rpc.call("nvim_ui_try_resize", vec![(cols as u64).into(), (rows as u64).into()]);
        }
    }

    fn attach(&mut self) {
        if self.attached {
            return;
        }
        self.attached = true;
        let (cols, rows) = self.outer();
        let opts = Value::Map(vec![("rgb".into(), true.into()), ("ext_linegrid".into(), true.into()), ("ext_multigrid".into(), true.into())]);
        self.rpc.call("nvim_ui_attach", vec![(cols as u64).into(), (rows as u64).into(), opts]);
    }

    /// What the Lua side read: settings, binds and Lua errors.
    fn apply_read(&mut self, read: &Value) {
        let (settings, mut errors) = Settings::load(read);
        for e in field(read, "errors").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            errors.push(e.as_str().map_or_else(|| e.to_string(), str::to_string));
        }
        self.notice = (!errors.is_empty()).then(|| errors.join(" · "));
        self.apply_settings(settings);
    }

    fn apply_settings(&mut self, mut new: Settings) {
        self.browser.apply(&new);
        if !new.flag("plugins.browser") {
            self.browser.hide();
            self.browser.unload();
            self.set_browser_tab(None);
        }
        let themes_dir = self.vvim_lua.with_file_name("themes");
        let roles = themes::load(new.text("theme"), &themes_dir).unwrap_or_else(|e| {
            self.notice = Some(e);
            themes::load("bbs", &themes_dir).expect("bbs is built in")
        });
        new.apply_theme(&themes::chrome_colours(&roles));
        let lua_roles = Value::Map(roles.iter().map(|(k, v)| ((*k).into(), format!("#{v:06x}").into())).collect());
        let following = new.flag("theme.omarchy");
        // An Omarchy theme brings its own Neovim colour scheme for the code (its neovim.lua).
        let scheme = if following { Value::Nil } else { themes::omarchy_file(new.text("theme"), "neovim.lua").map_or(Value::Nil, |p| p.to_string_lossy().into_owned().into()) };
        self.rpc.call("nvim_exec_lua", vec!["require('vvim.theme').use(...)".into(), Value::Array(vec![lua_roles, scheme, following.into()])]);
        if self.tree_open.is_none() {
            self.tree_open = Some(new.flag("tree.open"));
        }
        if self.tree.show_hidden != new.flag("tree.show_hidden") {
            self.tree.show_hidden = new.flag("tree.show_hidden");
            self.tree.rebuild();
        }
        let opaque = new.flag("window.opaque");
        if self.opaque_told != Some(opaque) {
            self.opaque_told = Some(opaque);
            hyprland_opaque(opaque);
        }
        let font_keys = ["code.font", "code.size", "code.line_height"];
        let font_changed = font_keys.iter().any(|k| format!("{:?}", new.text_or_num(k)) != format!("{:?}", self.settings.text_or_num(k)));
        let kind = layout_kind(new.text("layout"));
        self.settings = new;
        let statusline = self.statusline().to_string();
        // Mirrored from the middle: each band shows twice.
        self.visualizer.set_bands((self.settings.num("statusline.visualizer_bars") as usize).div_ceil(2));
        self.visualizer.set_enabled(statusline == "vvim" && self.settings.flag("statusline.visualizer"));
        let message_line = (self.settings.flag("message_line") || self.message_in_bar()) && !self.zen();
        let omarchy = self.settings.flag("theme.omarchy").then(omarchy_colours).flatten();
        let (fg, bg) = omarchy.unwrap_or((self.settings.color("colors.fg"), self.settings.color("colors.bg")));
        self.screen.set_fallback(fg, bg);
        if font_changed {
            self.painter = Painter::new(&self.area.pango_context(), font(&self.settings), self.settings.num("code.line_height"), scale(&self.area));
            self.asked.clear();
            for g in self.screen.grids.values_mut() {
                g.dirty.fill(true);
            }
        }
        let (area, gap) = (self.tiles_area(), self.gap());
        let peek = self.settings.num("tiles.peek");
        for ws in &mut self.workspaces {
            ws.layout.set_kind(kind, area, gap);
            ws.layout.set_peek(peek, area, gap);
        }
        // VVIM's statusline already shows the mode and position, its top bar the tabpages.
        let own = if statusline == "nvim" { "laststatus=3 showmode ruler" } else { "laststatus=0 noshowmode noruler" };
        let tabline = if self.settings.flag("topbar.show") || self.zen() { 0 } else { 1 };
        self.rpc.command(&format!("set {own} cmdheight={} showtabline={tabline} shortmess+=I fillchars+=eob:\\ ", u8::from(message_line)));
        // Only a change (or turning it on at start) touches the windows, so a config's own
        // relativenumber stays.
        let rel = self.settings.flag("editor.relative_numbers");
        if self.rel_sent.map_or(rel, |sent| sent != rel) {
            self.lua(
                "local rel = ... vim.go.relativenumber = rel \
                 for _, w in ipairs(vim.api.nvim_list_wins()) do \
                   if vim.api.nvim_win_get_config(w).relative == '' and vim.wo[w].number then vim.wo[w].relativenumber = rel end end",
                vec![rel.into()],
            );
        }
        self.rel_sent = Some(rel);
        let modeless = !self.settings.flag("editor.vim_keys");
        if self.modeless_sent.map_or(modeless, |sent| sent != modeless) {
            self.lua("local ok, v = pcall(require, 'vvim') if ok then v.modeless(...) end", vec![modeless.into()]);
        }
        self.modeless_sent = Some(modeless);
        let styles = [self.settings.flag("editor.gutter_match"), self.settings.flag("code.bold"), self.settings.flag("code.italic")];
        if self.styles_sent != Some(styles) {
            let table = Value::Map(["gutter", "bold", "italic"].iter().zip(styles).map(|(k, v)| ((*k).into(), v.into())).collect());
            self.lua("local ok, v = pcall(require, 'vvim') if ok then v.styles(...) end", vec![table]);
            self.styles_sent = Some(styles);
        }
        if font_changed {
            self.resize_outer();
        }
        self.relayout();
    }

    fn redraw(&mut self, events: &[Value]) {
        let mut relayout = false;
        for change in self.screen.apply(events) {
            let (area, gap) = (self.tiles_area(), self.gap());
            match change {
                Change::Window(grid, _, number) => {
                    let current_tab = self.ws().tab;
                    let (axis, tab) = self.splits.remove(&number).map_or((None, current_tab), |(a, t)| (Some(a), t));
                    let i = self.workspace(tab);
                    let ws = &mut self.workspaces[i];
                    ws.layout.pending_axis = axis;
                    let id = ws.layout.add(area, gap);
                    ws.tiles.insert(id, grid);
                    self.grid_tile.insert(grid, (tab, id));
                    relayout = true;
                }
                Change::Gone(grid) => {
                    if let Some((tab, id)) = self.grid_tile.remove(&grid)
                        && let Some(ws) = self.workspaces.iter_mut().find(|w| w.tab == tab)
                    {
                        ws.tiles.remove(&id);
                        ws.layout.close(id, area, gap);
                        self.asked.remove(&grid);
                        relayout = true;
                    }
                }
                Change::Hidden(_) => {}
                Change::Shown(grid) | Change::Cursor(grid) => {
                    if let Some(&(tab, id)) = self.grid_tile.get(&grid)
                        && let Some(i) = self.workspaces.iter().position(|w| w.tab == tab)
                    {
                        if self.workspaces[i].layout.focused() != Some(id) {
                            self.workspaces[i].layout.focus(id, area, gap);
                        }
                        self.current = i;
                        relayout = true;
                    }
                }
                Change::Flush => {
                    let animations = gtk4::Settings::default().is_none_or(|s| s.is_gtk_enable_animations());
                    self.painter.glide_ms = if animations { self.settings.num("motion.smooth_scroll") } else { 0.0 };
                    self.repaint();
                    self.area.queue_draw();
                    self.keep_gliding();
                }
            }
        }
        if relayout {
            self.relayout();
        }
    }

    /// The Lua side's `state` report: tabpages and the current one's windows.
    fn state(&mut self, s: &Value) {
        let num = |v: Option<&Value>| v.and_then(screen::handle_number).unwrap_or(0);
        let tab = num(field(s, "tab"));
        self.tab_names = field(s, "tabs").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().map(|t| (num(field(t, "tab")), field(t, "name").and_then(Value::as_str).unwrap_or("").to_string())).collect();
        // The start-up tabpage's workspace was made before its handle was known.
        if !self.workspaces.iter().any(|w| w.tab == tab)
            && let Some(ws) = self.workspaces.iter_mut().find(|w| w.tab == 0)
        {
            ws.tab = tab;
            for (t, _) in self.grid_tile.values_mut() {
                if *t == 0 {
                    *t = tab;
                }
            }
        }
        let live: Vec<i64> = self.tab_names.iter().map(|t| t.0).collect();
        if !live.is_empty() {
            let current_tab = self.workspaces.get(self.current).map(|w| w.tab);
            self.workspaces.retain(|w| live.contains(&w.tab));
            self.grid_tile.retain(|_, (t, _)| live.contains(t));
            if self.workspaces.is_empty() {
                self.workspace(tab);
            }
            self.current = self.workspaces.iter().position(|w| Some(w.tab) == current_tab).unwrap_or(0);
        }
        let i = self.workspace(tab);
        self.switch_to(i);
        let text = |v: &Value, k: &str| field(v, k).and_then(Value::as_str).unwrap_or("").to_string();
        let n = |v: &Value, k: &str| field(v, k).and_then(Value::as_u64).unwrap_or(0);
        self.wins.clear();
        for w in field(s, "wins").and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            let flag = |k: &str| field(w, k).and_then(Value::as_bool).unwrap_or(false);
            let branch = field(w, "branch").and_then(Value::as_str).map(str::to_string);
            let git = branch.as_ref().map(|_| (n(w, "added"), n(w, "changed"), n(w, "removed")));
            self.wins.insert(
                num(field(w, "win")),
                WinInfo { name: text(w, "name"), modified: flag("modified"), filetype: text(w, "filetype"), buftype: text(w, "buftype"), empty: flag("empty"), branch, git, errors: n(w, "errors"), warnings: n(w, "warnings"), lsp: text(w, "lsp"), nb: field(w, "nb").filter(|v| v.is_map()).map(|v| Notebook { kernel: text(v, "kernel"), state: text(v, "state"), cell: n(v, "cell"), cells: n(v, "cells"), cell_mode: field(v, "cell_mode").and_then(Value::as_bool).unwrap_or(false) }) },
            );
        }
        self.nofolder = field(s, "nofolder").and_then(Value::as_bool).unwrap_or(false);
        let cwd = text(s, "cwd");
        if cwd != self.cwd && !cwd.is_empty() {
            let file = self.state_file.with_file_name("recent");
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let text = popup::add_recent(&std::fs::read_to_string(&file).unwrap_or_default(), Path::new(&cwd), now);
            if let Err(e) = save_file(&file, text) {
                eprintln!("vvim: cannot save {}: {e}", file.display());
            }
        }
        self.cwd = cwd;
        if !self.cwd.is_empty() {
            let root = PathBuf::from(&self.cwd);
            if self.tree.root != root {
                self.tree.set_root(&root);
                self.refresh_tree(true);
            } else if self.tree_shown() && self.tree_scanned.elapsed() > Duration::from_secs(1) {
                // Files come and go as you save and run things.
                self.refresh_tree(false);
            }
        }
        self.area.queue_draw();
    }

    fn vvim(&mut self, kind: &str, data: &[Value]) {
        match kind {
            "config" => {
                if let Some(read) = data.first() {
                    self.apply_read(read);
                }
            }
            "focus" => {
                if let Some(d) = data.first().and_then(Value::as_str).and_then(direction) {
                    self.focus(d);
                }
            }
            "split" => {
                if let (Some(win), Some(how)) = (data.first().and_then(screen::handle_number), data.get(1).and_then(Value::as_str)) {
                    let tab = data.get(2).and_then(screen::handle_number).unwrap_or_else(|| self.ws().tab);
                    self.splits.insert(win, (if how == "col" { Axis::Column } else { Axis::Row }, tab));
                }
            }
            "refresh" => self.refresh_tree(true),
            "quit" => self.unsaved(true),
            "state" => {
                if let Some(s) = data.first() {
                    self.state(s);
                    // A window that became a terminal takes its side padding.
                    self.relayout();
                }
            }
            "transparent" => {
                self.screen.set_transparent(data.first().and_then(Value::as_bool).unwrap_or(false));
                self.repaint();
                self.area.queue_draw();
            }
            "plugins" => {
                let list = data.first().and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
                self.plugins = list.iter().filter_map(|p| Some(settings::plugin_def(field(p, "name")?.as_str()?, field(p, "ours").and_then(Value::as_bool) == Some(true)))).collect();
                // The first-start window can open before lazy.nvim reports.
                if let Some(popup::Popup::Settings(page)) = &mut self.popup
                    && !page.web
                {
                    page.plugins = self.plugins.clone();
                    self.area.queue_draw();
                }
            }
            "breakpoints" => {
                if let Some(path) = data.first().and_then(Value::as_str) {
                    let lines = data.get(1).and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().filter_map(|l| l.as_u64().map(|n| n as u32)).collect();
                    self.debug_breakpoints(path, lines);
                }
            }
            "pdf" => {
                let win = data.first().and_then(screen::handle_number).unwrap_or(0);
                if let Some(v) = data.get(1) {
                    let num = |k: &str| field(v, k).and_then(|n| n.as_f64().or_else(|| n.as_i64().map(|i| i as f64))).unwrap_or(0.0);
                    let text = |k: &str| field(v, k).and_then(Value::as_str).unwrap_or("").to_string();
                    let found = field(v, "found").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().filter_map(|t| t.as_str().map(String::from)).collect();
                    self.pdfs.views.insert(win, pdf::View { path: text("path"), page: num("page") as usize, frac: num("frac"), found });
                    self.area.queue_draw();
                }
            }
            "images" => {
                let win = data.first().and_then(screen::handle_number).unwrap_or(0);
                let textoff = data.get(1).and_then(Value::as_f64).or_else(|| data.get(1).and_then(Value::as_i64).map(|n| n as f64)).unwrap_or(0.0);
                let num = |v: &Value, k: &str| field(v, k).and_then(|n| n.as_i64().map(|i| i as f64).or_else(|| n.as_f64())).unwrap_or(0.0);
                let list: Vec<Plot> = data.get(2).and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().map(|p| Plot { row: num(p, "row"), rows: num(p, "rows"), path: field(p, "path").and_then(Value::as_str).unwrap_or("").to_string() }).collect();
                if list.is_empty() {
                    self.plots.remove(&win);
                } else {
                    self.plots.insert(win, (textoff, list));
                }
                let plots = &self.plots;
                self.pngs.retain(|path, _| plots.values().any(|(_, l)| l.iter().any(|p| &p.path == path)));
                self.area.queue_draw();
            }
            // A notebook's kernel needs a Python: the one VVIM runs files with (chosen for
            // the folder, the nearest virtualenv, python3), the first with Jupyter.
            "python" => {
                let (Some(buf), Some(file)) = (data.first().cloned(), data.get(1).and_then(Value::as_str)) else { return };
                let set = self.settings.text("notebook.python").to_string();
                let file = PathBuf::from(file);
                let stop = PathBuf::from(&self.cwd);
                std::thread::spawn(move || {
                    let python = if set.is_empty() {
                        let all = vvim_core::python::candidates(file.parent().unwrap_or(Path::new("/")), Some(&stop));
                        all.iter().find(|p| vvim_core::python::imports(p, "jupyter_client, ipykernel")).or(all.first()).cloned().unwrap_or_else(|| "python3".into())
                    } else {
                        PathBuf::from(set)
                    };
                    glib::idle_add_once(move || {
                        with(|a| a.lua("require('vvim.notebook').start(...)", vec![buf, python.display().to_string().into()]));
                    });
                });
            }
            // A notebook's kernel picker: `[name, display name, current]` per installed kernel.
            "kernels" => {
                let (Some(buf), Some(list)) = (data.first().cloned(), data.get(1).and_then(Value::as_array)) else { return };
                let kernels: Vec<(String, String, bool)> = list
                    .iter()
                    .filter_map(|k| {
                        let k = k.as_array()?;
                        Some((k.first()?.as_str()?.to_string(), k.get(1)?.as_str()?.to_string(), k.get(2).and_then(Value::as_bool) == Some(true)))
                    })
                    .collect();
                let items = kernels.iter().map(|(name, display, on)| (format!("{}{display} · {name}", if *on { "● " } else { "   " }), "kernel", false)).collect();
                self.kernel_shown = Some((buf, kernels.into_iter().map(|k| k.0).collect()));
                let r = self.tiles_area();
                self.popup = Some(popup::Popup::Menu(popup::Menu { items, at: (r.x + r.w / 2.0 - 200.0, r.y + 60.0), selected: 0, path: None }));
                self.area.queue_draw();
            }
            // A notebook's variables: `[name, type, size, value]` rows.
            "variables" => {
                let (Some(buf), Some(list)) = (data.first().and_then(Value::as_i64), data.get(1).and_then(Value::as_array)) else { return };
                let cell = |row: &[Value], k: usize| row.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                let rows = list.iter().filter_map(Value::as_array).map(|r| [cell(r, 0), cell(r, 1), cell(r, 2), cell(r, 3)]).collect();
                self.popup = Some(popup::Popup::Variables(popup::Variables::new(buf, rows)));
                self.area.queue_draw();
            }
            "rows" => {
                if let Some(r) = data.first() {
                    let n = |k: &str| field(r, k).and_then(Value::as_u64).unwrap_or(0);
                    self.rows = (n("cmdheight"), n("laststatus"));
                    self.area.queue_draw();
                }
            }
            _ => {}
        }
    }

    fn lua(&mut self, code: &str, args: Vec<Value>) {
        self.rpc.call("nvim_exec_lua", vec![code.into(), Value::Array(args)]);
    }

    fn focus(&mut self, d: Direction) {
        let (area, gap) = (self.tiles_area(), self.gap());
        let current = self.current;
        self.workspaces[current].layout.focus_direction(d, area, gap);
        if let Some(handle) = self.focused_grid().and_then(|g| self.screen.wins.get(&g)).cloned() {
            self.rpc.call("nvim_set_current_win", vec![handle]);
        }
        self.relayout();
    }

    fn action(&mut self, action: &str) {
        if self.debug_action(action) {
            return;
        }
        match action {
            "launch" => return self.pick_launch(),
            "test" => return self.test_start(),
            "next_failure" => return self.next_failure(),
            _ => {}
        }
        let (area, gap) = (self.tiles_area(), self.gap());
        let dir = |prefix: &str| action.strip_prefix(prefix).and_then(direction);
        match action {
            "terminal" => {
                let cmds: &[&str] = if self.on_welcome() { &["terminal", "startinsert"] } else { &["vsplit", "terminal", "startinsert"] };
                for cmd in cmds {
                    self.rpc.command(cmd);
                }
            }
            "split" | "vsplit" => self.rpc.command(action),
            "close" => self.rpc.call(
                "nvim_exec_lua",
                vec![
                    "local tiles = vim.tbl_filter(function(w) return vim.api.nvim_win_get_config(w).relative == '' end, vim.api.nvim_tabpage_list_wins(0))
                     if #tiles > 1 then vim.cmd.close() elseif vim.bo.buftype == 'terminal' then vim.cmd.enew() elseif #vim.api.nvim_list_tabpages() > 1 then vim.cmd('confirm quit')
                     elseif vim.api.nvim_buf_get_name(0) ~= '' or vim.bo.modified or vim.bo.buftype ~= '' or vim.api.nvim_buf_line_count(0) > 1 then vim.cmd.enew() end"
                        .into(),
                    Value::Array(vec![]),
                ],
            ),
            "code_bigger" | "code_smaller" if self.focused_win().is_some_and(|w| self.pdfs.zoom(w, if action == "code_bigger" { 1.25 } else { 0.8 })) => self.area.queue_draw(),
            "code_bigger" | "code_smaller" => {
                let mut s = self.settings.clone();
                let step = if action == "code_bigger" { 1.0 } else { -1.0 };
                if s.set_num("code.size", s.num("code.size") + step) {
                    self.apply_settings(s);
                } else if s.locked.contains("code.size") {
                    self.notice = Some("code.size is set in vvim.lua, locked here".into());
                    self.area.queue_draw();
                }
            }
            "new_workspace" => {
                self.lua("vim.cmd('$tabnew') vim.t.vvim_nofolder = true", vec![]);
                self.ask_folder(self.tab_names.len() + 1);
            }
            "toggle_omarchy" => {
                let on = !self.settings.flag("theme.omarchy");
                let mut s = self.settings.clone();
                match s.set_state("theme.omarchy", Val::Bool(on)) {
                    Some(text) => {
                        if let Err(e) = save_file(&self.state_file, text) {
                            self.notice = Some(format!("vvim: cannot save {}: {e}", self.state_file.display()));
                        }
                        self.rpc.call("nvim_exec_lua", vec![format!("local ok, d = pcall(require, 'vvim.distro') if ok then d.follow_omarchy({on}) end").into(), Value::Array(vec![])]);
                        self.apply_settings(s);
                    }
                    None => self.notice = Some("theme.omarchy is set in vvim.lua, locked here".into()),
                }
                self.area.queue_draw();
            }
            "files" => {
                let root = if self.cwd.is_empty() { std::env::current_dir().unwrap_or_default() } else { PathBuf::from(&self.cwd) };
                // Another folder's marks come from a thread: git status takes seconds in big repos.
                let git = if self.tree.root == root { self.tree.git.clone() } else { HashMap::new() };
                if self.tree.root != root {
                    let root = root.clone();
                    std::thread::spawn(move || {
                        let marks = tree::git_status(&root);
                        glib::idle_add_once(move || {
                            with(|a| {
                                if let Some(popup::Popup::Files(f)) = &mut a.popup
                                    && f.root == root
                                {
                                    f.git = marks;
                                    a.area.queue_draw();
                                }
                            });
                        });
                    });
                }
                self.popup = Some(popup::Popup::Files(popup::Files::new(&root, git)));
                self.area.queue_draw();
            }
            "folder" => {
                let now = if self.cwd.is_empty() { std::env::current_dir().unwrap_or_default() } else { PathBuf::from(&self.cwd) };
                let recent = popup::read_recent(&std::fs::read_to_string(self.state_file.with_file_name("recent")).unwrap_or_default());
                let (number, name) = self.workspace_label();
                let now = (!self.nofolder).then_some(now);
                self.popup = Some(popup::Popup::Folder(popup::Folder::new(now.as_deref(), format!("{number} {name}"), recent)));
                self.area.queue_draw();
            }
            "open_file" => {
                self.action("files");
                if let Some(popup::Popup::Files(f)) = &mut self.popup {
                    f.enter = popup::OpenHow::SplitRight;
                }
            }
            "close_workspace" => self.lua("if #vim.api.nvim_list_tabpages() > 1 then vim.cmd('tabclose') else require('vvim').notify('quit') end", vec![]),
            "wrap" => self.rpc.command("setlocal wrap!"),
            "keystrokes" => {
                let on = !self.settings.flag("keystrokes.show");
                if !self.save_state("keystrokes.show", Val::Bool(on)) {
                    self.notice = Some("keystrokes.show is set in vvim.lua, locked here".into());
                }
                self.strokes.clear();
                self.area.queue_draw();
            }
            "zen" => {
                let on = !self.settings.flag("zen");
                if self.save_state("zen", Val::Bool(on)) {
                    self.apply_settings(self.settings.clone());
                } else {
                    self.notice = Some("zen is set in vvim.lua, locked here".into());
                }
            }
            // Browser mode: the page's selection, or the search bar while it is typed in.
            "copy" if self.browser.on => match &self.browser.address {
                Some(text) => {
                    WidgetExt::display(&self.window).clipboard().set_text(text);
                    self.notice = Some("copied the address".into());
                }
                None => self.browser.edit("Copy"),
            },
            "paste" if self.browser.on && self.browser.address.is_some() => WidgetExt::display(&self.window).clipboard().read_text_async(None::<&gio::Cancellable>, |r| {
                if let Ok(Some(text)) = r {
                    with(|a| {
                        let caret = a.browser.address_caret;
                        if let Some(address) = &mut a.browser.address {
                            let at = if address.is_char_boundary(caret) { caret } else { address.len() };
                            let line = text.lines().next().unwrap_or_default();
                            address.insert_str(at, line);
                            a.browser.address_caret = at + line.len();
                            a.browser.address_selected = false;
                        }
                        a.area.queue_draw();
                    });
                }
            }),
            "paste" if self.browser.on => self.browser.edit("Paste"),
            "copy" if let Some(text) = self.focused_win().and_then(|w| self.pdfs.selected_text(w)) => {
                WidgetExt::display(&self.window).clipboard().set_text(&text);
                self.notice = Some(format!("copied {} lines", text.lines().count().max(1)));
                self.area.queue_draw();
            }
            "copy" => {
                let lua = "local m = vim.fn.mode() if m ~= 'v' and m ~= 'V' and m ~= '\\22' then return vim.NIL end \
                    local text = table.concat(vim.fn.getregion(vim.fn.getpos('v'), vim.fn.getpos('.'), { type = m }), '\\n') \
                    vim.api.nvim_feedkeys(vim.keycode('<Esc>'), 'n', false) return text";
                self.rpc.request("nvim_exec_lua", vec![lua.into(), Value::Array(vec![])], Some(Box::new(|r| {
                    with(|a| {
                        a.notice = Some(match r.ok().as_ref().and_then(Value::as_str) {
                            Some(text) => {
                                WidgetExt::display(&a.window).clipboard().set_text(text);
                                format!("copied {} lines", text.lines().count().max(1))
                            }
                            None => "copy: select text first (v, V or a mouse drag)".into(),
                        });
                        a.area.queue_draw();
                    });
                })));
            }
            // nvim_paste does the right thing in every mode: insert, normal, terminal, command line.
            "paste" => WidgetExt::display(&self.window).clipboard().read_text_async(None::<&gio::Cancellable>, |r| match r {
                Ok(Some(text)) => {
                    with(|a| a.rpc.call("nvim_paste", vec![text.as_str().into(), true.into(), (-1).into()]));
                }
                _ => {
                    with(|a| {
                        a.notice = Some("paste: the clipboard has no text".into());
                        a.area.queue_draw();
                    });
                }
            }),
            "plugins" => self.lua("if vim.fn.exists(':Lazy') == 2 then vim.cmd('Lazy') else vim.notify('VVIM: no plugin manager (lazy.nvim) is loaded', vim.log.levels.WARN) end", vec![]),
            "hover" => self.lua("vim.lsp.buf.hover()", vec![]),
            "quit" => self.unsaved(true),
            "unsaved" => self.unsaved(false),
            "config_workspace" => {
                let dir = self.vvim_lua.parent().map(|d| d.display().to_string()).unwrap_or_default();
                self.lua("local d = ... vim.cmd('$tabnew') vim.cmd.tcd(vim.fn.fnameescape(d)) vim.cmd.edit(vim.fn.fnameescape(d .. '/vvim.lua'))", vec![dir.into()]);
            }
            "next_layout" => {
                let now = self.settings.text("layout");
                let i = settings::LAYOUTS.iter().position(|l| *l == now).unwrap_or(0);
                let next = settings::LAYOUTS[(i + 1) % settings::LAYOUTS.len()];
                self.save_state("layout", Val::Text(next.into()));
                self.notice = Some(format!("layout: {next}"));
                self.apply_settings(self.settings.clone());
            }
            "python" => self.python_menu(),
            "themes" => {
                let dir = self.vvim_lua.with_file_name("themes");
                let all = themes::all(&dir).into_iter().filter_map(|n| themes::load(&n, &dir).ok().map(|r| (n, themes::strip(&r)))).collect();
                self.popup = Some(popup::Popup::Themes(popup::Themes::new(all, self.settings.text("theme"))));
                self.area.queue_draw();
            }
            "keys" => {
                self.popup = Some(popup::Popup::Keys(popup::Keys::new(&self.settings)));
                self.area.queue_draw();
            }
            "run" => match self.popup.take() {
                // Alt+R on a finished run runs it again; while it runs, it shows it.
                Some(popup::Popup::Run(r)) if r.exit.is_none() => self.popup = Some(popup::Popup::Run(r)),
                Some(popup::Popup::Run(_)) => self.start_run(),
                other => {
                    self.popup = other;
                    match self.last_run.take() {
                        Some(r) if r.exit.is_none() => self.popup = Some(popup::Popup::Run(r)),
                        _ => self.start_run(),
                    }
                }
            },
            "toggle_tree" if self.browser.on => {
                // Browser mode: the tabs, in the tree's place.
                self.browser.tabs_shown = !self.browser.tabs_shown;
                self.relayout();
            }
            "toggle_tree" => {
                // Alt+B: hidden → shown and focused; shown, tiles focused → focus it; focused → hide.
                // A workspace without a folder has no tree to show: pick its folder first.
                if self.nofolder {
                    self.action("folder");
                    return;
                }
                match (self.tree_shown(), self.tree_focus) {
                    (false, _) => {
                        self.tree_open = Some(true);
                        self.tree_focus = true;
                        self.refresh_tree(true);
                    }
                    (true, false) => self.tree_focus = true,
                    (true, true) => {
                        self.tree_open = Some(false);
                        self.tree_focus = false;
                    }
                }
                self.save_state("tree.open", Val::Bool(self.tree_shown()));
                self.relayout();
            }
            "settings" | "setup" => {
                let themes = themes::all(&self.vvim_lua.with_file_name("themes"));
                let page = match action {
                    "setup" => popup::SettingsPage::setup(themes, self.plugins.clone()),
                    _ if self.browser.on => popup::SettingsPage::web(themes, self.browser.script_names().iter().map(|n| settings::script_def(n)).collect()),
                    _ => popup::SettingsPage::new(themes, self.plugins.clone()),
                };
                let mut page = page;
                page.folder = self.tree.root.clone();
                self.popup = Some(popup::Popup::Settings(page));
                self.area.queue_draw();
            }
            "browser" => self.toggle_browser(),
            "web_site_adblock" if self.browser.on => self.site_adblock(),
            "web_private" if self.browser.on => {
                let private = !self.settings.flag("browser.private");
                if self.save_state("browser.private", Val::Bool(private)) {
                    self.apply_settings(self.settings.clone());
                    self.notice = Some(if private { "private mode: nothing is kept on disk" } else { "normal mode: cookies, history and tabs are kept" }.into());
                } else {
                    self.notice = Some("browser.private is set in vvim.lua".into());
                }
            }
            a if a.starts_with("web_") && self.browser.on => {
                let (b, s) = (&mut self.browser, &self.settings);
                let n = b.tabs.len().max(1);
                match a {
                    "web_address" => b.edit_address(),
                    "web_new_tab" => b.new_tab(s),
                    "web_close_tab" => b.close(s, b.current),
                    "web_next_tab" => b.select(s, (b.current + 1) % n),
                    "web_prev_tab" => b.select(s, (b.current + n - 1) % n),
                    "web_reload" => b.reload(),
                    "web_back" => b.back(),
                    "web_forward" => b.forward(),
                    "web_zoom_in" | "web_zoom_out" | "web_zoom_reset" => {
                        let zoom = b.zoom(match a {
                            "web_zoom_in" => Some(0.1),
                            "web_zoom_out" => Some(-0.1),
                            _ => None,
                        }, s);
                        self.notice = zoom.map(|z| format!("zoom {:.0}%", z * 100.0));
                    }
                    _ => {}
                }
                self.area.queue_draw();
            }
            _ => {
                let current = self.current;
                if let Some(n) = action.strip_prefix("workspace_").and_then(|n| n.parse::<u64>().ok()) {
                    if n as usize > self.tab_names.len() {
                        self.action("new_workspace");
                        return;
                    }
                    self.rpc.call("nvim_exec_lua", vec!["vim.api.nvim_set_current_tabpage(vim.api.nvim_list_tabpages()[...])".into(), Value::Array(vec![n.into()])]);
                } else if let Some(d) = dir("focus_") {
                    self.focus(d);
                } else if let Some(d) = dir("resize_") {
                    self.workspaces[current].layout.resize_focused(d, area, gap);
                    self.relayout();
                } else if let Some(d) = dir("move_") {
                    self.workspaces[current].layout.move_focused(d, area, gap);
                    self.relayout();
                }
            }
        }
    }

    fn key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        // Browser mode's keys are noted by the window's capture handler, which sees them first.
        if self.browser.on {
            return self.web_key(key, state);
        }
        self.note_stroke(key, state);
        if self.popup.is_some() {
            return self.popup_key(key, state);
        }
        let mods = keys::mods(state);
        let name = keys::name(key);
        if (!mods.is_empty() || keys::is_function(&name))
            && let Some(action) = self.settings.action(&mods, &name).filter(|a| !a.starts_with("web_")).map(str::to_string)
        {
            self.action(&action);
            return true;
        }
        if self.tree_focus && self.tree_shown() {
            return self.tree_key(key, state);
        }
        let Some(input) = keys::nvim(key, state) else { return false };
        self.cursor_on = true;
        self.last_input = Instant::now();
        if self.notice.take().is_some() {
            self.area.queue_draw();
        }
        self.rpc.call("nvim_input", vec![input.into()]);
        true
    }

    /// Remembers a key for the keystrokes box: chords as `Alt+B`, the rest as Neovim
    /// writes them (`j`, `<CR>`); a modifier on its own is skipped.
    fn note_stroke(&mut self, key: gdk::Key, state: gdk::ModifierType) {
        if !self.settings.flag("keystrokes.show") {
            return;
        }
        let Some(typed) = keys::nvim(key, state) else { return };
        let mods = keys::mods(state);
        let label = if mods.is_empty() || mods == "shift" { typed } else { popup::key_label(&mods, &keys::name(key)) };
        self.strokes.push(label);
        let extra = self.strokes.len().saturating_sub(self.settings.num("keystrokes.max") as usize);
        self.strokes.drain(..extra);
        self.stroke_at = Instant::now();
        self.area.queue_draw();
    }

    /// Browser mode's keys: popups, the search bar, then Alt binds and the browser's own;
    /// the rest go to the page (`false`), never to Neovim: Vim keys are off.
    fn web_key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        if self.popup.is_some() {
            return self.popup_key(key, state);
        }
        let mods = keys::mods(state);
        let name = keys::name(key);
        let action = self.settings.action(&mods, &name).filter(|a| a.starts_with("web_") || mods.contains("alt")).map(str::to_string);
        // The browser's keys win over the search bar's editing (Ctrl+W closes the tab, as in browsers).
        let selected = action.is_none() && self.browser.address_selected;
        if let Some(text) = self.browser.address.as_mut().filter(|_| action.is_none()) {
            let done = match key {
                gdk::Key::Return | gdk::Key::KP_Enter => Some(true),
                gdk::Key::Escape => Some(false),
                _ => None,
            };
            let plain = !mods.contains("ctrl") && !mods.contains("alt");
            let caret = &mut self.browser.address_caret;
            let replaces = selected && plain && (matches!(key, gdk::Key::BackSpace | gdk::Key::Delete) || key.to_unicode().is_some_and(|c| !c.is_control()));
            if replaces {
                text.clear();
                *caret = 0;
            }
            // With the address selected, ← and Home start at its beginning, → and End at its end.
            let typed = done.is_none()
                && if selected && !replaces && matches!(key, gdk::Key::Left | gdk::Key::Home | gdk::Key::Right | gdk::Key::End) {
                    *caret = if matches!(key, gdk::Key::Left | gdk::Key::Home) { 0 } else { text.len() };
                    true
                } else {
                    popup::edit_at(text, caret, key, state) || replaces
                };
            if let Some(go) = done {
                let text = self.browser.address.take().unwrap_or_default();
                if go {
                    self.browser.go(&self.settings, &text);
                } else {
                    self.browser.select(&self.settings, self.browser.current);
                }
            }
            if done.is_some() || typed {
                self.browser.address_selected = false;
                self.area.queue_draw();
                return true;
            }
        }
        if let Some(action) = action {
            self.action(&action);
            return true;
        }
        false
    }

    /// Alt+W: browser mode on or off; the plugin is turned on and installed first.
    fn toggle_browser(&mut self) {
        if self.browser.on {
            self.browser.hide();
            self.set_browser_tab(None);
        } else if !self.settings.flag("plugins.browser") {
            self.notice = Some("the browser is a plugin: turn it on in Settings › plugins › browser".into());
        } else if !self.browser.show(&self.settings) {
            self.install_browser();
        } else if !Path::new("/usr/lib/gstreamer-1.0/libgstlibav.so").exists() {
            // shortcut: Arch's path; other distros only miss this hint.
            self.notice = Some("videos (YouTube) need codecs: sudo pacman -S gst-plugins-bad gst-libav".into());
        }
        if self.browser.on {
            // shortcut: one browser for all workspaces; Alt+W on another workspace moves it there.
            self.set_browser_tab(Some(self.ws().tab));
        } else {
            self.area.grab_focus();
        }
        self.relayout();
    }

    /// Browser mode moves to tabpage `tab` (or off); the tabpage is marked so a new
    /// workspace holding the browser isn't closed as empty when left (`vvim.lua` TabLeave).
    fn set_browser_tab(&mut self, tab: Option<i64>) {
        if self.browser_tab == tab {
            return;
        }
        // 0 for none: a nil argument reaches Lua as vim.NIL, which is truthy.
        let lua = "local old, new = ... \
            if old > 0 and vim.api.nvim_tabpage_is_valid(old) then pcall(vim.api.nvim_tabpage_del_var, old, 'vvim_browser') end \
            if new > 0 and vim.api.nvim_tabpage_is_valid(new) then vim.api.nvim_tabpage_set_var(new, 'vvim_browser', true) end";
        self.lua(lua, vec![self.browser_tab.unwrap_or(0).into(), tab.unwrap_or(0).into()]);
        self.browser_tab = tab;
    }

    /// WebKitGTK, in a terminal tile (sudo asks there); Alt+W works once it is done.
    fn install_browser(&mut self) {
        if browser::available() {
            return;
        }
        if vvim_core::run::on_path("pacman") {
            // The GStreamer plugins play video and sound in pages (YouTube needs gst-libav).
            self.rpc.command("botright split | terminal sudo pacman -S --needed webkitgtk-6.0 gst-plugins-good gst-plugins-bad gst-libav");
            self.notice = Some("installing WebKitGTK for the browser · Alt+W when it is done".into());
        } else {
            self.notice = Some("the browser needs WebKitGTK 6.0: install it (webkitgtk-6.0, libwebkitgtk-6.0-4…) with your package manager".into());
        }
    }

    /// Where a grid's top-left goes, in window px (`None`: not shown).
    fn origin(&self, grid: u64, rects: &HashMap<u64, Rect>) -> Option<(f64, f64)> {
        let (cw, ch) = self.painter.cell;
        if grid == 1 {
            return Some((0.0, self.outer_top()));
        }
        if let Some((msg, row)) = self.screen.msg
            && msg == grid
        {
            return Some((0.0, self.outer_top() + row as f64 * ch));
        }
        if let Some(r) = rects.get(&grid) {
            return Some((r.x + self.side_padding(grid), r.y + self.pad_top()));
        }
        let f = self.screen.floats.get(&grid)?;
        let (ax, ay) = self.origin(f.anchor_grid, rects)?;
        let g = self.screen.grids.get(&grid)?;
        let (mut x, mut y) = (ax + f.col * cw, ay + f.row * ch);
        if f.anchor.ends_with('E') {
            x -= g.w as f64 * cw;
        }
        if f.anchor.starts_with('S') {
            y -= g.h as f64 * ch;
        }
        Some((x, y))
    }

    /// A terminal has no number column to keep its text off the tile's edges.
    fn side_padding(&self, grid: u64) -> f64 {
        if self.win_info(grid).is_some_and(|i| i.buftype == "terminal") { self.settings.num("tiles.terminal_padding") } else { 0.0 }
    }

    fn repaint(&mut self) {
        let rows = self.outer_rows();
        self.painter.update(&mut self.screen, rows);
    }

    /// Grid 1's rows VVIM shows: the command line and, under `laststatus = 3`, the statusline above it.
    fn outer_rows(&self) -> usize {
        (self.rows.0.max(1) + 1) as usize
    }

    fn blit(&self, cr: &gtk4::cairo::Context, grid: u64, x: f64, y: f64) {
        self.painter.paint(cr, grid, x, y);
    }

    /// Repaints at the window's new scale; the cell may change with it, so the grids follow.
    fn rescale(&mut self, scale: f64) {
        if self.painter.scale == scale {
            return;
        }
        self.painter = Painter::new(&self.area.pango_context(), font(&self.settings), self.settings.num("code.line_height"), scale);
        for g in self.screen.grids.values_mut() {
            g.dirty.fill(true);
        }
        self.repaint();
        self.resize_outer();
        self.relayout();
        self.area.queue_draw();
    }

    /// Redraws every frame (~120 Hz) while a scroll glides.
    fn keep_gliding(&mut self) {
        if self.gliding || !self.painter.gliding() {
            return;
        }
        self.gliding = true;
        glib::timeout_add_local(Duration::from_millis(8), || {
            with(|a| {
                a.area.queue_draw();
                a.gliding = a.painter.gliding();
                if a.gliding { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
            })
            .unwrap_or(glib::ControlFlow::Break)
        });
    }

    fn status(&self) -> chrome::Status<'_> {
        let grid = self.focused_grid();
        let info = grid.and_then(|g| self.win_info(g));
        let b = info.unwrap_or(&NO_WIN);
        let file = if b.buftype == "terminal" {
            "terminal".into()
        } else if b.name.is_empty() {
            "[no file]".into()
        } else {
            Path::new(&b.name).strip_prefix(&self.cwd).map_or_else(|_| popup::short_path(Path::new(&b.name)), |p| p.display().to_string())
        };
        let position = match &b.nb {
            Some(nb) => Some(("cell".to_string(), format!("{}/{}", nb.cell, nb.cells))),
            None => grid.and_then(|g| self.screen.viewports.get(&g)).map(|v| (format!("{}:{}", v.line + 1, v.col + 1), chrome::scroll_word(v.top, v.bottom, v.lines))),
        };
        let project = Path::new(&self.cwd).file_name().and_then(|n| n.to_str()).unwrap_or("");
        let mode = match self.popup {
            Some(popup::Popup::Files(_) | popup::Popup::Keys(_) | popup::Popup::Folder(_) | popup::Popup::Variables(_)) => "picker",
            Some(popup::Popup::Settings(_) | popup::Popup::Rebind(_)) => "settings",
            _ if self.browser.on => "browser",
            _ if self.screen.mode == "normal" && b.nb.as_ref().is_some_and(|nb| nb.cell_mode) => "cell",
            _ => self.screen.mode.as_str(),
        };
        chrome::Status {
            mode,
            branch: b.branch.as_deref(),
            project,
            file,
            modified: b.modified,
            errors: b.errors,
            warnings: b.warnings,
            git: b.git,
            lsp: &b.lsp,
            filetype: &b.filetype,
            kernel: b.nb.as_ref().map(|nb| (nb.kernel.as_str(), nb.state.as_str())),
            python: (b.filetype == "python" || b.nb.is_some()).then(|| self.python_label(&b.name)),
            position,
        }
    }

    /// A tile's name tag: the file name, or the shell for a terminal.
    fn tag(info: &WinInfo) -> String {
        if info.buftype == "terminal" {
            // term://~/dir//1234:/bin/zsh
            return info.name.rsplit(['/', ':']).next().unwrap_or("terminal").to_string();
        }
        Path::new(&info.name).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    }

    fn draw(&mut self, cr: &gtk4::cairo::Context) {
        let (w, h) = self.size;
        let s = &self.settings;
        let ch = self.painter.cell.1;
        render::rgb(cr, s.color("colors.gap"));
        let _ = cr.paint();
        let rects: HashMap<u64, Rect> = self.rects().into_iter().collect();
        let focused = self.focused_grid();
        let mut welcome = Vec::new();
        // PDF tiles: pages, not the text Neovim's cursor is in.
        let mut pages = Vec::new();
        self.pdfs.frame();
        let tiles_area = self.tiles_area();
        let title_h = self.title_h();
        let order: Vec<u64> = self.ws().layout.ids().iter().filter_map(|id| self.ws().tiles.get(id).copied()).collect();
        let mut tile_hits = Vec::new();
        for (&grid, r) in &rects {
            let _ = cr.save();
            // A scrolled-away column (columns layout) stays inside the tiles' area.
            cr.rectangle(tiles_area.x, tiles_area.y, tiles_area.w, tiles_area.h);
            cr.clip();
            cr.rectangle(r.x, r.y, r.w, r.h);
            cr.clip();
            render::rgb(cr, self.screen.bg);
            let _ = cr.paint();
            let info = self.win_info(grid).cloned().unwrap_or_default();
            if info.empty && s.flag("welcome.show") {
                chrome::welcome(cr, s, *r, self.cursor_on);
                welcome.push(grid);
            } else if let Some(win) = self.screen.wins.get(&grid).and_then(screen::handle_number).filter(|_| info.filetype == "pdf" && s.flag("pdf.render"))
                && self.pdfs.draw(cr, *r, win, self.painter.scale, (s.color("colors.select"), s.color("colors.focus")), s.flag("pdf.dark"))
            {
                pages.push(grid);
            } else if let Some((x, y)) = self.origin(grid, &rects) {
                self.blit(cr, grid, x, y);
                if let Some((textoff, plots)) = self.screen.wins.get(&grid).and_then(screen::handle_number).and_then(|w| self.plots.get(&w)) {
                    let (cw, ch) = self.painter.cell;
                    for p in plots {
                        let png = self.pngs.entry(p.path.clone()).or_insert_with(|| image_surface(Path::new(&p.path)));
                        if let Some(png) = png {
                            let (iw, ih) = (png.width() as f64, png.height() as f64);
                            let left = x + textoff * cw;
                            let scale = (p.rows * ch / ih).min((r.x + r.w - left - cw) / iw).min(1.0);
                            let _ = cr.save();
                            cr.translate(left, y + p.row * ch);
                            cr.scale(scale, scale);
                            if cr.set_source_surface(png, 0.0, 0.0).is_ok() {
                                let _ = cr.paint();
                            }
                            let _ = cr.restore();
                        }
                    }
                }
            }
            if title_h > 0.0 {
                let place = format!("{} of {}", order.iter().position(|g| *g == grid).map_or(0, |i| i + 1), order.len());
                let close = chrome::title_bar(cr, s, Rect { h: title_h, ..*r }, &Self::tag(&info), &place, info.modified, focused == Some(grid));
                tile_hits.push((close, chrome::Hit::CloseTile(grid)));
            } else if s.flag("tiles.name_tags") && !self.zen() && rects.len() > 1 {
                chrome::name_tag(cr, s, *r, &Self::tag(&info), info.modified, focused == Some(grid));
            }
            let _ = cr.restore();
        }
        if s.flag("tiles.peek_tags") && !self.zen() {
            tile_hits.extend(self.peeks(cr, &rects, focused));
        }
        let focus_line = s.num("tiles.focus_line");
        if focus_line > 0.0
            && let Some(r) = focused.and_then(|g| rects.get(&g))
        {
            render::rgb(cr, s.color("colors.focus"));
            cr.rectangle(r.x, r.y, r.w, focus_line);
            let _ = cr.fill();
        }

        // Bottom: Neovim's statusline row (source = nvim), VVIM's statusline, the message
        // line. Grid 1 ends with `cmdheight` command-line rows, above them Neovim's global
        // statusline when laststatus = 3; it is drawn only when it is the chosen one.
        let commandline = self.screen.mode.starts_with("cmdline");
        let (cmdheight, laststatus) = self.rows;
        let outer_row = |from_bottom: u64, at_y: f64| {
            let _ = cr.save();
            cr.rectangle(0.0, at_y, w, ch);
            cr.clip();
            self.blit(cr, 1, 0.0, self.outer_top() + at_y - (h - from_bottom as f64 * ch));
            let _ = cr.restore();
        };
        let line_y = h - self.message_h();
        match self.statusline() {
            "nvim" if laststatus == 3 => outer_row(cmdheight + 1, line_y - ch),
            "vvim" => {
                let bar_h = s.num("statusline.height");
                let wave = self.wave_h();
                let (from, to, python) = chrome::statusline(cr, s, &self.status(), line_y - bar_h, w, wave);
                tile_hits.extend(python.map(|r| (r, chrome::Hit::Python)));
                let slot = Rect { x: from, y: line_y - bar_h, w: (to - from).max(0.0), h: bar_h };
                self.cmd_slot.set(Some(slot));
                if wave > 0.0 {
                    chrome::wave(cr, s, slot.y, w, wave, self.visualizer.shown());
                }
            }
            _ => {}
        }
        let msg_in_bar = self.screen.msg.and_then(|(grid, _)| self.bar_origin(grid).map(|o| (grid, o)));
        if let Some(slot) = self.cmd_slot.get().filter(|_| self.message_in_bar())
            && let Some((x, y)) = self.bar_origin(1)
        {
            let _ = cr.save();
            cr.rectangle(slot.x, slot.y + (slot.h - ch) / 2.0, slot.w, ch);
            cr.clip();
            self.blit(cr, 1, x, y);
            if let Some((grid, (x, y))) = msg_in_bar {
                self.blit(cr, grid, x, y);
            }
            let _ = cr.restore();
        } else if (s.flag("message_line") && !self.zen()) || commandline {
            render::rgb(cr, self.screen.bg);
            cr.rectangle(0.0, h - ch, w, ch);
            let _ = cr.fill();
            // With cmdheight = 0 Neovim raises it while you type a command (reported on
            // ModeChanged); noice and the like draw their own float instead.
            if cmdheight > 0 {
                outer_row(1, h - ch);
            }
        }
        if let Some((grid, _)) = self.screen.msg.filter(|_| msg_in_bar.is_none())
            && let Some((x, y)) = self.origin(grid, &rects)
        {
            self.blit(cr, grid, x, y);
        }
        let summary = match &self.popup {
            Some(popup::Popup::Files(f)) => Some(f.summary()),
            _ => None,
        };
        if let Some(notice) = summary.as_ref().or(self.notice.as_ref()).filter(|_| !commandline) {
            // On the message line, or in the statusline's middle when the command line is there.
            let line = match self.cmd_slot.get().filter(|_| self.message_in_bar()) {
                Some(slot) => Rect { x: slot.x, y: slot.y + (slot.h - ch) / 2.0, w: slot.w, h: ch },
                None => Rect { x: 0.0, y: h - ch, w, h: ch },
            };
            render::rgb(cr, self.screen.bg);
            cr.rectangle(line.x, line.y, line.w, line.h);
            let _ = cr.fill();
            let layout = pangocairo::functions::create_layout(cr);
            layout.set_font_description(Some(&self.painter.font));
            layout.set_text(&notice.split_whitespace().collect::<Vec<_>>().join(" "));
            layout.set_width(((line.w - 16.0).max(0.0) * pango::SCALE as f64) as i32);
            layout.set_ellipsize(pango::EllipsizeMode::End);
            render::rgb(cr, s.color("colors.modified"));
            cr.move_to(line.x + 8.0, line.y + (ch - layout.pixel_size().1 as f64) / 2.0);
            pangocairo::functions::show_layout(cr, &layout);
        }

        let mut hits = tile_hits;
        if self.topbar_shown() {
            let names: Vec<String> = self.workspaces.iter().map(|ws| self.tab_names.iter().find(|t| t.0 == ws.tab).map_or_else(String::new, |t| t.1.clone())).collect();
            let order: Vec<String> = self.tab_names.iter().map(|t| t.1.clone()).collect();
            let current = self.tab_names.iter().position(|t| t.0 == self.ws().tab).unwrap_or(self.current);
            let clock = glib::DateTime::now_local().and_then(|d| d.format("%H:%M")).map(|s| s.to_string()).unwrap_or_default();
            let names = if order.is_empty() { &names } else { &order };
            let tab = self.browser.tab();
            let address = (self.browser.on && s.flag("browser.address_bar")).then(|| chrome::Address {
                text: self.browser.address.as_deref().unwrap_or_else(|| tab.map_or("", |t| t.uri.as_str())),
                editing: self.browser.address.is_some(),
                selected: self.browser.address_selected,
                caret: self.browser.address_caret,
                private: s.flag("browser.private") && s.flag("browser.private_mark"),
                progress: tab.map_or(0.0, |t| t.progress),
            });
            hits.extend(chrome::topbar(cr, s, &chrome::TopBar { workspaces: names, current, clock, tree_open: self.tree_shown(), address }, w));
        }
        if let Some(r) = self.tree_area().filter(|_| self.browser.on) {
            hits.extend(browser::draw_tabs(cr, s, &self.browser, r).into_iter().map(|(r, h)| (r, chrome::Hit::Web(h))));
        } else if let Some(r) = self.tree_area() {
            let rows = tree::draw(cr, s, &self.tree, r, self.tree_focus);
            hits.extend(rows.into_iter().map(|(r, h)| (r, chrome::Hit::Tree(h))));
        }
        if let Some(r) = self.debug_area() {
            hits.extend(debug::draw(cr, s, &self.debug, r).into_iter().map(|(r, h)| (r, chrome::Hit::Debug(h))));
        }
        // Floats (lazy.nvim, hover, completion) sit over VVIM's chrome, the tree included.
        // One as big as the screen is a plugin's backdrop (meant blended): a half dim.
        let mut floats: Vec<(&u64, i64)> = self.screen.floats.iter().map(|(g, f)| (g, f.z)).collect();
        floats.sort_by_key(|f| (f.1, *f.0));
        for (&grid, _) in floats {
            let backdrop = self.screen.grids.get(&1).zip(self.screen.grids.get(&grid)).is_some_and(|(o, g)| g.w >= o.w && g.h + 1 >= o.h);
            if let Some((x, y)) = self.origin(grid, &rects)
                && let Some(surface) = self.painter.surface(grid)
                && cr.set_source_surface(surface, self.painter.snap(x), self.painter.snap(y)).is_ok()
            {
                let _ = cr.paint_with_alpha(if backdrop { 0.5 } else { 1.0 });
            }
        }

        let (grid, ..) = self.screen.cursor;
        let blinked_off = (s.flag("cursor.blink") && !self.cursor_on) || (self.tree_focus && self.tree_shown()) || self.popup.is_some();
        if !welcome.contains(&grid)
            && !pages.contains(&grid)
            && !blinked_off
            && let Some((x, y)) = self.bar_origin(grid).or_else(|| self.origin(grid, &rects))
        {
            let _ = cr.save();
            if let Some(r) = rects.get(&grid) {
                cr.rectangle(r.x, r.y, r.w, r.h);
                cr.clip();
            }
            self.painter.cursor(cr, &self.screen, x, y + self.painter.glide_offset(grid));
            let _ = cr.restore();
        }
        self.hits = hits;
        self.draw_popup(cr);
        if !self.strokes.is_empty() && self.settings.flag("keystrokes.show") {
            chrome::keystrokes(cr, &self.settings, &self.strokes, self.tiles_area());
        }
        self.place_pages();
    }

    /// The browser's pages over the tiles' area, hidden under a popup (VVIM draws those).
    fn place_pages(&self) {
        let r = self.tiles_area();
        let rect = (r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        let shown = self.browser.on && self.popup.is_none();
        if WEB_RECT.get() != rect || self.browser.host.is_visible() != shown {
            WEB_RECT.set(rect);
            let host = self.browser.host.clone();
            // Not while GTK is drawing.
            glib::idle_add_local_once(move || {
                host.set_visible(shown);
                host.queue_resize();
            });
        }
    }

    fn snapshot(&mut self, path: &str) -> Result<(), String> {
        let k = self.painter.scale;
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::Rgb24, (self.size.0 * k).ceil() as i32, (self.size.1 * k).ceil() as i32).map_err(|e| e.to_string())?;
        surface.set_device_scale(k, k);
        self.draw(&gtk4::cairo::Context::new(&surface).map_err(|e| e.to_string())?);
        let mut file = std::fs::File::create(path).map_err(|e| e.to_string())?;
        surface.write_to_png(&mut file).map_err(|e| e.to_string())
    }
}

impl Settings {
    /// A setting's value whatever its kind, for change checks.
    fn text_or_num(&self, key: &str) -> String {
        match settings::DEFS.iter().find(|d| d.key == key).map(|d| d.kind) {
            Some(settings::Kind::Number { .. }) => self.num(key).to_string(),
            Some(settings::Kind::Bool) => self.flag(key).to_string(),
            _ => self.text(key).to_string(),
        }
    }
}

fn deliver(message: Incoming) {
    match message {
        Incoming::Notification(name, params) if name == "redraw" => {
            with(|a| a.redraw(&params));
        }
        Incoming::Notification(name, params) if name == "vvim" => {
            if let Some(kind) = params.first().and_then(Value::as_str) {
                with(|a| a.vvim(kind, &params[1..]));
            }
        }
        Incoming::Notification(..) => {}
        Incoming::Response(id, result) => match with(|a| a.rpc.pending.remove(&id)).flatten() {
            Some(reply) => reply(result),
            None => {
                if let Err(e) = result {
                    with(|a| {
                        a.notice = Some(error_text(&e));
                        a.area.queue_draw();
                    });
                }
            }
        },
        Incoming::Exit => {
            if let Some(app) = with(|a| a.window.application()).flatten() {
                app.quit();
            }
        }
    }
}

/// `VVIM_SCRIPT="wait:500;:e x.py;keys:ihi<Esc>;action:terminal;click:200,15;snapshot:/tmp/a.png;quit"`:
/// drives a session without a keyboard, one step after another (tests and screenshots).
fn run_script(mut steps: std::collections::VecDeque<String>) {
    let Some(step) = steps.pop_front() else { return };
    let (kind, arg) = step.split_once(':').unwrap_or((step.as_str(), ""));
    let mut delay = 150;
    match kind {
        "wait" => delay = arg.parse().unwrap_or(500),
        "" => {
            with(|a| a.rpc.command(arg));
        }
        "keys" => {
            with(|a| a.rpc.call("nvim_input", vec![arg.into()]));
        }
        // One key through VVIM's own handling (binds, tree), e.g. `key:Return`, `key:alt+b`.
        "key" => {
            let (mods, name) = arg.rsplit_once('+').unwrap_or(("", arg));
            let mut state = gdk::ModifierType::empty();
            for (m, mask) in [("alt", gdk::ModifierType::ALT_MASK), ("ctrl", gdk::ModifierType::CONTROL_MASK), ("shift", gdk::ModifierType::SHIFT_MASK)] {
                if mods.split('+').any(|p| p == m) {
                    state |= mask;
                }
            }
            if let Some(key) = gdk::Key::from_name(name) {
                with(|a| a.key(key, state));
            }
        }
        "action" => {
            with(|a| a.action(arg));
        }
        // Screenshots as a given display shows them (Broadway is 1× at its own size):
        // `size:1536,864;scale:1.25` gives 1920×1080 PNGs.
        "size" => {
            if let Some((w, h)) = arg.split_once(',').and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?))) {
                with(|a| {
                    a.size = (w, h);
                    a.resize_outer();
                    a.relayout();
                });
            }
        }
        "scale" => {
            with(|a| a.rescale(arg.parse().unwrap_or(1.0)));
        }
        "snapshot" => {
            let result = with(|a| a.snapshot(arg));
            eprintln!("vvim: snapshot {arg}: {result:?}");
        }
        // A tile drag: `drag:x1,y1,x2,y2` (a gap: resize), `altdrag:…` (move a tile).
        "drag" | "altdrag" => {
            let v: Vec<f64> = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            let state = if kind == "altdrag" { gdk::ModifierType::ALT_MASK } else { gdk::ModifierType::empty() };
            if let [x1, y1, x2, y2] = v[..] {
                with(|a| {
                    a.press("left", x1, y1, state);
                    match a.tile_drag.take() {
                        Some(TileDrag::Border { tile, vertical }) => a.drag_border(tile, vertical, x2, y2),
                        Some(TileDrag::Move { tile }) => a.drop_tile(tile, x2, y2),
                        Some(TileDrag::Tree) => {
                            a.drag_tree(x2);
                            a.save_state("tree.width", Val::Num(a.settings.num("tree.width")));
                        }
                        None if a.pdfs.motion(x2, y2) => {
                            a.pdf_release();
                        }
                        None => eprintln!("vvim: drag at {x1},{y1} hit no gap or tile"),
                    }
                    a.held = None;
                });
            }
        }
        "click" | "rclick" => {
            let xy: Vec<f64> = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            let button = if kind == "rclick" { "right" } else { "left" };
            if let [x, y] = xy[..] {
                with(|a| {
                    a.press(button, x, y, gdk::ModifierType::empty());
                    if a.pdf_release() {
                    } else if let Some((b, _)) = a.held.take()
                        && let Some(at) = a.cell_at(x, y)
                    {
                        a.mouse(b, "release", gdk::ModifierType::empty(), at);
                    }
                });
            }
        }
        // `wheel:x,y,notches` (negative: up).
        "wheel" => {
            if let [x, y, dy] = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect::<Vec<f64>>()[..] {
                with(|a| a.wheel(x, y, dy, gdk::ModifierType::empty()));
            }
        }
        "quit" => {
            with(|a| a.rpc.command("qa!"));
        }
        _ => eprintln!("vvim: unknown script step {step}"),
    }
    glib::timeout_add_local_once(Duration::from_millis(delay), move || run_script(steps));
}

impl App {
    fn draw_popup(&mut self, cr: &gtk4::cairo::Context) {
        let (w, h) = self.size;
        let top = self.top_h();
        let bottom = h - self.status_h() - self.message_h();
        let dim = Rect { x: 0.0, y: top, w, h: bottom - top };
        let frame = popup::frame_rect(w, top, bottom);
        let s = self.settings.clone();
        self.popup_hits = match &mut self.popup {
            Some(popup::Popup::Keys(k)) => {
                k.draw(cr, &s, dim, frame);
                Vec::new()
            }
            Some(popup::Popup::Files(f)) => f.draw(cr, &s, dim, frame).into_iter().map(|(r, i)| (r, PopupHit::FileRow(i))).collect(),
            Some(popup::Popup::Variables(v)) => v.draw(cr, &s, dim, frame).into_iter().map(|(r, i)| (r, PopupHit::Item(i))).collect(),
            Some(popup::Popup::Folder(f)) => f.draw(cr, &s, dim, frame).into_iter().map(|(r, i)| (r, PopupHit::FileRow(i))).collect(),
            Some(popup::Popup::Settings(p)) => p.draw(cr, &s, dim, frame).into_iter().map(|(r, h)| (r, PopupHit::Setting(h))).collect(),
            Some(popup::Popup::Run(r)) => r.draw(cr, &s, dim, frame).into_iter().map(|(r, b)| (r, PopupHit::Run(b))).collect(),
            Some(popup::Popup::Themes(t)) => t.draw(cr, &s, Rect { x: 0.0, y: 0.0, w, h }).into_iter().map(|(r, i)| (r, PopupHit::Item(i))).collect(),
            Some(popup::Popup::Menu(m)) => m.draw(cr, &s, Rect { x: 0.0, y: 0.0, w, h }).into_iter().map(|(r, i)| (r, PopupHit::Item(i))).collect(),
            Some(popup::Popup::Tests) => self.tests.as_mut().map_or_else(Vec::new, |t| t.draw(cr, &s, dim, frame).into_iter().map(|(r, i)| (r, PopupHit::Item(i))).collect()),
            Some(popup::Popup::Unsaved(u)) => u.draw(cr, &s, dim, frame).into_iter().map(|(r, i)| (r, PopupHit::Item(i))).collect(),
            Some(popup::Popup::Rebind(r)) => {
                r.page.draw(cr, &s, dim, frame);
                r.draw(cr, &s, dim, frame).into_iter().map(|(r, i)| (r, PopupHit::Item(i))).collect()
            }
            None => Vec::new(),
        };
    }

    fn popup_key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        // Keys being set are the keys pressed, binds and Esc included.
        if let Some(popup::Popup::Rebind(r)) = &mut self.popup {
            let step = r.key(key, state);
            self.rebind_step(step);
            return true;
        }
        // Esc in a setting's dropdown closes the dropdown, not the page.
        let typing = matches!(&self.popup, Some(popup::Popup::Settings(p)) if p.drop.is_some());
        if key == gdk::Key::Escape && !typing {
            self.close_popup();
            return true;
        }
        // Binds that open popups still work (Alt+R runs again, F8 next failure), workspace keys
        // leave the popup; others wait. The browser's Ctrl keys belong to the popup (Ctrl+T, Ctrl+W).
        let mods = keys::mods(state);
        let name = keys::name(key);
        if (!mods.is_empty() || keys::is_function(&name))
            && let Some(action) = self.settings.action(&mods, &name).map(str::to_string)
        {
            match in_popup(&action) {
                InPopup::Popup => {}
                InPopup::Run => {
                    self.action(&action);
                    return true;
                }
                InPopup::Leave => {
                    self.close_popup();
                    self.action(&action);
                    return true;
                }
                InPopup::Wait => return true,
            }
        }
        let outcome = match &mut self.popup {
            Some(popup::Popup::Keys(k)) => k.key(key, state),
            Some(popup::Popup::Variables(v)) => v.key(key, state),
            Some(popup::Popup::Files(f)) => f.key(key, state),
            Some(popup::Popup::Folder(f)) => f.key(key, state),
            Some(popup::Popup::Settings(p)) => p.key(&self.settings, key, state),
            Some(popup::Popup::Run(r)) => r.key(key, state),
            Some(popup::Popup::Menu(m)) => m.key(key, state),
            Some(popup::Popup::Themes(t)) => t.key(key, state),
            Some(popup::Popup::Tests) => self.tests.as_mut().map_or(popup::Outcome::Close, |t| t.key(key, state)),
            Some(popup::Popup::Unsaved(_)) => popup::Unsaved::key(key),
            Some(popup::Popup::Rebind(_)) | None => popup::Outcome::Keep,
        };
        self.outcome(outcome);
        self.plugin_search();
        true
    }

    /// The keybinds dialog's answer: back to the settings page, keys saved on done.
    fn rebind_step(&mut self, step: popup::RebindStep) {
        if let popup::RebindStep::Keep = step {
            self.area.queue_draw();
            return;
        }
        let Some(popup::Popup::Rebind(r)) = self.popup.take() else { return };
        if let popup::RebindStep::Done(combo) = step {
            match self.settings.rebind(r.action, &combo) {
                Some(text) => {
                    self.notice = Some(match save_file(&self.state_file, text) {
                        Ok(()) => "keys saved to state.lua".into(),
                        Err(e) => format!("vvim: cannot save {}: {e}", self.state_file.display()),
                    });
                }
                None => self.notice = Some(format!("{}: bound in vvim.lua, locked here", r.action)),
            }
        }
        self.popup = Some(popup::Popup::Settings(*r.page));
        self.area.queue_draw();
    }

    /// Typing in the plugins section's search box also searches GitHub (Lua repos by name,
    /// most stars first), 400 ms after the last key; a newer query drops older answers.
    fn plugin_search(&mut self) {
        let Some(popup::Popup::Settings(p)) = &mut self.popup else { return };
        let q = p.plugin_query.trim().to_string();
        if !p.plugin_box() || q.chars().count() < 2 || q == p.searched {
            return;
        }
        p.searched = q.clone();
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            let current = with(|a| matches!(&a.popup, Some(popup::Popup::Settings(p)) if p.plugin_query.trim() == q)).unwrap_or(false);
            if !current {
                return;
            }
            std::thread::spawn(move || {
                // Name + Lua: the `neovim-plugin` topic missed big plugins (harpoon), README search
                // pulled in awesome-lists. shortcut: Vim-script-only plugins (vim-fugitive) don't
                // show; add a second query for them if users ask.
                let out = std::process::Command::new("curl")
                    .args(["-sL", "-m", "10", "-H", "Accept: application/vnd.github+json", "--get", "--data-urlencode", &format!("q={q} in:name language:Lua"), "-d", "sort=stars", "-d", "per_page=20", "https://api.github.com/search/repositories"])
                    .output();
                let found = match out {
                    Ok(o) if o.status.success() => settings::github_repos(&String::from_utf8_lossy(&o.stdout)),
                    Ok(_) => Err("GitHub didn't answer (offline?)".into()),
                    Err(e) => Err(format!("curl: {e}")),
                };
                glib::idle_add_once(move || {
                    with(|a| a.plugins_found(&q, found));
                });
            });
        });
    }

    fn plugins_found(&mut self, q: &str, found: Result<Vec<(String, String, u64)>, String>) {
        let dir = self.vvim_lua.with_file_name("lua").join("plugins");
        let Some(popup::Popup::Settings(p)) = &mut self.popup else { return };
        if p.plugin_query.trim() != q {
            return;
        }
        match found {
            Ok(repos) => {
                p.added = repos.iter().filter(|(r, _, _)| dir.join(settings::search_spec(r).0).exists()).map(|(r, _, _)| r.clone()).collect();
                p.found = repos.iter().map(|(r, about, stars)| settings::github_def(r, about, *stars)).collect();
            }
            Err(e) => self.notice = Some(format!("plugin search: {e}")),
        }
        self.area.queue_draw();
    }

    /// A plugin-search row turned on writes `lua/plugins/<name>.lua` (lazy.nvim installs it
    /// on the next start); off deletes it, only if the search wrote it.
    fn toggle_search_plugin(&mut self, repo: &str, on: bool) {
        let dir = self.vvim_lua.with_file_name("lua").join("plugins");
        let (file, text) = settings::search_spec(repo);
        let path = dir.join(&file);
        let done = if on {
            std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)).map_err(|e| e.to_string())
        } else {
            match std::fs::read_to_string(&path) {
                Ok(t) if t.starts_with(settings::SEARCH_SPEC_MARK) => std::fs::remove_file(&path).map_err(|e| e.to_string()),
                Ok(_) => Err(format!("lua/plugins/{file} is your own spec, left as it was")),
                Err(e) => Err(e.to_string()),
            }
        };
        self.notice = Some(match &done {
            Ok(()) => format!("{repo} {} · restart VVIM to apply", if on { "added: lua/plugins/".to_string() + &file } else { "removed".into() }),
            Err(e) => format!("{repo}: {e}"),
        });
        if done.is_ok()
            && let Some(popup::Popup::Settings(p)) = &mut self.popup
        {
            if on {
                p.added.insert(repo.to_string());
            } else {
                p.added.remove(repo);
            }
        }
    }

    /// The folder popup for a workspace just made (number `n`, no folder yet).
    fn ask_folder(&mut self, n: usize) {
        let recent = popup::read_recent(&std::fs::read_to_string(self.state_file.with_file_name("recent")).unwrap_or_default());
        self.popup = Some(popup::Popup::Folder(popup::Folder::new(None, format!("{n} new"), recent)));
        self.area.queue_draw();
    }

    /// The current workspace's number (Neovim's tab order) and name.
    fn workspace_label(&self) -> (usize, String) {
        let tab = self.workspaces.get(self.current).map(|w| w.tab);
        let i = self.tab_names.iter().position(|(t, _)| Some(*t) == tab).unwrap_or(0);
        (i + 1, self.tab_names.get(i).map(|(_, n)| n.clone()).unwrap_or_default())
    }

    /// Alt+U, and every quit: the unsaved-changes popup, or (quitting with nothing
    /// unsaved) the quit. VVIM's popup replaces Neovim's `:confirm` prompt.
    fn unsaved(&mut self, quit: bool) {
        // A prompt ("Press ENTER", swap file, -- More --) holds every request but this fast one,
        // so the check below would never answer and the window wouldn't close: Esc ends it first.
        self.rpc.request("nvim_get_mode", vec![], Some(Box::new(move |r| {
            with(|a| {
                if r.ok().as_ref().and_then(|m| field(m, "blocking")).and_then(Value::as_bool) == Some(true) {
                    a.rpc.call("nvim_input", vec!["<Esc>".into()]);
                }
                a.check_unsaved(quit);
            });
        })));
    }

    fn check_unsaved(&mut self, quit: bool) {
        self.rpc.request("nvim_exec_lua", vec!["return require('vvim').unsaved()".into(), Value::Array(vec![])], Some(Box::new(move |r| {
            with(|a| a.show_unsaved(r.ok().as_ref(), quit, None));
        })));
    }

    /// Shows the files `list` (from `vvim.unsaved` / `save_all`) or, with none, quits or closes.
    fn show_unsaved(&mut self, list: Option<&Value>, quit: bool, saved: Option<usize>) {
        // An empty Lua table may come as a map; anything else means the check failed, and a
        // failed check must never read as "nothing unsaved". Nothing quits then: Neovim's own
        // `:confirm qa` over RPC was seen exiting without saving.
        let items = match list {
            Some(Value::Array(a)) => a.as_slice(),
            Some(Value::Map(m)) if m.is_empty() => &[],
            _ => {
                self.notice = Some("couldn't list unsaved files: save with :wa, then quit with :qa".into());
                self.area.queue_draw();
                return;
            }
        };
        let files: Vec<popup::UnsavedFile> = items.iter().map(|f| {
            let n = |k: &str| field(f, k).and_then(Value::as_u64).unwrap_or(0);
            popup::UnsavedFile { name: field(f, "name").and_then(Value::as_str).unwrap_or("").to_string(), added: n("added"), removed: n("removed") }
        }).collect();
        if files.is_empty() {
            if quit {
                // Unsaved files were just checked; `!` also ends running terminals.
                self.rpc.command("qa!");
            } else {
                self.popup = None;
                self.notice = Some(saved.map_or_else(|| "no unsaved changes".into(), |n| format!("saved {n} files")));
            }
        } else {
            if let Some(n) = saved {
                self.notice = Some(format!("{} of {n} files not saved: no name (:w <file>) or a write error", files.len()));
            }
            self.popup = Some(popup::Popup::Unsaved(popup::Unsaved { files, quit }));
        }
        self.area.queue_draw();
    }

    /// A page's permission request as a menu at the top of the tiles; another popup open: it waits.
    fn ask_permission(&mut self) {
        let Some((kind, site)) = self.browser.asking() else { return };
        if self.popup.is_some() {
            return;
        }
        let what = match kind {
            "camera" => "camera and microphone",
            k => k,
        };
        let items = vec![
            (format!("allow {what} once · {site}"), "perm_once", false),
            (format!("always allow {what} on {site}"), "perm_always", false),
            ("-".to_string(), "-", false),
            (format!("deny {what} once"), "perm_deny", true),
            (format!("never allow {what} on {site}"), "perm_never", true),
        ];
        let r = self.tiles_area();
        self.popup = Some(popup::Popup::Menu(popup::Menu { items, at: (r.x + r.w / 2.0 - 200.0, r.y + 60.0), selected: 0, path: None }));
        self.area.queue_draw();
    }

    fn answer_permission(&mut self, id: &str) {
        let allow = matches!(id, "perm_once" | "perm_always");
        if matches!(id, "perm_always" | "perm_never")
            && let Some((kind, site)) = self.browser.asking()
        {
            let kept = browser::remember(self.settings.text("browser.site_permissions"), &site, kind, allow);
            if self.save_state("browser.site_permissions", Val::Text(kept)) {
                self.apply_settings(self.settings.clone());
            } else {
                self.notice = Some("browser.site_permissions is set in vvim.lua: answered once".into());
            }
        }
        self.browser.answer(allow);
        self.ask_permission();
    }

    fn close_popup(&mut self) {
        // Esc on a permission question is a no.
        let question = matches!(&self.popup, Some(popup::Popup::Menu(m)) if m.items.first().is_some_and(|i| i.1.starts_with("perm_")));
        if question {
            self.popup = None;
            self.answer_permission("perm_deny");
            return;
        }
        if let Some(popup::Popup::Themes(t)) = &self.popup {
            let original = t.original.clone();
            if self.settings.text("theme") != original {
                let mut s = self.settings.clone();
                s.set_session("theme", &original);
                self.apply_settings(s);
            }
        }
        if let Some(popup::Popup::Run(r)) = self.popup.take() {
            if let Some(code) = r.exit {
                self.notice = Some(format!("ran {} · exit {code} · {}", r.file, popup::millis(r.took.unwrap_or_default())));
            }
            self.last_run = Some(r);
        }
        self.area.queue_draw();
        self.ask_permission();
    }

    fn outcome(&mut self, o: popup::Outcome) {
        match o {
            popup::Outcome::Keep => {}
            popup::Outcome::Close => self.close_popup(),
            popup::Outcome::OpenAt(path, line) => {
                self.close_popup();
                self.open_at(&path, line);
            }
            popup::Outcome::TestAgain => self.test_again(),
            popup::Outcome::Open(path, how) => {
                let cmd = match how {
                    popup::OpenHow::Here => "if vim.bo.buftype == 'terminal' then vim.cmd.vsplit(p) else vim.cmd.edit(p) end",
                    popup::OpenHow::SplitRight => "vim.cmd.vsplit(p)",
                    popup::OpenHow::SplitBelow => "vim.cmd.split(p)",
                    popup::OpenHow::NewWorkspace => "vim.cmd('$tabnew ' .. p)",
                };
                // A new file's folders are made now, so its first :w works.
                let lua = format!("local raw = ... if not vim.uv.fs_stat(raw) then vim.fn.mkdir(vim.fn.fnamemodify(raw, ':h'), 'p') end local p = vim.fn.fnameescape(raw) {cmd}");
                self.rpc.call("nvim_exec_lua", vec![lua.into(), Value::Array(vec![path.display().to_string().into()])]);
                self.popup = None;
                self.tree_focus = false;
            }
            popup::Outcome::Folder(path, new) => {
                let p = path.display().to_string();
                if new {
                    self.lua("vim.cmd('$tabnew') vim.cmd.tcd(vim.fn.fnameescape(...))", vec![p.into()]);
                } else {
                    // DirChanged (which clears the flag) doesn't fire when the folder is the same.
                    self.lua("vim.cmd.tcd(vim.fn.fnameescape(...)) vim.t.vvim_nofolder = nil", vec![p.into()]);
                    self.notice = Some(format!(":cd only changes workspace {}", self.workspace_label().0));
                }
                self.popup = None;
                self.tree_focus = false;
            }
            popup::Outcome::Set(key, Val::Text(source)) if key.starts_with("share.") => self.share(key, source.trim()),
            popup::Outcome::Set(key, Val::Bool(on)) if key.starts_with("github:") => self.toggle_search_plugin(&key[7..], on),
            popup::Outcome::Set(key, value) => {
                if key == "theme.omarchy" {
                    // The toggle_omarchy action also tells the distro to follow Omarchy.
                    if value != Val::Bool(self.settings.flag(key)) {
                        self.action("toggle_omarchy");
                    }
                } else if key == "plugins.browser" && value == Val::Bool(true) && !browser::available() {
                    self.save_state(key, value);
                    self.apply_settings(self.settings.clone());
                    self.install_browser();
                } else if self.save_state(key, value) {
                    self.notice = Some(if key == "plugins.off" { "saved to state.lua · restart VVIM to apply" } else { "saved to state.lua" }.into());
                    self.apply_settings(self.settings.clone());
                } else {
                    self.notice = Some(format!("{key}: not a valid value"));
                }
            }
            popup::Outcome::Browse(key, pick) => self.browse(key, pick),
            popup::Outcome::Rebind(action) => {
                if let Some(popup::Popup::Settings(page)) = self.popup.take() {
                    self.popup = Some(popup::Popup::Rebind(popup::Rebind::new(page, action)));
                }
            }
            popup::Outcome::RunAgain => self.start_run(),
            popup::Outcome::Stop => {
                if let Ok(mut child) = self.run_child.lock()
                    && let Some(c) = child.as_mut()
                {
                    let _ = c.kill();
                }
            }
            popup::Outcome::Pick("discard") => self.rpc.command("qa!"),
            popup::Outcome::Pick("save_all") => {
                let Some(popup::Popup::Unsaved(u)) = &self.popup else { return };
                let (quit, count) = (u.quit, u.files.len());
                self.rpc.request("nvim_exec_lua", vec!["return require('vvim').save_all()".into(), Value::Array(vec![])], Some(Box::new(move |r| {
                    with(|a| a.show_unsaved(r.ok().as_ref(), quit, Some(count)));
                })));
            }
            popup::Outcome::Pick(id) => {
                let (path, selected) = match self.popup.take() {
                    Some(popup::Popup::Menu(m)) => (m.path, m.selected),
                    other => {
                        self.popup = other;
                        (None, 0)
                    }
                };
                if id.starts_with("perm_") {
                    self.answer_permission(id);
                } else if id == "launch" {
                    self.launch_chosen(selected);
                } else if id == "variable" {
                    if let Some(popup::Popup::Variables(v)) = self.popup.take()
                        && let Some(name) = v.picked()
                    {
                        self.lua("require('vvim.notebook').inspect(...)", vec![v.buf.into(), name.into()]);
                    }
                } else if id.starts_with("py_") {
                    self.python_pick(id, selected);
                } else if id == "kernel" {
                    if let Some((buf, name)) = self.kernel_shown.take().and_then(|(buf, names)| Some((buf, names.get(selected)?.clone()))) {
                        self.lua("require('vvim.notebook').set_kernel(...)", vec![buf, name.into()]);
                    }
                } else {
                    self.menu_pick(id, path);
                }
            }
            popup::Outcome::Preview(name) => {
                let name = name.or_else(|| if let Some(popup::Popup::Themes(t)) = &self.popup { Some(t.original.clone()) } else { None });
                let mut s = self.settings.clone();
                if let Some(n) = name
                    && s.set_session("theme", &n)
                {
                    self.apply_settings(s);
                }
            }
            popup::Outcome::Theme(name) => {
                if let Some(popup::Popup::Themes(t)) = &mut self.popup {
                    t.original = name.clone();
                }
                self.save_state("theme", Val::Text(name));
                self.apply_settings(self.settings.clone());
                self.popup = None;
            }
            popup::Outcome::Copy(text) => {
                WidgetExt::display(&self.window).clipboard().set_text(&text);
                self.notice = Some(format!("copied {} lines", text.lines().count()));
            }
        }
        self.area.queue_draw();
    }

    /// Alt+R: saves the focused file, plans its run (`vvim_core::run`: Python, Node,
    /// shell, C, C++, Rust, Go, Java…) and shows the output popup while it runs.
    /// The folder a Python choice is for: the focused file's project, else the workspace's.
    fn python_project(&self) -> PathBuf {
        let info = self.focused_grid().and_then(|g| self.win_info(g));
        let cwd = Path::new(&self.cwd);
        match info.filter(|i| !i.name.is_empty() && i.buftype.is_empty()) {
            Some(i) => vvim_core::python::project(Path::new(&i.name), Some(cwd)),
            None => cwd.to_path_buf(),
        }
    }

    /// The Python that runs `file` (chosen, else the first found), named for the statusline.
    fn python_label(&self, file: &str) -> String {
        if let Some((f, label)) = self.python_label.borrow().as_ref()
            && f == file
        {
            return label.clone();
        }
        let cwd = Path::new(&self.cwd);
        let project = vvim_core::python::project(Path::new(file), Some(cwd));
        let label = vvim_core::python::candidates(&project, Some(cwd)).first().map_or_else(|| "python3".into(), |p| python_name(p, cwd));
        *self.python_label.borrow_mut() = Some((file.to_string(), label.clone()));
        label
    }

    /// The environment menu (Alt+Shift+E, or a click on the statusline's Python): the
    /// project's Pythons, the active one marked, then what to set up with them.
    fn python_menu(&mut self) {
        let project = self.python_project();
        let cwd = PathBuf::from(&self.cwd);
        // The same interpreter can come twice (chosen by path, and as `python3`). Only the
        // folder is resolved: a virtualenv's python is a link to the base one.
        let mut seen = Vec::new();
        let pythons: Vec<PathBuf> = vvim_core::python::candidates(&project, Some(&cwd))
            .into_iter()
            .filter(|p| {
                let real = if p.is_absolute() { Some(p.clone()) } else { vvim_core::python::which(&p.to_string_lossy()) }.and_then(|r| Some(r.parent()?.canonicalize().ok()?.join(r.file_name()?)));
                real.is_none_or(|r| !seen.contains(&r) && {
                    seen.push(r);
                    true
                })
            })
            .collect();
        let chosen = vvim_core::python::chosen(&project);
        let active = pythons.first();
        let mut items: Vec<(String, &'static str, bool)> = pythons
            .iter()
            .map(|p| {
                // shortcut: asks each Python its version on the main thread (~20 ms each); move it to a thread if the menu opens slowly.
                let version = vvim_core::python::version(p).unwrap_or_else(|| "not found".into());
                (format!("{}{} · {version}", if Some(p) == active { "● " } else { "   " }, python_name(p, &cwd)), "py_pick", false)
            })
            .collect();
        items.push(("-".into(), "-", false));
        if chosen.is_some() {
            items.push(("automatic (the nearest virtualenv)".into(), "py_auto", false));
        }
        if !project.join(".venv").is_dir() {
            items.push((format!("create .venv in {}", python_name(&project, &cwd)), "py_create", false));
        }
        if project.join("requirements.txt").is_file() || project.join("pyproject.toml").is_file() {
            items.push(("install the requirements".into(), "py_requirements", false));
        }
        items.push(("install a package…".into(), "py_package", false));
        items.push(("install Jupyter (for notebooks)".into(), "py_jupyter", false));
        self.python_shown = Some((project, pythons));
        let r = self.tiles_area();
        self.popup = Some(popup::Popup::Menu(popup::Menu { items, at: (r.x + r.w / 2.0 - 200.0, r.y + 60.0), selected: 0, path: None }));
        self.area.queue_draw();
    }

    fn python_pick(&mut self, id: &str, selected: usize) {
        let Some((project, pythons)) = self.python_shown.take() else { return };
        let active = pythons.first().cloned().unwrap_or_else(|| "python3".into());
        let uv = vvim_core::run::on_path("uv");
        let quoted = vvim_core::python::quote(&active.to_string_lossy());
        let pip = if uv { format!("uv pip install --python {quoted}") } else { format!("{quoted} -m pip install") };
        // The distro's Python refuses pip (PEP 668): its modules come from pacman.
        let system = vvim_core::python::venv_of(&active).is_none() && !uv && vvim_core::python::which(&active.to_string_lossy()).unwrap_or(active.clone()).starts_with("/usr");
        let command = match id {
            "py_pick" | "py_auto" => {
                // A bare `python3` is saved as its full path: choices must name a file.
                let python = (id == "py_pick").then(|| pythons.get(selected)).flatten().map(|p| if p.is_absolute() { p.clone() } else { vvim_core::python::which(&p.to_string_lossy()).unwrap_or_else(|| p.clone()) });
                if let Err(e) = vvim_core::python::choose(&project, python.as_deref()) {
                    self.notice = Some(format!("python: {e}"));
                }
                *self.python_label.borrow_mut() = None;
                None
            }
            "py_create" => vvim_core::python::setup_command(&project, None, uv, &[]),
            _ if system => {
                self.notice = Some("the system Python takes packages from pacman, not pip: create a .venv first".into());
                None
            }
            "py_requirements" => vvim_core::python::setup_command(&project, Some(&active), uv, &[]),
            "py_jupyter" => Some(format!("{pip} ipykernel jupyter_client")),
            "py_package" => {
                self.lua(
                    "local dir, pip = ... vim.ui.input({ prompt = 'install: ' }, function(p) \
                       if p and p ~= '' then vim.cmd('botright split') vim.fn.jobstart(pip .. ' ' .. p, { term = true, cwd = dir }) vim.cmd('startinsert') end end)",
                    vec![project.to_string_lossy().into_owned().into(), pip.into()],
                );
                None
            }
            _ => None,
        };
        if let Some(command) = command {
            *self.python_label.borrow_mut() = None;
            self.lua(
                "local dir, cmd = ... vim.cmd('botright split') vim.fn.jobstart(cmd, { term = true, cwd = dir }) vim.cmd('startinsert')",
                vec![project.to_string_lossy().into_owned().into(), command.into()],
            );
        }
        self.area.queue_draw();
    }

    fn start_run(&mut self) {
        let info = self.focused_grid().and_then(|g| self.win_info(g)).cloned().unwrap_or_default();
        let file = (!info.name.is_empty() && info.buftype.is_empty()).then(|| PathBuf::from(&info.name));
        let picked = self.picked_launch(file.as_deref());
        if file.is_none() && picked.is_none() {
            self.notice = Some("run: the focused tile has no file to run".into());
            self.area.queue_draw();
            return;
        }
        if let Ok(mut child) = self.run_child.lock()
            && let Some(mut c) = child.take()
        {
            let _ = c.kill();
        }
        self.rpc.command("if &modified && &buftype == '' | silent write | endif");
        let cwd = if self.cwd.is_empty() { None } else { Some(PathBuf::from(&self.cwd)) };
        let out_dir = self.state_file.with_file_name("run");
        let _ = std::fs::create_dir_all(&out_dir);
        let planned = match picked {
            Some(launch) => launch.and_then(|l| vvim_core::run::plan_launch(&l, cwd.as_deref(), &Default::default(), &out_dir, vvim_core::run::on_path)),
            None => vvim_core::run::plan(file.as_deref(), cwd.as_deref(), &Default::default(), &out_dir, vvim_core::run::on_path),
        };
        let plan = match planned {
            Ok(plan) => plan,
            Err(e) => {
                self.notice = Some(format!("run: {e}"));
                self.area.queue_draw();
                return;
            }
        };
        self.run_id += 1;
        let id = self.run_id;
        let command = plan.steps.iter().map(|s| s.join(" ")).collect::<Vec<_>>().join(" && ");
        self.popup = Some(popup::Popup::Run(popup::Run {
            id,
            file: plan.label.clone(),
            command,
            cwd: plan.cwd.clone(),
            lines: Vec::new(),
            dropped: 0,
            exit: None,
            started: Instant::now(),
            took: None,
            top: 0,
            follow: true,
        }));
        let child_slot = self.run_child.clone();
        std::thread::spawn(move || run_plan(id, plan, child_slot));
        self.area.queue_draw();
    }

    /// The workspace folder's `.vscode/launch.json` configs that can be launched.
    fn launch_configs(&self) -> Result<Vec<vvim_core::launch::Launch>, String> {
        let file = Path::new(&self.cwd).join(".vscode/launch.json");
        let text = std::fs::read_to_string(&file).map_err(|_| "no .vscode/launch.json in this workspace's folder".to_string())?;
        let (used, skipped) = vvim_core::launch::from_vscode(&text)?;
        if used.is_empty() {
            return Err(format!("launch.json has nothing to launch (attach, module or no program: {})", skipped.join(", ")));
        }
        Ok(used)
    }

    /// The config Alt+L picked for this workspace, resolved for `file`; `None`: the file itself.
    fn picked_launch(&self, file: Option<&Path>) -> Option<Result<vvim_core::launch::Resolved, String>> {
        let name = self.launch_pick.get(&self.ws().tab)?;
        let folder = (!self.cwd.is_empty()).then(|| Path::new(&self.cwd));
        let launch = self.launch_configs().and_then(|c| c.into_iter().find(|l| &l.name == name).ok_or_else(|| format!("the launch config \"{name}\" is gone; Alt+L picks another")));
        Some(launch.and_then(|l| l.resolve(&vvim_core::launch::Context { folder, file })))
    }

    /// Alt+L: picks what Alt+R and F5 launch in this workspace (a launch.json config, or
    /// the focused file).
    fn pick_launch(&mut self) {
        let configs = match self.launch_configs() {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(format!("launch: {e}"));
                self.area.queue_draw();
                return;
            }
        };
        let current = self.launch_pick.get(&self.ws().tab).cloned();
        let mark = |on: bool| if on { "● " } else { "   " };
        let mut items = vec![(format!("{}the focused file", mark(current.is_none())), "launch", false)];
        items.extend(configs.iter().map(|l| (format!("{}{} · {}", mark(current.as_deref() == Some(l.name.as_str())), l.name, l.program), "launch", false)));
        self.launch_shown = configs.into_iter().map(|l| l.name).collect();
        let r = self.tiles_area();
        self.popup = Some(popup::Popup::Menu(popup::Menu { items, at: (r.x + r.w / 2.0 - 200.0, r.y + 60.0), selected: 0, path: None }));
        self.area.queue_draw();
    }

    fn launch_chosen(&mut self, index: usize) {
        let tab = self.ws().tab;
        let name = index.checked_sub(1).and_then(|i| self.launch_shown.get(i).cloned());
        self.notice = Some(match &name {
            Some(n) => format!("Alt+R and F5 launch \"{n}\" in this workspace"),
            None => "Alt+R and F5 launch the focused file".into(),
        });
        match name {
            Some(n) => self.launch_pick.insert(tab, n),
            None => self.launch_pick.remove(&tab),
        };
    }

    fn run_event(&mut self, id: u64, event: RunEvent) {
        let shown = matches!(&self.popup, Some(popup::Popup::Run(r)) if r.id == id);
        let run = match (&mut self.popup, &mut self.last_run) {
            (Some(popup::Popup::Run(r)), _) if r.id == id => r,
            (_, Some(r)) if r.id == id => r,
            _ => return,
        };
        match event {
            RunEvent::Line(line, err) => run.push(line, err),
            RunEvent::Failed(e) => {
                run.push(e, true);
                run.exit = Some(-1);
                run.took = Some(run.started.elapsed());
            }
            RunEvent::Exit(code) => {
                run.exit = Some(code);
                run.took = Some(run.started.elapsed());
                let done = format!("ran {} · exit {code} · {}", run.file, popup::millis(run.took.unwrap_or_default()));
                if !shown {
                    self.notice = Some(done);
                }
            }
        }
        self.area.queue_draw();
    }

    /// The tree's right-click menu for `path` (`None`: the empty area under the rows).
    fn open_tree_menu(&mut self, path: Option<PathBuf>, at: (f64, f64)) {
        let item = |l: &str, id: &'static str| (l.to_string(), id, false);
        let sep = || (String::new(), "-", false);
        let items = match path.as_ref().map(|p| p.is_dir()) {
            Some(false) => vec![
                item("open", "open"),
                item("open in a split", "split"),
                item("open in a new workspace", "workspace"),
                sep(),
                item("rename…", "rename"),
                item("move…", "move"),
                item("duplicate", "duplicate"),
                sep(),
                item("copy path", "copy_path"),
                item("copy relative path", "copy_relative"),
                item("terminal here", "terminal"),
                item("show in file manager", "reveal"),
                sep(),
                ("delete (to trash)".into(), "delete", true),
            ],
            Some(true) => vec![
                item("open / close", "open"),
                item("new file…", "new_file"),
                item("new folder…", "new_folder"),
                sep(),
                item("rename…", "rename"),
                item("move…", "move"),
                sep(),
                item("copy path", "copy_path"),
                item("copy relative path", "copy_relative"),
                item("terminal here", "terminal"),
                item("make it this workspace's folder", "cd"),
                item("show in file manager", "reveal"),
                sep(),
                ("delete (to trash)".into(), "delete", true),
            ],
            None => vec![item("new file…", "new_file"), item("new folder…", "new_folder"), item("terminal here", "terminal"), item("show in file manager", "reveal"), sep(), item("refresh", "refresh"), item("collapse all", "collapse")],
        };
        self.tree_focus = true;
        self.popup = Some(popup::Popup::Menu(popup::Menu { items, at, selected: 0, path }));
        self.area.queue_draw();
    }

    fn menu_pick(&mut self, id: &str, path: Option<PathBuf>) {
        let target = path.clone().unwrap_or_else(|| self.tree.root.clone());
        let dir = if target.is_dir() { target.clone() } else { target.parent().map_or_else(|| self.tree.root.clone(), Path::to_path_buf) };
        let shown = target.display().to_string();
        match id {
            "open" => self.tree_open_selected(false),
            "split" => self.tree_open_selected(true),
            "workspace" => self.outcome(popup::Outcome::Open(target, popup::OpenHow::NewWorkspace)),
            "new_file" => self.tree_button(tree::Button::NewFile),
            "new_folder" => self.tree_button(tree::Button::NewFolder),
            "refresh" => self.refresh_tree(true),
            "collapse" => self.tree.collapse_all(),
            "rename" | "move" | "delete" => {
                self.lua(&format!("require('vvim').fs.{id}(...)"), vec![shown.into()]);
                self.tree_focus = false;
            }
            "duplicate" => {
                if let Err(e) = std::fs::copy(&target, duplicate_path(&target)) {
                    self.notice = Some(format!("duplicate: {e}"));
                }
                self.refresh_tree(true);
            }
            "copy_path" | "copy_relative" => {
                let text = if id == "copy_path" { shown } else { target.strip_prefix(&self.tree.root).unwrap_or(&target).display().to_string() };
                WidgetExt::display(&self.window).clipboard().set_text(&text);
                self.notice = Some(format!("copied {text}"));
            }
            "terminal" => {
                self.lua("local d, here = ... if not here then vim.cmd.vsplit() end vim.cmd.lcd(vim.fn.fnameescape(d)) vim.cmd.terminal() vim.cmd.startinsert()", vec![dir.display().to_string().into(), self.on_welcome().into()]);
                self.tree_focus = false;
            }
            "cd" => self.lua("vim.cmd.tcd(vim.fn.fnameescape(...)) vim.t.vvim_nofolder = nil", vec![shown.into()]),
            "reveal" => {
                let uri = gio::File::for_path(&dir).uri();
                if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>) {
                    self.notice = Some(format!("show in file manager: {e}"));
                }
            }
            _ => {}
        }
        self.area.queue_draw();
    }

    /// The file manager (folder or file) or colour picker for a setting; what is picked is set
    /// as if chosen on the settings page (`~/…` under home).
    fn browse(&mut self, key: &'static str, pick: popup::Pick) {
        fn picked(key: &'static str, value: String) {
            with(|a| {
                a.outcome(popup::Outcome::Set(key, Val::Text(value)));
                a.area.queue_draw();
            });
        }
        let title = settings::DEFS.iter().find(|d| d.key == key).map_or(key, |d| d.label);
        if pick == popup::Pick::Color {
            let c = self.settings.color(key);
            let channel = |shift: u32| ((c >> shift) & 0xff) as f32 / 255.0;
            let initial = gdk::RGBA::new(channel(16), channel(8), channel(0), 1.0);
            let dialog = gtk4::ColorDialog::builder().title(title).modal(true).with_alpha(false).build();
            dialog.choose_rgba(Some(&self.window), Some(&initial), gio::Cancellable::NONE, move |chosen| {
                if let Ok(c) = chosen {
                    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    picked(key, format!("#{:02x}{:02x}{:02x}", byte(c.red()), byte(c.green()), byte(c.blue())));
                }
            });
            return;
        }
        let dialog = gtk4::FileDialog::builder().title(title).modal(true).build();
        let start = rice::expand(self.settings.text(key));
        if let Some(dir) = [start.as_path(), start.parent().unwrap_or(Path::new("/"))].into_iter().find(|d| d.is_dir()) {
            dialog.set_initial_folder(Some(&gio::File::for_path(dir)));
        }
        let done = move |file: Result<gio::File, glib::Error>| {
            if let Some(path) = file.ok().and_then(|f| f.path()) {
                let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
                picked(key, path.strip_prefix(&home).map_or_else(|_| path.display().to_string(), |rest| format!("~/{}", rest.display())));
            }
        };
        if pick == popup::Pick::Folder {
            dialog.select_folder(Some(&self.window), gio::Cancellable::NONE, done);
        } else {
            dialog.open(Some(&self.window), gio::Cancellable::NONE, done);
        }
    }

    /// The settings page's share rows: import a rice or a theme, export the user's rice.
    fn share(&mut self, key: &str, source: &str) {
        if source.is_empty() {
            return;
        }
        let config = self.vvim_lua.parent().map(Path::to_path_buf).unwrap_or_default();
        match key {
            "share.import_theme" => match rice::import_theme(source, &config.join("themes")) {
                Ok(name) => {
                    self.refresh_setup_themes();
                    self.outcome(popup::Outcome::Set("theme", Val::Text(name.clone())));
                    self.notice = Some(format!("theme {name} imported and in use"));
                }
                Err(e) => self.notice = Some(e),
            },
            "share.import_vscode" => {
                self.notice = Some("importing from VS Code…".into());
                let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
                let mut dirs: Vec<PathBuf> = vscode::EXTENSION_DIRS.iter().map(|d| home.join(d)).collect();
                let typed = rice::expand(source);
                if !dirs.contains(&typed) {
                    dirs.insert(0, typed);
                }
                let snippets = vscode::USER_SNIPPETS.iter().map(|d| home.join(d)).collect::<Vec<_>>();
                std::thread::spawn(move || {
                    let result = vscode::import(&dirs, &snippets, &config);
                    glib::idle_add_once(move || {
                        with(|a| a.vscode_imported(result));
                    });
                });
            }
            "share.export_rice" => {
                let to = rice::expand(source);
                self.notice = Some(match rice::export(&self.settings.rice_settings(), &config, &to) {
                    Ok(n) => format!("rice exported to {} ({n} files)", to.display()),
                    Err(e) => e,
                });
            }
            "share.import_rice" => {
                self.notice = Some(format!("importing {source}…"));
                let (source, cache) = (source.to_string(), xdg("XDG_DATA_HOME", ".local/share").join("vvim/rices"));
                std::thread::spawn(move || {
                    let result = rice::fetch(&source, &cache).and_then(|dir| rice::install(&dir, &config));
                    glib::idle_add_once(move || {
                        with(|a| a.imported(result));
                    });
                });
            }
            _ => {}
        }
        self.area.queue_draw();
    }

    /// A rice's settings go to state.lua (keys vvim.lua sets stay as they are).
    fn imported(&mut self, result: Result<rice::Imported, String>) {
        let done = match result {
            Ok(done) => done,
            Err(e) => {
                self.notice = Some(e);
                self.area.queue_draw();
                return;
            }
        };
        let mut skipped = Vec::new();
        for (key, value) in &done.settings {
            if key.starts_with("share.") || !self.save_state(key, Val::Text(value.clone())) {
                skipped.push(key.as_str());
            }
        }
        self.refresh_setup_themes();
        self.apply_settings(self.settings.clone());
        let mut notice = format!("rice imported: {} settings, {} files · restart VVIM for its plugins", done.settings.len() - skipped.len(), done.copied);
        if !done.kept.is_empty() {
            notice.push_str(&format!(" · kept yours: {}", done.kept.join(", ")));
        }
        if !skipped.is_empty() {
            notice.push_str(&format!(" · not applied (locked or unknown): {}", skipped.join(", ")));
        }
        self.notice = Some(notice);
        self.area.queue_draw();
    }

    fn vscode_imported(&mut self, result: Result<vscode::Report, String>) {
        let r = match result {
            Ok(r) => r,
            Err(e) => {
                self.notice = Some(e);
                self.area.queue_draw();
                return;
            }
        };
        self.refresh_setup_themes();
        let mut parts = vec![format!("VS Code: {} themes (Alt+T, vscode-…)", r.themes.len()), format!("{} snippet files", r.snippets), format!("{} language servers, {} plugins (restart VVIM)", r.servers.len(), r.plugins)];
        if !r.built_in.is_empty() {
            parts.push(format!("{} already built in", r.built_in.len()));
        }
        if r.kept_plugin_file {
            parts.push("lua/plugins/vscode.lua is yours, left as it was".into());
        }
        if !r.unmatched.is_empty() {
            parts.push(format!("no match: {}", r.unmatched.join(", ")));
        }
        self.notice = Some(parts.join(" · "));
        self.area.queue_draw();
    }

    /// An open settings page steps through the themes that exist now.
    fn refresh_setup_themes(&mut self) {
        let themes = themes::all(&self.vvim_lua.with_file_name("themes"));
        if let Some(popup::Popup::Settings(page)) = &mut self.popup {
            page.themes = themes;
        }
    }

    /// Writes one choice to state.lua (unless vvim.lua locks it).
    /// Sets and saves a setting; false when it is locked or not a valid value.
    /// Ctrl+Shift+B: ad blocking off (or back on) for the current tab's site, which reloads.
    fn site_adblock(&mut self) {
        let Some(site) = self.browser.site() else { return };
        let value = self.settings.toggle_listed("browser.adblock_off", &site);
        if !self.save_state("browser.adblock_off", value) {
            self.notice = Some("browser.adblock_off is set in vvim.lua".into());
            return;
        }
        self.apply_settings(self.settings.clone());
        let on = self.settings.listed_on("browser.adblock_off", &site);
        self.notice = Some(format!("ad blocking {} on {site}", if on { "on" } else { "off" }));
        self.browser.reload();
    }

    fn save_state(&mut self, key: &str, value: Val) -> bool {
        let Some(text) = self.settings.set_state(key, value) else { return false };
        if let Err(e) = save_file(&self.state_file, text) {
            self.notice = Some(format!("vvim: cannot save {}: {e}", self.state_file.display()));
        }
        true
    }

    /// Re-reads the folder now and git status on a thread (`force`: even when shown
    /// less than a second ago).
    fn refresh_tree(&mut self, force: bool) {
        if !self.tree_shown() || (!force && self.tree_scanned.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.tree_scanned = Instant::now();
        self.tree.rebuild();
        if self.settings.flag("tree.git_marks") {
            let root = self.tree.root.clone();
            std::thread::spawn(move || {
                let marks = tree::git_status(&root);
                glib::idle_add_once(move || {
                    with(|a| {
                        if a.tree.root == root {
                            a.tree.git = marks;
                            a.area.queue_draw();
                        }
                    });
                });
            });
        }
        self.area.queue_draw();
    }

    fn tree_visible_rows(&self) -> usize {
        self.tree_area().map_or(0, |r| tree::visible_rows(&self.settings, r))
    }

    /// Enter / click: a folder opens or closes; a file opens in the focused tile (a split
    /// when `split`, or when that tile is a terminal) and the tiles get the keys again.
    fn tree_open_selected(&mut self, split: bool) {
        let Some(row) = self.tree.selected_row().cloned() else { return };
        if row.dir {
            self.tree.toggle(self.tree.selected);
        } else {
            let open = "local p, split = ... p = vim.fn.fnameescape(p) if split or vim.bo.buftype == 'terminal' then vim.cmd.vsplit(p) else vim.cmd.edit(p) end";
            self.rpc.call("nvim_exec_lua", vec![open.into(), Value::Array(vec![row.path.display().to_string().into(), split.into()])]);
            self.tree_focus = false;
        }
        self.area.queue_draw();
    }

    /// New file / folder ask for a name through Neovim's `vim.ui.input`, so prompt plugins
    /// style it.
    fn tree_button(&mut self, b: tree::Button) {
        let dir = match self.tree.selected_row() {
            Some(r) if r.dir => r.path.clone(),
            Some(r) => r.path.parent().map_or_else(|| self.tree.root.clone(), Path::to_path_buf),
            None => self.tree.root.clone(),
        };
        let ask = |a: &mut App, what: &str, then: &str| {
            let lua = format!(
                "local dir = ... vim.ui.input({{ prompt = '{what}: ', default = dir .. '/', completion = 'file' }}, function(p) if p and p ~= '' and p ~= dir .. '/' then {then} end end)"
            );
            a.rpc.call("nvim_exec_lua", vec![lua.into(), Value::Array(vec![dir.display().to_string().into()])]);
            a.tree_focus = false;
        };
        match b {
            tree::Button::NewFile => ask(self, "new file", "vim.fn.mkdir(vim.fn.fnamemodify(p, ':h'), 'p') vim.cmd.edit(vim.fn.fnameescape(p)) vim.cmd.write()"),
            tree::Button::NewFolder => ask(self, "new folder", "vim.fn.mkdir(p, 'p') vim.cmd.doautocmd('DirChanged')"),
            tree::Button::Refresh => self.refresh_tree(true),
            tree::Button::CollapseAll => self.tree.collapse_all(),
        }
        self.area.queue_draw();
    }

    fn tree_key(&mut self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        let visible = self.tree_visible_rows();
        match key {
            gdk::Key::j | gdk::Key::Down => self.tree.move_by(1),
            gdk::Key::k | gdk::Key::Up => self.tree.move_by(-1),
            gdk::Key::d if ctrl => self.tree.move_by((visible / 2).max(1) as isize),
            gdk::Key::u if ctrl => self.tree.move_by(-((visible / 2).max(1) as isize)),
            gdk::Key::g => self.tree.selected = 0,
            gdk::Key::G => self.tree.move_by(isize::MAX / 2),
            gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::l | gdk::Key::o | gdk::Key::Right => self.tree_open_selected(false),
            gdk::Key::v => self.tree_open_selected(true),
            gdk::Key::h | gdk::Key::Left => self.tree.collapse(),
            gdk::Key::a => self.tree_button(tree::Button::NewFile),
            gdk::Key::A => self.tree_button(tree::Button::NewFolder),
            gdk::Key::r | gdk::Key::R => self.tree_button(tree::Button::Refresh),
            gdk::Key::W => self.tree.collapse_all(),
            gdk::Key::m => {
                let path = self.tree.selected_row().map(|r| r.path.clone());
                let at = self.tree_area().map_or((0.0, 0.0), |r| (r.x + 60.0, r.y + self.settings.num("tree.header_height") + (self.tree.selected.saturating_sub(self.tree.top) + 1) as f64 * self.settings.num("tree.row_height")));
                self.open_tree_menu(path, at);
            }
            gdk::Key::Escape | gdk::Key::q => self.tree_focus = false,
            _ => return true,
        }
        self.tree.scroll_to_selected(visible);
        self.area.queue_draw();
        true
    }

    /// A mouse press: popups first, then the tree's right-click menu, the chrome, tiles.
    fn press(&mut self, button: &'static str, x: f64, y: f64, state: gdk::ModifierType) {
        let inside = |r: &Rect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        if self.popup.is_some() {
            // Last match first: a row's control is listed after the row.
            let found = self.popup_hits.iter().rev().find(|(r, _)| inside(r)).copied();
            let hit = found.map(|(_, h)| h);
            if let Some(popup::Popup::Rebind(r)) = &mut self.popup {
                if let Some(PopupHit::Item(i)) = hit {
                    let step = r.button(i);
                    self.rebind_step(step);
                }
                return;
            }
            let outcome = match (hit, &mut self.popup) {
                (Some(PopupHit::Setting(h)), Some(popup::Popup::Settings(p))) => {
                    let r = found.map_or(Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, |(r, _)| r);
                    p.click(&self.settings, h, (x - r.x, r.w))
                }
                (Some(PopupHit::FileRow(i)), Some(popup::Popup::Files(f))) => f.click_row(i),
                (Some(PopupHit::FileRow(i)), Some(popup::Popup::Folder(f))) => f.click_row(i),
                (Some(PopupHit::Run(b)), Some(popup::Popup::Run(r))) => r.button(b),
                (Some(PopupHit::Item(i)), Some(popup::Popup::Menu(m))) => {
                    m.selected = i;
                    popup::Outcome::Pick(m.items[i].1)
                }
                (Some(PopupHit::Item(i)), Some(popup::Popup::Themes(t))) => t.click(i),
                (Some(PopupHit::Item(i)), Some(popup::Popup::Variables(v))) => v.click(i),
                (Some(PopupHit::Item(i)), Some(popup::Popup::Unsaved(_))) => popup::Unsaved::button(i),
                (Some(PopupHit::Item(i)), Some(popup::Popup::Tests)) => {
                    if let Some(t) = self.tests.as_mut() {
                        t.select(i);
                    }
                    popup::Outcome::Keep
                }
                (None, Some(popup::Popup::Menu(_) | popup::Popup::Themes(_))) => popup::Outcome::Close,
                _ => popup::Outcome::Keep,
            };
            self.outcome(outcome);
        } else if self.browser.on {
            if let Some(hit) = chrome::hit_at(&self.hits, x, y) {
                self.click(hit);
            }
        } else if button == "right" && self.tree_area().is_some_and(|r| inside(&r)) {
            let path = match chrome::hit_at(&self.hits, x, y) {
                Some(chrome::Hit::Tree(tree::Hit::Row(i))) => {
                    self.tree.selected = i;
                    self.tree.rows.get(i).map(|row| row.path.clone())
                }
                _ => None,
            };
            self.open_tree_menu(path, (x, y));
        } else if button == "left" && self.tree_edge_at(x, y) {
            self.tile_drag = Some(TileDrag::Tree);
        } else if let Some(hit) = chrome::hit_at(&self.hits, x, y) {
            self.click(hit);
        } else if button == "left"
            && let Some((tile, vertical)) = self.border_at(x, y)
        {
            self.tile_drag = Some(TileDrag::Border { tile, vertical });
        } else if button == "left"
            && state.contains(gdk::ModifierType::ALT_MASK)
            && let Some(tile) = self.tile_at(x, y)
        {
            self.tile_drag = Some(TileDrag::Move { tile });
        } else if button == "left" && self.pdf_at(x, y).is_some() && self.pdfs.press(x, y) {
            self.tree_focus = false;
            self.area.queue_draw();
        } else if let Some(at) = self.cell_at(x, y) {
            self.tree_focus = false;
            self.held = Some((button, at.0));
            self.mouse(button, "press", state, at);
        }
    }

    /// The mouse wheel at `(x, y)`, `dy` notches down (negative: up).
    fn wheel(&mut self, x: f64, y: f64, dy: f64, state: gdk::ModifierType) {
        if let Some(popup::Popup::Settings(p)) = &mut self.popup
            && p.sections_box.is_some_and(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
        {
            p.wheel_sections(dy.signum() as isize * (dy.abs().round() as isize).max(1));
            self.area.queue_draw();
        } else if self.popup.is_some() {
            // A popup takes the wheel as Down/Up, so the tiles under it stay put.
            let key = if dy > 0.0 { gdk::Key::Down } else { gdk::Key::Up };
            for _ in 0..(dy.abs().round() as usize).max(1) {
                self.popup_key(key, gdk::ModifierType::empty());
            }
        } else if let Some(r) = self.tree_area().filter(|r| x < r.x + r.w && y >= r.y) {
            let rows = tree::visible_rows(&self.settings, r);
            let max = self.tree.rows.len().saturating_sub(rows);
            self.tree.top = self.tree.top.saturating_add_signed(dy.round() as isize * 3).min(max);
            self.area.queue_draw();
        } else if self.debug_area().is_some_and(|r| x >= r.x && y >= r.y) {
            let over = match chrome::hit_at(&self.hits, x, y) {
                Some(chrome::Hit::Debug(h)) => Some(h),
                _ => None,
            };
            self.debug_wheel(over, dy.round() as isize * 3);
        } else if let Some((win, ..)) = self.pdf_at(x, y) {
            self.pdfs.wheel(win, dy * 4.0 * self.painter.cell.1, state.contains(gdk::ModifierType::SHIFT_MASK));
            self.area.queue_draw();
        } else if let Some(at) = self.cell_at(x, y) {
            for _ in 0..(dy.abs().round() as usize).max(1) {
                self.mouse("wheel", if dy > 0.0 { "down" } else { "up" }, state, at);
            }
        }
    }

    /// The left button let go over a PDF press: a click moves the cursor, a drag selects
    /// (into the primary selection, for middle-click paste). `false`: no PDF press was on.
    fn pdf_release(&mut self) -> bool {
        let Some(done) = self.pdfs.release() else { return false };
        match done {
            pdf::Released::Click(win, page, frac) => self.lua("require('vvim').pdf_goto(...)", vec![win.into(), (page as u64).into(), frac.into()]),
            pdf::Released::Selected(text) => {
                WidgetExt::display(&self.window).primary_clipboard().set_text(&text);
                self.notice = Some("selected: Alt+C copies it".into());
            }
        }
        self.area.queue_draw();
        true
    }

    /// The focused tile shows the welcome: a new terminal takes its place.
    fn on_welcome(&self) -> bool {
        self.settings.flag("welcome.show") && self.focused_grid().and_then(|g| self.win_info(g)).is_some_and(|i| i.empty)
    }

    /// The focused Neovim window's handle.
    fn focused_win(&self) -> Option<i64> {
        self.focused_grid().and_then(|g| self.screen.wins.get(&g)).and_then(screen::handle_number)
    }

    /// The PDF page under `(x, y)`, unless a floating window is on top of it.
    fn pdf_at(&self, x: f64, y: f64) -> Option<(i64, usize, f64)> {
        self.pdfs.at(x, y).filter(|_| !self.cell_at(x, y).is_some_and(|(grid, ..)| self.screen.floats.contains_key(&grid)))
    }

    /// The grid cell under window point `(x, y)`: floats first (top-most), then tiles.
    fn cell_at(&self, x: f64, y: f64) -> Option<(u64, i64, i64)> {
        let rects: HashMap<u64, Rect> = self.rects().into_iter().collect();
        let (cw, ch) = self.painter.cell;
        let mut floats: Vec<(&u64, i64)> = self.screen.floats.iter().map(|(g, f)| (g, f.z)).collect();
        floats.sort_by_key(|f| (-f.1, std::cmp::Reverse(*f.0)));
        let inside = |grid: u64| {
            let (ox, oy) = self.origin(grid, &rects)?;
            let g = self.screen.grids.get(&grid)?;
            let (col, row) = (((x - ox) / cw).floor() as i64, ((y - oy) / ch).floor() as i64);
            ((0..g.w as i64).contains(&col) && (0..g.h as i64).contains(&row)).then_some((grid, row, col))
        };
        for (&grid, _) in floats {
            if let Some(hit) = inside(grid) {
                return Some(hit);
            }
        }
        let grid = rects.iter().find(|(_, r)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|(g, _)| *g)?;
        let (ox, oy) = self.origin(grid, &rects)?;
        let g = self.screen.grids.get(&grid)?;
        let col = (((x - ox) / cw).floor() as i64).clamp(0, g.w as i64 - 1);
        let row = (((y - oy) / ch).floor() as i64).clamp(0, g.h as i64 - 1);
        Some((grid, row, col))
    }

    /// `tiles.peek_tags`: a strip at each edge of the tiles' area that tiles were scrolled
    /// past (niri's columns, vertical's rows), named after the nearest one.
    fn peeks(&self, cr: &gtk4::cairo::Context, rects: &HashMap<u64, Rect>, focused: Option<u64>) -> Vec<(Rect, chrome::Hit)> {
        const EDGE: f64 = 32.0;
        let a = self.tiles_area();
        let mut hits = Vec::new();
        for side in 0..4 {
            // How far each tile lies past this edge; > 0: at least partly hidden there.
            let past = |r: &Rect| match side {
                0 => a.x - r.x,
                1 => r.x + r.w - (a.x + a.w),
                2 => a.y - r.y,
                _ => r.y + r.h - (a.y + a.h),
            };
            let mut hidden: Vec<(u64, f64)> = rects.iter().filter(|(g, r)| Some(**g) != focused && past(r) > 0.5).map(|(g, r)| (*g, past(r))).collect();
            hidden.sort_by(|p, q| p.1.total_cmp(&q.1));
            let Some(&(grid, _)) = hidden.first() else { continue };
            // The strip covers what peeks in of that tile (`tiles.peek`), at least EDGE.
            let r = rects[&grid];
            let size = |shown: f64, whole: f64| shown.clamp(EDGE, (whole / 4.0).max(EDGE));
            let strip = match side {
                0 => Rect { w: size(r.x + r.w - a.x, a.w), ..a },
                1 => {
                    let w = size(a.x + a.w - r.x, a.w);
                    Rect { x: a.x + a.w - w, w, ..a }
                }
                2 => Rect { h: size(r.y + r.h - a.y, a.h), ..a },
                _ => {
                    let h = size(a.y + a.h - r.y, a.h);
                    Rect { y: a.y + a.h - h, h, ..a }
                }
            };
            let name = self.win_info(grid).map(Self::tag).unwrap_or_default();
            chrome::peek(cr, &self.settings, strip, &name, hidden.len() - 1);
            hits.push((strip, chrome::Hit::Peek(grid)));
        }
        hits
    }

    /// The current workspace's tiles by id.
    fn tile_rects(&self) -> Vec<(TileId, Rect)> {
        let l = &self.ws().layout;
        l.layout(self.tiles_area(), self.gap(), l.scroll())
    }

    fn tile_at(&self, x: f64, y: f64) -> Option<TileId> {
        self.tile_rects().into_iter().find(|(_, r)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|(id, _)| id)
    }

    /// The tile whose right (`true`) or bottom edge is a gap to another tile, within a few
    /// px of `(x, y)`: what a drag there resizes.
    fn border_at(&self, x: f64, y: f64) -> Option<(TileId, bool)> {
        let tiles = self.tile_rects();
        let gap = self.gap();
        let near = 4.0 + gap / 2.0;
        tiles.iter().find_map(|(id, r)| {
            let (right, bottom) = (r.x + r.w, r.y + r.h);
            let others = || tiles.iter().filter(move |(o, _)| o != id).map(|(_, o)| o);
            if (x - right).abs() <= near && y >= r.y && y < bottom && others().any(|o| (o.x - right).abs() <= gap + 1.0 && y >= o.y && y < o.y + o.h) {
                return Some((*id, true));
            }
            if (y - bottom).abs() <= near && x >= r.x && x < right && others().any(|o| (o.y - bottom).abs() <= gap + 1.0 && x >= o.x && x < o.x + o.w) {
                return Some((*id, false));
            }
            None
        })
    }

    /// On the tree's right edge (its 1px line, give or take 4px).
    fn tree_edge_at(&self, x: f64, y: f64) -> bool {
        self.tree_area().is_some_and(|r| (x - r.x - r.w).abs() <= 4.0 && y >= r.y && y < r.y + r.h)
    }

    /// The tree's edge dragged to `x`: its width, within the setting's range.
    fn drag_tree(&mut self, x: f64) {
        let Some(settings::Kind::Number { min, max }) = settings::DEFS.iter().find(|d| d.key == "tree.width").map(|d| &d.kind) else { return };
        if self.settings.set_num("tree.width", x.round().clamp(*min, *max)) {
            self.relayout();
            self.area.queue_draw();
        } else if self.settings.locked.contains("tree.width") {
            self.notice = Some("tree.width is set in vvim.lua, locked here".into());
        }
    }

    /// Moves the dragged gap toward the pointer: the layouts resize in steps, so each
    /// step is kept only while it brings the edge closer.
    fn drag_border(&mut self, tile: TileId, vertical: bool, x: f64, y: f64) {
        let (area, gap) = (self.tiles_area(), self.gap());
        let target = if vertical { x } else { y };
        let edge = |l: &Layout| l.layout(area, gap, l.scroll()).into_iter().find(|(id, _)| *id == tile).map(|(_, r)| if vertical { r.x + r.w } else { r.y + r.h });
        let current = self.current;
        let layout = &mut self.workspaces[current].layout;
        let before = layout.focused();
        layout.focus(tile, area, gap);
        for _ in 0..400 {
            let Some(now) = edge(layout) else { break };
            let d = match (vertical, target > now) {
                (true, true) => Direction::Right,
                (true, false) => Direction::Left,
                (false, true) => Direction::Down,
                (false, false) => Direction::Up,
            };
            let mut next = layout.clone();
            next.nudge_focused(d, area, gap);
            match edge(&next) {
                Some(e) if (target - e).abs() < (target - now).abs() => *layout = next,
                _ => break,
            }
        }
        if let Some(id) = before {
            layout.focus(id, area, gap);
        }
        self.relayout();
    }

    /// Alt+drag's drop: the tile moves step by step until it sits under the pointer.
    fn drop_tile(&mut self, tile: TileId, x: f64, y: f64) {
        let (area, gap) = (self.tiles_area(), self.gap());
        let rect = |l: &Layout| l.layout(area, gap, l.scroll()).into_iter().find(|(id, _)| *id == tile).map(|(_, r)| r);
        let current = self.current;
        let layout = &mut self.workspaces[current].layout;
        layout.focus(tile, area, gap);
        for _ in 0..12 {
            let Some(r) = rect(layout) else { break };
            if x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h {
                break;
            }
            let (dx, dy) = (x - (r.x + r.w / 2.0), y - (r.y + r.h / 2.0));
            let d = match (dx.abs() > dy.abs(), dx > 0.0, dy > 0.0) {
                (true, true, _) => Direction::Right,
                (true, false, _) => Direction::Left,
                (false, _, true) => Direction::Down,
                (false, _, false) => Direction::Up,
            };
            let mut next = layout.clone();
            next.move_focused(d, area, gap);
            if rect(&next) == Some(r) {
                break;
            }
            *layout = next;
        }
        if let Some(handle) = self.focused_grid().and_then(|g| self.screen.wins.get(&g)).cloned() {
            self.rpc.call("nvim_set_current_win", vec![handle]);
        }
        self.relayout();
    }

    fn mouse(&mut self, button: &str, action: &str, state: gdk::ModifierType, at: (u64, i64, i64)) {
        let mut mods = String::new();
        for (mask, m) in [(gdk::ModifierType::CONTROL_MASK, "C"), (gdk::ModifierType::SHIFT_MASK, "S"), (gdk::ModifierType::ALT_MASK, "A")] {
            if state.contains(mask) {
                mods.push_str(m);
            }
        }
        let (grid, row, col) = at;
        self.rpc.call("nvim_input_mouse", vec![button.into(), action.into(), mods.into(), grid.into(), row.into(), col.into()]);
    }

    fn click(&mut self, hit: chrome::Hit) {
        match hit {
            chrome::Hit::Workspace(i) => self.action(&format!("workspace_{}", i + 1)),
            chrome::Hit::NewWorkspace => self.action("new_workspace"),
            chrome::Hit::Peek(grid) => {
                if let Some(handle) = self.screen.wins.get(&grid).cloned() {
                    self.rpc.call("nvim_set_current_win", vec![handle]);
                }
            }
            chrome::Hit::CloseTile(grid) => {
                if let Some(handle) = self.screen.wins.get(&grid).cloned() {
                    self.rpc.call("nvim_set_current_win", vec![handle]);
                    self.action("close");
                }
            }
            chrome::Hit::Palette => self.action("themes"),
            chrome::Hit::Python => self.action("python"),
            chrome::Hit::Settings => self.action("settings"),
            chrome::Hit::TreeToggle if self.browser.on => self.action("toggle_tree"),
            chrome::Hit::TreeToggle => {
                self.tree_open = Some(!self.tree_shown());
                self.tree_focus = self.tree_shown();
                self.save_state("tree.open", Val::Bool(self.tree_shown()));
                self.refresh_tree(true);
                self.relayout();
            }
            chrome::Hit::Tree(tree::Hit::Row(i)) => {
                self.tree_focus = true;
                self.tree.selected = i;
                self.tree_open_selected(false);
            }
            chrome::Hit::Tree(tree::Hit::Button(b)) => self.tree_button(b),
            chrome::Hit::Debug(h) => self.debug_click(h),
            chrome::Hit::Web(h) => {
                let (b, s) = (&mut self.browser, &self.settings);
                match h {
                    browser::Hit::Tab(i) => b.select(s, i),
                    browser::Hit::Close(i) => b.close(s, i),
                    browser::Hit::New => b.new_tab(s),
                    browser::Hit::Address => b.edit_address(),
                    browser::Hit::Back => b.back(),
                    browser::Hit::Forward => b.forward(),
                    browser::Hit::Reload => b.reload(),
                }
                self.area.queue_draw();
            }
        }
    }
}

fn send_run(id: u64, event: RunEvent) {
    // RunEvent is plain data (String, i32): safe to hand to the main loop.
    let event = std::sync::Mutex::new(Some(event));
    glib::idle_add_once(move || {
        if let Some(e) = event.lock().ok().and_then(|mut e| e.take()) {
            with(|a| a.run_event(id, e));
        }
    });
}

/// A Python as the statusline and the environment menu name it: a virtualenv by its folder
/// (relative to the workspace when inside it), else its path.
fn python_name(python: &Path, cwd: &Path) -> String {
    let path = vvim_core::python::venv_of(python).unwrap_or_else(|| python.to_path_buf());
    match path.strip_prefix(cwd).ok().filter(|p| !p.as_os_str().is_empty()) {
        Some(p) => p.display().to_string(),
        None if path.is_absolute() => popup::short_path(&path),
        None => path.display().to_string(),
    }
}

/// Runs a plan's steps in order (a failing step stops the rest), streaming lines.
fn run_plan(id: u64, plan: vvim_core::run::Plan, slot: std::sync::Arc<std::sync::Mutex<Option<std::process::Child>>>) {
    use std::io::BufRead;
    let mut code = 0;
    for step in &plan.steps {
        let Some((program, args)) = step.split_first() else { continue };
        let spawned = std::process::Command::new(program).args(args).current_dir(&plan.cwd).envs(plan.env.iter().cloned()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn();
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => return send_run(id, RunEvent::Failed(format!("{program}: {e}"))),
        };
        let (out, err) = (child.stdout.take(), child.stderr.take());
        if let Ok(mut s) = slot.lock() {
            *s = Some(child);
        }
        let errors = std::thread::spawn(move || {
            for line in std::io::BufReader::new(err.expect("piped")).lines().map_while(Result::ok) {
                send_run(id, RunEvent::Line(vvim_core::run::strip_ansi(&line), true));
            }
        });
        for line in std::io::BufReader::new(out.expect("piped")).lines().map_while(Result::ok) {
            send_run(id, RunEvent::Line(vvim_core::run::strip_ansi(&line), false));
        }
        let _ = errors.join();
        let status = slot.lock().ok().and_then(|mut s| s.take()).and_then(|mut c| c.wait().ok());
        code = status.map_or(-1, |s| s.code().unwrap_or(-1));
        if code != 0 {
            break;
        }
    }
    send_run(id, RunEvent::Exit(code));
}

/// Clicks on the chrome run its actions; on tiles they go to Neovim (`mouse=a`), as do
/// drags and the wheel.
fn connect_mouse(area: &gtk4::DrawingArea) {
    let click = gtk4::GestureClick::new();
    click.set_button(0);
    click.connect_pressed(|g, _, x, y| {
        let button = match g.current_button() {
            3 => "right",
            2 => "middle",
            _ => "left",
        };
        let state = g.current_event_state();
        with(|a| a.press(button, x, y, state));
    });
    click.connect_released(|g, _, x, y| {
        let state = g.current_event_state();
        with(|a| {
            if let Some(drag) = a.tile_drag.take() {
                match drag {
                    TileDrag::Move { tile } => a.drop_tile(tile, x, y),
                    TileDrag::Tree => {
                        a.save_state("tree.width", Val::Num(a.settings.num("tree.width")));
                    }
                    TileDrag::Border { .. } => {}
                }
            } else if a.pdf_release() {
            } else if let Some((button, _)) = a.held.take()
                && let Some(at) = a.cell_at(x, y)
            {
                a.mouse(button, "release", state, at);
            }
        });
    });
    area.add_controller(click);
    let motion = gtk4::EventControllerMotion::new();
    motion.connect_motion(|m, x, y| {
        let state = m.current_event_state();
        with(|a| {
            a.pointer = (x, y);
            let shape = match a.tile_drag {
                Some(TileDrag::Border { tile, vertical }) => {
                    a.drag_border(tile, vertical, x, y);
                    Some(if vertical { "col-resize" } else { "row-resize" })
                }
                Some(TileDrag::Move { .. }) => Some("grabbing"),
                Some(TileDrag::Tree) => {
                    a.drag_tree(x);
                    Some("col-resize")
                }
                None if a.popup.is_none() && !a.browser.on && a.tree_edge_at(x, y) => Some("col-resize"),
                None if a.popup.is_none() => a.border_at(x, y).map(|(_, v)| if v { "col-resize" } else { "row-resize" }),
                None => None,
            };
            if shape != a.pointer_shape {
                a.pointer_shape = shape;
                a.area.set_cursor_from_name(shape);
            }
            if a.pdfs.motion(x, y) {
                a.area.queue_draw();
            }
            if let Some((button, grid)) = a.held
                && let Some(at) = a.cell_at(x, y).filter(|at| at.0 == grid)
            {
                a.mouse(button, "drag", state, at);
            }
        });
    });
    area.add_controller(motion);
    let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL | gtk4::EventControllerScrollFlags::DISCRETE);
    scroll.connect_scroll(|s, _, dy| {
        let state = s.current_event_state();
        with(|a| a.wheel(a.pointer.0, a.pointer.1, dy, state));
        glib::Propagation::Stop
    });
    area.add_controller(scroll);
}

/// Omarchy switches theme by relinking `~/.local/state/omarchy/current/theme`; while
/// `theme.omarchy` is on, VVIM re-applies it.
fn watch_omarchy() -> Option<gio::FileMonitor> {
    let dir = PathBuf::from(std::env::var_os("HOME")?).join(".local/state/omarchy/current");
    if !dir.is_dir() {
        return None;
    }
    let monitor = gio::File::for_path(&dir).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, None::<&gio::Cancellable>).ok()?;
    let pending: std::rc::Rc<std::cell::Cell<bool>> = Default::default();
    monitor.connect_changed(move |_, _, _, _| {
        if pending.replace(true) {
            return;
        }
        let pending = pending.clone();
        // One switch touches several files: apply once they settle.
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            pending.set(false);
            with(|a| {
                if a.settings.flag("theme.omarchy") {
                    a.rpc.call("nvim_exec_lua", vec!["local ok, d = pcall(require, 'vvim.distro') if ok then d.apply_omarchy() end".into(), Value::Array(vec![])]);
                    a.apply_settings(a.settings.clone());
                }
            });
        });
    });
    Some(monitor)
}

/// `window.opaque`: Omarchy tags every window `default-opacity` (0.985 / 0.96, blurred by
/// Hyprland); VVIM drops that tag from its own window and asks for an opaque, unblurred
/// one, as Omarchy does for video apps. Off puts them back. Nothing outside Hyprland.
fn hyprland_opaque(on: bool) {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return;
    }
    let window = format!("pid:{}", std::process::id());
    let (tag, flag) = if on { ("-default-opacity", "1") } else { ("+default-opacity", "0") };
    std::thread::spawn(move || {
        // The window must be mapped before Hyprland can find it.
        std::thread::sleep(Duration::from_millis(300));
        let run = |arg: String| std::process::Command::new("hyprctl").arg("dispatch").arg(arg).output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok").unwrap_or(false);
        // Hyprland 0.55+ (Lua config), then the older dispatcher form.
        let lua = run(format!("hl.dsp.window.tag({{ tag = \"{tag}\", window = \"{window}\" }})"));
        for prop in ["opaque", "no_blur"] {
            if lua {
                run(format!("hl.dsp.window.set_prop({{ prop = \"{prop}\", value = \"{flag}\", window = \"{window}\" }})"));
            } else {
                let _ = std::process::Command::new("hyprctl").args(["dispatch", "setprop", &window, &prop.replace('_', ""), flag]).output();
            }
        }
        if !lua {
            let _ = std::process::Command::new("hyprctl").args(["dispatch", "tagwindow", tag, &window]).output();
        }
    });
}

/// Writes `text` to `path` whole or not at all: a temporary file renamed over it, so a crash
/// mid-write never leaves a cut-off settings file. A symlinked file (dotfiles) stays a link.
pub(crate) fn save_file(path: &Path, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_file_name(format!("{}.tmp", path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &path)
}

/// `name copy.ext`, then `name copy 2.ext`… beside `path`.
fn duplicate_path(path: &Path) -> PathBuf {
    let stem = path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..).map(|n| path.with_file_name(if n == 1 { format!("{stem} copy{ext}") } else { format!("{stem} copy {n}{ext}") })).find(|p| !p.exists()).expect("some name is free")
}

/// Writes the starter init.lua and vvim.lua if they don't exist yet; never overwrites.
/// Writes the config templates that are missing; true when vvim.lua is new (a first
/// start: the setup popup shows).
fn first_start(vvim_lua: &Path) -> bool {
    let Some(dir) = vvim_lua.parent() else { return false };
    let new = !vvim_lua.exists();
    let files = [(dir.join("init.lua"), INIT_TEMPLATE.to_string()), (vvim_lua.to_path_buf(), settings::template())];
    for (path, text) in files {
        if path.exists() {
            continue;
        }
        let written = std::fs::create_dir_all(dir).and_then(|_| std::fs::OpenOptions::new().write(true).create_new(true).open(&path)).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
        if let Err(e) = written {
            eprintln!("vvim: cannot write {}: {e}", path.display());
        }
    }
    new && vvim_lua.exists()
}

/// `background` and `foreground` from Omarchy's current `colors.toml`.
fn omarchy_colours() -> Option<(u32, u32)> {
    // Omarchy keeps its state in ~/.local/state whatever XDG_STATE_HOME says.
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let text = std::fs::read_to_string(home.join(".local/state/omarchy/current/theme/colors.toml")).ok()?;
    let get = |key: &str| {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == key).then(|| settings::rgb(v.trim().trim_matches('"')))?
        })
    };
    Some((get("foreground")?, get("background")?))
}

/// A page's news, delivered once VVIM is free (`browser::later`).
fn browser_event(e: browser::Event) {
    with(|a| {
        match a.browser.event(&a.settings, e) {
            Some(browser::Event::Download(file)) => a.notice = Some(format!("downloading to {file}")),
            Some(browser::Event::Notice(text)) => a.notice = Some(text),
            Some(browser::Event::Ask) => a.ask_permission(),
            _ => {}
        }
        a.area.queue_draw();
    });
}

fn read_config(result: Result<Value, Value>) {
    with(|a| {
        match result {
            Ok(read) => a.apply_read(&read),
            Err(e) => a.notice = Some(format!("vvim: {}", error_text(&e))),
        }
        a.attach();
        if std::mem::take(&mut a.setup) {
            let themes = themes::all(&a.vvim_lua.with_file_name("themes"));
            a.popup = Some(popup::Popup::Settings(popup::SettingsPage::setup(themes, a.plugins.clone())));
        }
    });
}

fn build(app: &gtk4::Application, args: &[String]) {
    let area = gtk4::DrawingArea::new();
    area.set_focusable(true);
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(&area));
    let web = gtk4::Stack::new();
    web.set_visible(false);
    overlay.add_overlay(&web);
    overlay.connect_get_child_position(|_, _| {
        let (x, y, w, h) = WEB_RECT.get();
        Some(gdk::Rectangle::new(x, y, w, h))
    });
    // A click in a page leaves the search bar.
    let page_click = gtk4::GestureClick::new();
    page_click.set_propagation_phase(gtk4::PropagationPhase::Capture);
    page_click.connect_pressed(|_, _, _, _| {
        with(|a| {
            if a.browser.address.take().is_some() {
                a.area.queue_draw();
            }
        });
    });
    web.add_controller(page_click);
    let window = gtk4::ApplicationWindow::builder().application(app).title("VVIM").default_width(1440).default_height(900).child(&overlay).build();
    // VVIM's own Neovim config unless the user picked another (`NVIM_APPNAME=nvim vvim`).
    let appname = std::env::var("NVIM_APPNAME").ok().filter(|a| !a.is_empty()).unwrap_or_else(|| "vvim".into());
    let config = xdg("XDG_CONFIG_HOME", ".config").join("vvim/vvim.lua");
    let fresh = appname == "vvim" && first_start(&config);
    let rpc = match Rpc::spawn(args, &appname, deliver) {
        Ok(rpc) => rpc,
        Err(e) => {
            eprintln!("vvim: cannot start nvim ({e}). VVIM needs Neovim 0.10 or newer on PATH.");
            app.quit();
            return;
        }
    };
    let settings = Settings::default();
    let painter = Painter::new(&area.pango_context(), font(&settings), settings.num("code.line_height"), scale(&area));
    let first = Workspace { tab: 0, layout: Layout::new(layout_kind(settings.text("layout")), 0.5), tiles: HashMap::new() };
    let state_file = xdg("XDG_STATE_HOME", ".local/state").join("vvim/state.lua");
    let state = App {
        rpc,
        screen: Screen::new(),
        settings,
        painter,
        workspaces: vec![first],
        current: 0,
        grid_tile: HashMap::new(),
        splits: HashMap::new(),
        tab_names: Vec::new(),
        wins: HashMap::new(),
        cwd: String::new(),
        quote: None,
        nofolder: false,
        setup: fresh,
        asked: HashMap::new(),
        window: window.clone(),
        area: area.clone(),
        // shortcut: each bar frame redraws the whole window, not just the statusline; redraw only the bar if playback shows up in CPU use.
        visualizer: audio::Visualizer::new({
            let area = area.clone();
            std::rc::Rc::new(move || area.queue_draw())
        }),
        size: (1440.0, 900.0),
        attached: false,
        rows: (1, 0),
        plugins: Vec::new(),
        plots: HashMap::new(),
        pdfs: pdf::Pdfs::default(),
        pngs: HashMap::new(),
        cell_sent: (0.0, 0.0),
        rel_sent: None,
        modeless_sent: None,
        styles_sent: None,
        debug: debug::Debug::default(),
        launch_pick: HashMap::new(),
        launch_shown: Vec::new(),
        kernel_shown: None,
        python_shown: None,
        python_label: Default::default(),
        tests: None,
        test_generation: 0,
        gliding: false,
        notice: None,
        hits: Vec::new(),
        cursor_on: true,
        last_input: Instant::now(),
        pointer: (0.0, 0.0),
        held: None,
        tile_drag: None,
        strokes: Vec::new(),
        stroke_at: Instant::now(),
        cmd_slot: std::cell::Cell::new(None),
        browser_tab: None,
        pointer_shape: None,
        state_file: state_file.clone(),
        vvim_lua: config.clone(),
        _omarchy_watch: watch_omarchy(),
        opaque_told: None,
        tree: tree::Tree::default(),
        browser: browser::Browser::new(web, xdg("XDG_CONFIG_HOME", ".config").join("vvim/web"), state_file.with_file_name("tabs"), xdg("XDG_DATA_HOME", ".local/share").join("vvim/web"), xdg("XDG_CACHE_HOME", ".cache").join("vvim/web"), browser_event),
        tree_open: None,
        tree_focus: false,
        tree_scanned: Instant::now(),
        popup: None,
        popup_hits: Vec::new(),
        run_child: Default::default(),
        run_id: 0,
        last_run: None,
    };
    APP.set(Some(state));

    with(|a| {
        // Before ui_attach Neovim hasn't read init.lua yet, so configs can require("vvim").
        // The runtime needs this channel's id to notify the window; only RPC can ask it.
        a.rpc.request(
            "nvim_get_api_info",
            vec![],
            Some(Box::new(move |info| {
                let channel = info.ok().and_then(|i| i.as_array().and_then(|i| i.first()).and_then(Value::as_u64)).unwrap_or(0);
                with(|a| {
                    let args = Value::Array(vec![channel.into(), config.display().to_string().into(), state_file.display().to_string().into(), DISTRO.into(), THEME.into(), NOTEBOOK.into(), BRIDGE.into()]);
                    a.rpc.call("nvim_exec_lua", vec![RUNTIME.into(), args]);
                    a.rpc.request("nvim_exec_lua", vec!["return require('vvim')._read()".into(), Value::Array(vec![])], Some(Box::new(read_config)));
                });
            })),
        );
    });

    area.set_draw_func(|_, cr, _, _| {
        with(|a| a.draw(cr));
    });
    area.connect_resize(|_, w, h| {
        with(|a| {
            a.size = (w as f64, h as f64);
            a.resize_outer();
            a.relayout();
        });
    });
    // The window's own scale (1.25…) is known once it is shown, and changes with the monitor.
    area.connect_realize(|area| {
        if let Some(surface) = area.native().and_then(|n| n.surface()) {
            surface.connect_scale_notify(|_| with(|a| a.rescale(scale(&a.area))).unwrap_or(()));
        }
        with(|a| a.rescale(scale(&a.area)));
    });
    let keys = gtk4::EventControllerKey::new();
    keys.connect_key_pressed(|_, key, _, state| glib::Propagation::from(with(|a| a.key(key, state)).unwrap_or(false)));
    area.add_controller(keys);
    // Browser mode: VVIM's keys first (Alt binds, the search bar, popups), the rest to the page.
    let web_keys = gtk4::EventControllerKey::new();
    web_keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    web_keys.connect_key_pressed(|_, key, _, state| glib::Propagation::from(with(|a| a.browser.on && { a.note_stroke(key, state); a.web_key(key, state) }).unwrap_or(false)));
    window.add_controller(web_keys);
    connect_mouse(&area);
    // Blink (design 004 §14: about 1 s, none with reduced motion) and the top bar's clock.
    glib::timeout_add_local(Duration::from_millis(530), || {
        with(|a| {
            let animations = gtk4::Settings::default().is_none_or(|s| s.is_gtk_enable_animations());
            if a.settings.flag("cursor.blink") && animations && a.last_input.elapsed() > Duration::from_millis(530) {
                a.cursor_on = !a.cursor_on;
                a.area.queue_draw();
            } else if !a.cursor_on {
                a.cursor_on = true;
                a.area.queue_draw();
            }
            if !a.strokes.is_empty() && a.stroke_at.elapsed() > Duration::from_secs_f64(a.settings.num("keystrokes.seconds")) {
                a.strokes.clear();
                a.area.queue_draw();
            }
            let quote = chrome::quote(&a.settings);
            if quote != a.quote {
                a.quote = quote;
                a.area.queue_draw();
            }
        });
        glib::ControlFlow::Continue
    });
    glib::timeout_add_seconds_local(20, || {
        with(|a| {
            a.area.queue_draw();
            if a.settings.flag("plugins.lazy_load") && a.browser.idle(Duration::from_secs_f64(a.settings.num("plugins.idle_minutes") * 60.0)) {
                a.browser.unload();
            }
        });
        glib::ControlFlow::Continue
    });
    // Closing the window asks about unsaved files in VVIM's popup; Neovim's exit closes it.
    window.connect_close_request(|_| {
        let running = with(|a| {
            let running = a.rpc.running();
            if running {
                a.unsaved(true);
            }
            running
        });
        if running == Some(true) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    window.present();
    area.grab_focus();

    if let Ok(script) = std::env::var("VVIM_SCRIPT") {
        run_script(script.split(';').map(str::to_string).collect());
    }
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("vvim {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--settings") {
        for d in settings::DEFS {
            println!("{:22} = {:16} {} — {}", d.key, d.default, d.label, d.help);
        }
        println!("\nbinds (vvim.bind(mods, key, action)):");
        for (mods, key, action) in settings::DEFAULT_BINDS {
            println!("  {mods:16} {key:8} {action}");
        }
        return glib::ExitCode::SUCCESS;
    }
    let app = gtk4::Application::builder().application_id("dev.vvim.VVIM").flags(gtk4::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| build(app, &args));
    app.connect_shutdown(|_| {
        APP.set(None);
    });
    app.run_with_args(&[] as &[&str])
}

/// What a bound key does while a popup is open.
#[derive(Debug, PartialEq)]
enum InPopup {
    /// The popup gets the key: the browser's Ctrl keys (Ctrl+T in the folder popup, Ctrl+W in a search box).
    Popup,
    /// Runs over the popup: binds that open popups (Alt+R runs again, F8 next failure).
    Run,
    /// Closes the popup, then runs: workspace keys.
    Leave,
    /// Ignored until the popup closes.
    Wait,
}

fn in_popup(action: &str) -> InPopup {
    match action {
        a if a.starts_with("web_") => InPopup::Popup,
        "files" | "keys" | "run" | "test" | "next_failure" => InPopup::Run,
        a if a.starts_with("workspace_") || a == "new_workspace" => InPopup::Leave,
        _ => InPopup::Wait,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn errors_show_vims_message_alone() {
        let e = |s: &str| super::error_text(&rmpv::Value::Array(vec![0.into(), s.into()]));
        assert_eq!(e("Lua: [string \"<nvim>\"]:1: Vim:E472: Command failed\nstack traceback:\n\t[C]: in ?"), "E472: Command failed");
        assert_eq!(e("E492: Not an editor command: x"), "E492: Not an editor command: x");
    }

    #[test]
    fn popups_keep_their_ctrl_keys_and_workspace_keys_leave_them() {
        use super::{InPopup, in_popup};
        assert_eq!(in_popup("web_new_tab"), InPopup::Popup);
        assert_eq!(in_popup("web_close_tab"), InPopup::Popup);
        assert_eq!(in_popup("run"), InPopup::Run);
        assert_eq!(in_popup("workspace_1"), InPopup::Leave);
        assert_eq!(in_popup("new_workspace"), InPopup::Leave);
        assert_eq!(in_popup("toggle_tree"), InPopup::Wait);
        assert_eq!(in_popup("close_workspace"), InPopup::Wait);
    }

    #[test]
    fn save_file_replaces_whole_and_keeps_links() {
        let dir = std::env::temp_dir().join(format!("vvim-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let real = dir.join("dotfiles/state.lua");
        super::save_file(&real, "one").unwrap();
        let link = dir.join("state/state.lua");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        super::save_file(&link, "two").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "two");
        assert!(!dir.join("dotfiles/state.lua.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Saving writes the user's file, so it is checked in a real Neovim (skipped without one).
    #[test]
    fn notebooks_round_trip_through_neovim() {
        if vvim_core::python::which("nvim").is_none() {
            eprintln!("skipped: no nvim on PATH");
            return;
        }
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = std::env::temp_dir().join(format!("vvim-notebook-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let book = dir.join("t.ipynb");
        std::fs::copy(here.join("tests/fixture.ipynb"), &book).unwrap();
        let out = std::process::Command::new("nvim")
            .args(["--headless", "--clean", "-l"])
            .arg(here.join("tests/notebook.lua"))
            .arg(here.join("runtime/notebook.lua"))
            .arg(&book)
            .arg(dir.join("copy.ipynb"))
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}
