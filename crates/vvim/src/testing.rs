// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests (TileIDE's Tests tile as a VVIM popup): `Alt+Shift+R` runs pytest on the test
//! at the cursor, else the focused test file, else everything; the popup lists each
//! test with its result and shows a failure's report. Enter opens where it failed, `F8`
//! (also with the popup closed) goes to the next failure.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use gtk4::cairo::Context;
use gtk4::glib;
use gtk4::prelude::*;
use vvim_core::tiles::Rect;

use crate::popup::{self, Header, Outcome};
use crate::pytest::{self, Event, Report};
use crate::render::rgb;
use crate::settings::Settings;
use crate::{App, with};

pub struct Tests {
    run: Option<pytest::Run>,
    generation: u64,
    /// pytest's folder: tests' files are relative to it.
    dir: PathBuf,
    /// What Alt+Shift+R ran (node ids; empty = everything), for running it again.
    ids: Vec<String>,
    /// Where the Python is looked for (the file's folder, as Alt+R does).
    from: PathBuf,
    tests: Vec<pytest::Test>,
    results: HashMap<String, Report>,
    status: Option<i64>,
    started: Instant,
    took: Option<std::time::Duration>,
    /// Lines pytest printed besides results (collection errors show here).
    output: Vec<String>,
    selected: usize,
    top: usize,
    /// The failure F8 went to last (index into `tests`).
    last_failure: Option<usize>,
}

impl Tests {
    fn failed(&self, i: usize) -> bool {
        self.tests.get(i).and_then(|t| self.results.get(&t.id)).is_some_and(|r| matches!(r.outcome, pytest::Outcome::Failed | pytest::Outcome::Error))
    }

    /// Where test `i` failed (else where it is), as an absolute path and 1-based line.
    fn place(&self, i: usize) -> Option<(PathBuf, u32)> {
        let t = self.tests.get(i)?;
        let (file, line) = self.results.get(&t.id).and_then(|r| r.at.clone()).unwrap_or((t.file.clone(), t.line));
        Some((self.dir.join(file), line))
    }

    /// A click: a test row selects it; design 003's buttons open the failure or run again.
    pub fn click(&mut self, i: usize) -> Outcome {
        match i {
            TESTS_OPEN => self.place(self.selected).map_or(Outcome::Keep, |(path, line)| Outcome::OpenAt(path, line)),
            TESTS_AGAIN => Outcome::TestAgain,
            _ => {
                self.selected = i.min(self.tests.len().saturating_sub(1));
                Outcome::Keep
            }
        }
    }

    pub fn key(&mut self, key: gtk4::gdk::Key, _state: gtk4::gdk::ModifierType) -> Outcome {
        use gtk4::gdk::Key;
        match key {
            Key::j | Key::Down => self.selected = (self.selected + 1).min(self.tests.len().saturating_sub(1)),
            Key::k | Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Return | Key::KP_Enter => {
                if let Some((path, line)) = self.place(self.selected) {
                    return Outcome::OpenAt(path, line);
                }
            }
            Key::r => return Outcome::TestAgain,
            _ => {}
        }
        Outcome::Keep
    }

    /// Header with the counts, the tests on the left (✓ ✗ ○ !), the selected one's
    /// report (or pytest's output) on the right.
    pub fn draw(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        if crate::chrome::popups003(s) {
            return self.draw003(cr, s, dim, r);
        }
        let count = |o: pytest::Outcome| self.results.values().filter(|r| r.outcome == o).count();
        let (passed, failed) = (count(pytest::Outcome::Passed), count(pytest::Outcome::Failed) + count(pytest::Outcome::Error));
        let mut extra = vec![(format!("{passed} passed"), s.color("colors.run_tag"))];
        if failed > 0 {
            extra.push((format!("{failed} failed"), s.color("colors.error")));
        }
        let context = match self.took {
            Some(t) => popup::millis(t),
            None => format!("running {:.1}s", self.started.elapsed().as_secs_f64()),
        };
        let head = Header { tag: "tests", tag_colour: s.color("colors.run_tag"), extra: &extra, context: &context, key: "Alt+Shift+R" };
        let body = popup::shell(cr, s, dim, r, &head, &[("Enter", "go to"), ("F8", "next failure"), ("r", "run again"), ("Esc", "close")]);
        let layout = pangocairo::functions::create_layout(cr);
        let f = popup::font(s, false);
        let code = popup::code_font(s);
        let row = 26.0;
        let list = Rect { w: body.w * 0.45, ..body };
        popup::boxed(cr, s, list, "pytest", Some(&format!("{} tests", self.tests.len())));
        let mut hits = Vec::new();
        {
            let fit = ((list.h - 28.0) / row).max(1.0) as usize;
            if self.selected < self.top {
                self.top = self.selected;
            } else if self.selected >= self.top + fit {
                self.top = self.selected + 1 - fit;
            }
            for (i, t) in self.tests.iter().enumerate().skip(self.top).take(fit) {
                let rr = Rect { x: list.x + 6.0, y: list.y + 14.0 + (i - self.top) as f64 * row, w: list.w - 12.0, h: row };
                if i == self.selected {
                    rgb(cr, s.color("colors.select"));
                    cr.rectangle(rr.x, rr.y, rr.w, rr.h);
                    let _ = cr.fill();
                }
                let (mark, colour) = match self.results.get(&t.id).map(|r| r.outcome) {
                    Some(pytest::Outcome::Passed) => ("✓", s.color("colors.run_tag")),
                    Some(pytest::Outcome::Failed | pytest::Outcome::Error) => ("✗", s.color("colors.error")),
                    Some(pytest::Outcome::Skipped) => ("○", s.color("colors.name_tag")),
                    None => ("·", s.color("colors.name_tag")),
                };
                popup::text(cr, &layout, &f, mark, colour, rr.x + 10.0, (rr.y, rr.h));
                popup::clipped(cr, &layout, &f, &t.id, s.color("colors.fg"), rr.x + 30.0, (rr.y, rr.h), rr.w - 40.0);
                hits.push((rr, i));
            }
        }
        let detail = Rect { x: list.x + list.w + 16.0, w: body.w - list.w - 16.0, ..body };
        let report = self.tests.get(self.selected).and_then(|t| self.results.get(&t.id));
        let (title, text) = match report {
            Some(r) if !r.text.is_empty() => ("failure", r.text.as_str()),
            Some(r) if !r.message.is_empty() => ("result", r.message.as_str()),
            _ => ("output", ""),
        };
        popup::boxed(cr, s, detail, title, None);
        let output = self.output.join("\n");
        let shown = if text.is_empty() { output.as_str() } else { text };
        let lines: Vec<&str> = shown.lines().collect();
        let fit = ((detail.h - 28.0) / 22.0).max(1.0) as usize;
        let from = if text.is_empty() { lines.len().saturating_sub(fit) } else { 0 };
        for (i, l) in lines.iter().skip(from).take(fit).enumerate() {
            popup::clipped(cr, &layout, &code, l, s.color("colors.fg"), detail.x + 14.0, (detail.y + 14.0 + i as f64 * 22.0, 22.0), detail.w - 28.0);
        }
        hits
    }
}

/// Design 003's buttons on the tests page, as row indices no test list reaches.
const TESTS_OPEN: usize = usize::MAX;
const TESTS_AGAIN: usize = usize::MAX - 1;

impl Tests {
    /// Design 003: the counts and "run again" first; the tests grouped by file on the left;
    /// the selected test's report on the right with one action, "open line N".
    fn draw003(&mut self, cr: &Context, s: &Settings, dim: Rect, r: Rect) -> Vec<(Rect, usize)> {
        let count = |o: pytest::Outcome| self.results.values().filter(|r| r.outcome == o).count();
        let (passed, failed, skipped) = (count(pytest::Outcome::Passed), count(pytest::Outcome::Failed) + count(pytest::Outcome::Error), count(pytest::Outcome::Skipped));
        let context = self.dir.strip_prefix(&self.from).ok().filter(|d| !d.as_os_str().is_empty()).map_or_else(|| popup::short_path(&self.dir), |d| format!("{}/", d.display()));
        let head = Header { tag: "tests", tag_colour: s.color("colors.run_tag"), extra: &[], context: &context, key: "Alt+Shift+R" };
        let body = popup::shell(cr, s, dim, r, &head, &[]);
        let layout = pangocairo::functions::create_layout(cr);
        let (f, bold, code) = (popup::font(s, false), popup::font(s, true), popup::code_font(s));
        let muted = s.color("colors.name_tag");
        let mut hits = Vec::new();
        let bw = popup::button003_w(cr, s, "run again", "Alt+Shift+R");
        let again = popup::button003(cr, s, body.x + body.w - bw, body.y + 4.0, "run again", "Alt+Shift+R", true, s.color("colors.on_fill"), popup::boundary(s));
        hits.push((again, TESTS_AGAIN));
        let band = (again.y, again.h);
        let mut x = body.x;
        for (n, word, colour) in [(passed, "passed", s.color("colors.fg")), (failed, "failed", s.color("colors.error")), (skipped, "skipped", s.color("colors.fg"))] {
            if n == 0 && word != "passed" {
                continue;
            }
            x += popup::text(cr, &layout, &bold, &n.to_string(), colour, x, band) + 4.0;
            x += popup::text(cr, &layout, &f, word, if word == "failed" { colour } else { s.color("colors.fg") }, x, band) + 16.0;
        }
        let took = match self.took {
            Some(t) => format!("{:.2} s", t.as_secs_f64()),
            None => format!("running {:.1} s", self.started.elapsed().as_secs_f64()),
        };
        popup::text(cr, &layout, &code, &took, muted, x, band);
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(body.x - 16.0, body.y + 48.0, body.w + 32.0, 1.0);
        let _ = cr.fill();
        let below = Rect { y: body.y + 56.0, h: (body.h - 56.0).max(0.0), ..body };
        let list = Rect { w: below.w * 0.5, ..below };
        self.list003(cr, s, &layout, Rect { y: list.y - 14.0, h: list.h + 14.0, ..list }, &mut hits);
        rgb(cr, s.color("colors.gap"));
        cr.rectangle(list.x + list.w + 4.0, below.y - 8.0, 1.0, below.h + 8.0);
        let _ = cr.fill();
        let detail = Rect { x: list.x + list.w + 20.0, w: below.w - list.w - 20.0, ..below };
        let test = self.tests.get(self.selected);
        let report = test.and_then(|t| self.results.get(&t.id));
        let text = report.map_or("", |r| if r.text.is_empty() { r.message.as_str() } else { r.text.as_str() });
        let mut y = detail.y + 4.0;
        if let (Some(t), Some(r)) = (test, report) {
            let (mark, colour) = match r.outcome {
                pytest::Outcome::Passed => ("✓", s.color("colors.run_tag")),
                pytest::Outcome::Failed | pytest::Outcome::Error => ("×", s.color("colors.error")),
                pytest::Outcome::Skipped => ("⊘", muted),
            };
            popup::text(cr, &layout, &f, mark, colour, detail.x, (y, 26.0));
            let line = self.place(self.selected).map(|(_, l)| format!("line {l}")).unwrap_or_default();
            let lw = popup::width_of(&layout, &code, &line);
            popup::text(cr, &layout, &code, &line, muted, detail.x + detail.w - lw, (y, 26.0));
            let name = t.id.strip_prefix(&format!("{}::", t.file)).unwrap_or(&t.id);
            popup::clipped(cr, &layout, &bold, name, s.color("colors.fg"), detail.x + 20.0, (y, 26.0), detail.w - lw - 32.0);
            y += 34.0;
        }
        let output = self.output.join("\n");
        let shown = if text.is_empty() { output.as_str() } else { text };
        let lines: Vec<&str> = shown.lines().collect();
        let open = report.is_some_and(|r| r.outcome != pytest::Outcome::Passed) && self.place(self.selected).is_some();
        let bottom = detail.y + detail.h - if open { 44.0 } else { 0.0 };
        let fit = ((bottom - y) / 20.0).max(0.0) as usize;
        let from = if text.is_empty() { lines.len().saturating_sub(fit) } else { 0 };
        for (i, l) in lines.iter().skip(from).take(fit).enumerate() {
            // pytest marks the failing line `>` and the error `E`: the error in red.
            let colour = if l.starts_with('E') { s.color("colors.error") } else { s.color("colors.fg") };
            popup::clipped(cr, &layout, &code, l, colour, detail.x, (y + i as f64 * 20.0, 20.0), detail.w);
        }
        if open && let Some((_, n)) = self.place(self.selected) {
            let b = popup::button003(cr, s, detail.x, detail.y + detail.h - 30.0, &format!("open line {n}"), "", false, s.color("colors.fg"), popup::boundary(s));
            hits.push((b, TESTS_OPEN));
        }
        hits
    }

    /// Design 003: tests grouped under their file (a heading row with the file), the test's
    /// own name indented, its time on the right; marks differ in shape, not only colour.
    fn list003(&mut self, cr: &Context, s: &Settings, layout: &gtk4::pango::Layout, list: Rect, hits: &mut Vec<(Rect, usize)>) {
        let (f, code) = (popup::font(s, true), popup::code_font(s));
        let row = 26.0;
        // Display rows: a file heading (None) before each file's first test.
        let mut rows: Vec<(Option<usize>, &str)> = Vec::new();
        for (i, t) in self.tests.iter().enumerate() {
            if rows.last().is_none_or(|(_, file)| *file != t.file) {
                rows.push((None, &t.file));
            }
            rows.push((Some(i), &t.file));
        }
        let fit = ((list.h - 28.0) / row).max(1.0) as usize;
        let at = rows.iter().position(|(i, _)| *i == Some(self.selected)).unwrap_or(0);
        // `top` counts display rows here; keep the selected test's file heading in view when it fits.
        if at < self.top + 1 {
            self.top = at.saturating_sub(1);
        } else if at >= self.top + fit {
            self.top = at + 1 - fit;
        }
        for (n, (i, file)) in rows.iter().enumerate().skip(self.top).take(fit) {
            let rr = Rect { x: list.x + 6.0, y: list.y + 14.0 + (n - self.top) as f64 * row, w: list.w - 12.0, h: row };
            let Some(i) = *i else {
                crate::tree::icon(cr, s, Path::new(file), false, false, rr.x + 14.0, rr.y + row / 2.0);
                popup::clipped(cr, layout, &f, file, s.color("colors.fg"), rr.x + 40.0, (rr.y, rr.h), rr.w - 48.0);
                continue;
            };
            let t = &self.tests[i];
            if i == self.selected {
                crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"), Some(s.color("colors.run_tag")));
            }
            let report = self.results.get(&t.id);
            let (mark, colour) = match report.map(|r| r.outcome) {
                Some(pytest::Outcome::Passed) => ("✓", s.color("colors.run_tag")),
                Some(pytest::Outcome::Failed | pytest::Outcome::Error) => ("✗", s.color("colors.error")),
                Some(pytest::Outcome::Skipped) => ("⊘", s.color("colors.name_tag")),
                None => ("·", s.color("colors.name_tag")),
            };
            popup::text(cr, layout, &popup::font(s, false), mark, colour, rr.x + 40.0, (rr.y, rr.h));
            let name = t.id.strip_prefix(&format!("{}::", t.file)).unwrap_or(&t.id);
            // A narrow list keeps the name and drops the time.
            let took = report.filter(|r| r.outcome != pytest::Outcome::Skipped && rr.w > 300.0).map(|r| popup::millis(std::time::Duration::from_secs_f64(r.seconds))).unwrap_or_default();
            let tw = popup::width_of(layout, &code, &took);
            popup::text(cr, layout, &code, &took, s.color("colors.name_tag"), rr.x + rr.w - 10.0 - tw, (rr.y, rr.h));
            popup::clipped(cr, layout, &code, name, s.color("colors.fg"), rr.x + 60.0, (rr.y, rr.h), rr.w - 82.0 - tw);
            hits.push((rr, i));
        }
    }
}

impl App {
    /// Alt+Shift+R: pytest on the test at the cursor, else the focused test file, else all.
    pub(crate) fn test_start(&mut self) {
        let info = self.focused_grid().and_then(|g| self.win_info(g)).cloned();
        let file = info.filter(|i| i.buftype.is_empty() && !i.name.is_empty()).map(|i| PathBuf::from(i.name));
        let line = self.focused_grid().and_then(|g| self.screen.viewports.get(&g)).map_or(0, |v| v.line as usize);
        let project = if self.cwd.is_empty() { file.as_deref().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from(".")) } else { PathBuf::from(&self.cwd) };
        let dir = pytest::run_dir(file.as_deref(), &project);
        self.rpc.command("silent! wall");
        let ids = match file.as_deref().filter(|f| pytest::is_test_file(f)) {
            Some(f) => {
                let rel = f.strip_prefix(&dir).unwrap_or(f).display().to_string();
                let source = std::fs::read_to_string(f).unwrap_or_default();
                vec![pytest::test_at(&source, line, &rel).unwrap_or(rel)]
            }
            None => Vec::new(),
        };
        let from = file.as_deref().and_then(Path::parent).map_or_else(|| dir.clone(), Path::to_path_buf);
        self.test_run(dir, ids, from);
    }

    fn test_run(&mut self, dir: PathBuf, ids: Vec<String>, from: PathBuf) {
        if let Some(mut old) = self.tests.take().and_then(|t| t.run) {
            old.stop();
        }
        let generation = self.test_generation + 1;
        self.test_generation = generation;
        self.notice = Some("tests: starting pytest…".into());
        self.area.queue_draw();
        // Asking each Python for pytest takes a while: off the main loop.
        let stop = (!self.cwd.is_empty()).then(|| PathBuf::from(&self.cwd));
        std::thread::spawn(move || {
            let pythons = vvim_core::python::candidates(&from, stop.as_deref());
            let found = pythons.iter().find(|p| vvim_core::python::imports(p, "pytest")).cloned().ok_or_else(|| {
                let first = pythons.first().map_or_else(|| "python3".into(), |p| p.display().to_string());
                format!("tests: pytest is not installed for {first} ({first} -m pip install pytest)")
            });
            glib::idle_add_once(move || {
                with(|a| a.test_launch(generation, found, dir, ids, from));
            });
        });
    }

    fn test_launch(&mut self, generation: u64, python: Result<PathBuf, String>, dir: PathBuf, ids: Vec<String>, from: PathBuf) {
        if generation != self.test_generation {
            return;
        }
        let python = match python {
            Ok(p) => p,
            Err(e) => {
                self.notice = Some(e);
                self.area.queue_draw();
                return;
            }
        };
        self.notice = None;
        let deliver = move |e: Event| {
            glib::idle_add_once(move || {
                with(|a| a.test_event(generation, e));
            });
        };
        let run = match pytest::Run::start(&python, &dir, &ids, false, deliver) {
            Ok(r) => Some(r),
            Err(e) => {
                self.notice = Some(format!("tests: {e}"));
                self.area.queue_draw();
                return;
            }
        };
        self.tests = Some(Tests { run, generation, dir, ids, from, tests: Vec::new(), results: HashMap::new(), status: None, started: Instant::now(), took: None, output: Vec::new(), selected: 0, top: 0, last_failure: None });
        self.show(popup::Popup::Tests);
        self.area.queue_draw();
    }

    pub(crate) fn test_again(&mut self) {
        if let Some(t) = &self.tests {
            let (dir, ids, from) = (t.dir.clone(), t.ids.clone(), t.from.clone());
            self.test_run(dir, ids, from);
        }
    }

    fn test_event(&mut self, generation: u64, event: Event) {
        let Some(t) = self.tests.as_mut().filter(|t| t.generation == generation) else { return };
        match event {
            Event::Collected(tests) => t.tests = tests,
            Event::Result(r) => {
                t.results.insert(r.id.clone(), r);
            }
            Event::Finished(status) => {
                t.status = Some(status);
                t.took = Some(t.started.elapsed());
            }
            Event::Output(line) => t.output.push(line),
            Event::Exited => {
                if let Some(run) = t.run.take() {
                    run.finish();
                }
                t.took.get_or_insert_with(|| t.started.elapsed());
                let failed = (0..t.tests.len()).filter(|&i| t.failed(i)).count();
                let summary = format!("tests: {} run · {failed} failed", t.results.len());
                // The first failure is selected, so Enter goes there.
                if let Some(i) = (0..t.tests.len()).find(|&i| t.failed(i)) {
                    t.selected = i;
                }
                if !matches!(self.popup, Some(popup::Popup::Tests)) {
                    self.notice = Some(summary);
                }
            }
        }
        self.area.queue_draw();
    }

    /// F8: the next failed test's place (after the last one F8 went to).
    pub(crate) fn next_failure(&mut self) {
        let Some(t) = self.tests.as_mut() else {
            self.notice = Some("tests: no test run yet (Alt+Shift+R)".into());
            self.area.queue_draw();
            return;
        };
        let n = t.tests.len();
        let start = t.last_failure.map_or(0, |i| i + 1);
        let Some(i) = (0..n).map(|k| (start + k) % n.max(1)).find(|&i| t.failed(i)) else {
            self.notice = Some("tests: no failures".into());
            self.area.queue_draw();
            return;
        };
        t.last_failure = Some(i);
        t.selected = i;
        if let Some((path, line)) = t.place(i) {
            self.popup = None;
            self.open_at(&path, line);
        }
    }

    /// Opens `path` at 1-based `line` in the focused tile.
    pub(crate) fn open_at(&mut self, path: &Path, line: u32) {
        self.lua("local p, l = ... vim.cmd.edit(vim.fn.fnameescape(p)) pcall(vim.api.nvim_win_set_cursor, 0, { l, 0 }) vim.cmd('normal! zz')", vec![path.display().to_string().into(), line.into()]);
        self.area.queue_draw();
    }
}
