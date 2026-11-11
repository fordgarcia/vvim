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

    pub fn select(&mut self, i: usize) {
        self.selected = i.min(self.tests.len().saturating_sub(1));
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
        let fit = ((list.h - 28.0) / row).max(1.0) as usize;
        if self.selected < self.top {
            self.top = self.selected;
        } else if self.selected >= self.top + fit {
            self.top = self.selected + 1 - fit;
        }
        let mut hits = Vec::new();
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
        self.popup = Some(popup::Popup::Tests);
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
