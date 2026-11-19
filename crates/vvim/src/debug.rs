// SPDX-License-Identifier: GPL-3.0-or-later
//! Debugging: TileIDE's debug flow, drawn by VVIM. `F9` toggles a breakpoint (a sign
//! Neovim keeps on its line as the text moves), `F5` builds the focused file with debug
//! info and starts its debugger (or continues), `F10`/`F11`/`Shift+F11` step over/into/
//! out, `Shift+F5` stops (and, once stopped, hides the panel). A panel on the right shows
//! the state, the call stack (click a frame to go there), the variables (click to
//! expand) and the program's output; Neovim marks the paused line. Adapter messages
//! reach the main loop through `glib::idle_add_once`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use gtk4::cairo::Context;
use gtk4::prelude::*;
use gtk4::glib;
use vvim_core::tiles::Rect;
use vvim_dap::{Incoming, Plan, Session, Value as Json, json};

use crate::render::{back_all, rgb};
use crate::settings::Settings;
use crate::{App, with};

type Reply = Box<dyn FnOnce(&mut App, &Json)>;

struct Running {
    session: Session,
    pending: HashMap<i64, Reply>,
    /// The paused thread (`None` while running).
    thread: Option<i64>,
    generation: u64,
}

struct Frame {
    id: i64,
    name: String,
    path: Option<PathBuf>,
    line: u32,
}

struct Var {
    name: String,
    value: String,
    /// > 0: it has children (`variables` request).
    reference: i64,
    depth: usize,
    expanded: bool,
    /// A scope (Locals, Globals), not a variable.
    scope: bool,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tone {
    #[default]
    Plain,
    Paused,
    Failed,
}

#[derive(Default)]
pub struct Debug {
    running: Option<Running>,
    generation: u64,
    /// The panel is on screen (from F5 until Shift+F5 after the session).
    pub shown: bool,
    title: String,
    state: String,
    tone: Tone,
    frames: Vec<Frame>,
    frame: usize,
    vars: Vec<Var>,
    /// First row shown in the call stack and variables boxes (the wheel moves them).
    frames_top: usize,
    vars_top: usize,
    output: String,
    /// Breakpoint lines (1-based) by file, as Neovim reports them.
    breakpoints: BTreeMap<PathBuf, Vec<u32>>,
    /// Debugging a notebook's cells in its kernel: the buffer and the .ipynb.
    notebook: Option<(i64, PathBuf)>,
    /// Its code cells: the file the kernel compiles each as, its first line in the
    /// notebook's buffer (1-based) and how many lines it has.
    cells: Vec<(PathBuf, u32, u32)>,
}

/// A notebook breakpoint or a kernel frame, moved between the notebook's buffer lines and
/// a cell's own file (whose line 1 is the cell's first line).
fn cell_lines(cells: &[(PathBuf, u32, u32)], lines: &[u32]) -> Vec<(PathBuf, Vec<u32>)> {
    cells.iter().map(|(file, first, count)| (file.clone(), lines.iter().filter(|l| (*first..first + count).contains(l)).map(|l| l - first + 1).collect())).collect()
}

fn notebook_line(cells: &[(PathBuf, u32, u32)], file: &Path, line: u32) -> Option<u32> {
    cells.iter().find(|(f, ..)| f == file).map(|(_, first, _)| first + line.saturating_sub(1))
}

/// What a click on the panel landed on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Frame(usize),
    Var(usize),
}

/// Runs `plan`'s build steps (compile with debug info) in its folder; the log either way.
fn build(plan: &Plan) -> Result<String, String> {
    let mut log = String::new();
    for step in &plan.build {
        log += &format!("$ {}\n", step.join(" "));
        let out = std::process::Command::new(&step[0]).args(&step[1..]).current_dir(&plan.cwd).stdin(std::process::Stdio::null()).output().map_err(|e| format!("cannot run {}: {e}", step[0]))?;
        log += &vvim_core::run::strip_ansi(&String::from_utf8_lossy(&out.stderr));
        if !out.status.success() {
            return Err(log + "\nThe build failed; fix the errors above and press F5 again.\n");
        }
    }
    Ok(log)
}

impl App {
    /// The debug keys; `false` for any other action.
    pub(crate) fn debug_action(&mut self, action: &str) -> bool {
        match action {
            "debug_start" => self.debug_start(),
            "debug_stop" if self.debug.running.is_some() => self.debug_stop(),
            "debug_stop" => {
                self.debug.generation += 1;
                self.debug.shown = false;
                self.relayout();
            }
            "breakpoint" => self.lua("require('vvim').breakpoint()", vec![]),
            "debug_over" => self.debug_step("next"),
            "debug_into" => self.debug_step("stepIn"),
            "debug_out" => self.debug_step("stepOut"),
            _ => return false,
        }
        true
    }

    fn debug_paused(&self) -> bool {
        self.debug.running.as_ref().is_some_and(|r| r.thread.is_some())
    }

    fn debug_state(&mut self, text: &str, tone: Tone) {
        self.debug.state = text.to_string();
        self.debug.tone = tone;
        self.area.queue_draw();
    }

    fn debug_print(&mut self, text: &str) {
        let out = &mut self.debug.output;
        out.push_str(&vvim_core::run::strip_ansi(text));
        // shortcut: keeps the last 64 KB of output; a scrollable log if programs print more.
        if out.len() > 64 * 1024 {
            let cut = out.len() - 48 * 1024;
            let cut = (cut..out.len()).find(|&i| out.is_char_boundary(i)).unwrap_or(cut);
            out.drain(..cut);
        }
        self.area.queue_draw();
    }

    /// `F5`: continues a paused program, else builds and debugs the focused file (its
    /// Cargo project and virtualenv are looked for up to the workspace folder).
    fn debug_start(&mut self) {
        if self.debug_paused() {
            self.debug_step("continue");
            return;
        }
        let file = self.focused_grid().and_then(|g| self.win_info(g)).filter(|i| i.buftype.is_empty() && !i.name.is_empty()).map(|i| PathBuf::from(&i.name));
        // A notebook: its kernel is the debuggee. F5 again (attached) takes the cells as
        // they are now and runs the one under the cursor.
        if let Some(book) = file.as_ref().filter(|f| f.extension().is_some_and(|e| e == "ipynb")) {
            let attached = self.debug.running.is_some() && self.debug.notebook.as_ref().is_some_and(|(_, p)| p == book);
            if self.debug.running.is_some() && !attached {
                return;
            }
            if !attached {
                let breakpoints = std::mem::take(&mut self.debug.breakpoints);
                self.debug = super::debug::Debug { shown: true, breakpoints, generation: self.debug.generation + 1, ..Default::default() };
                self.debug.title = book.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                self.relayout();
                self.debug_state("asking the kernel…", Tone::Plain);
            }
            self.lua("require('vvim.notebook').debug(vim.api.nvim_get_current_buf())", vec![]);
            return;
        }
        if self.debug.running.is_some() {
            return;
        }
        let picked = self.picked_launch(file.as_deref());
        let breakpoints = std::mem::take(&mut self.debug.breakpoints);
        // Each F5 has its own generation: a newer F5 or Shift+F5 makes this one's build moot.
        let generation = self.debug.generation + 1;
        self.debug = super::debug::Debug { shown: true, breakpoints, generation, ..Default::default() };
        self.relayout();
        let launch = match picked.transpose() {
            Ok(launch) => launch,
            Err(e) => {
                self.debug.title = "debug".into();
                self.debug_state("can't debug", Tone::Failed);
                self.debug_print(&format!("{e}\n"));
                return;
            }
        };
        // A picked launch config's program stands in for the focused file.
        let Some(file) = launch.as_ref().map(|l| l.program.clone()).or(file) else {
            self.debug.title = "debug".into();
            self.debug_state("nothing to debug", Tone::Failed);
            self.debug_print("Focus a Python, C, C++, Rust, JavaScript or TypeScript file and press F5.\n");
            return;
        };
        self.debug.title = launch.as_ref().map_or_else(|| file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()), |l| l.name.clone());
        self.debug_state("building…", Tone::Plain);
        self.rpc.command("silent! wall");
        let folder = (!self.cwd.is_empty()).then(|| PathBuf::from(&self.cwd));
        let out_dir = self.state_file.with_file_name("run");
        // Planning asks Python about debugpy, and building takes a while: off the main loop.
        std::thread::spawn(move || {
            let _ = std::fs::create_dir_all(&out_dir);
            let dir = file.parent().unwrap_or(Path::new("/")).to_path_buf();
            let on_path = vvim_core::run::on_path;
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let host = vvim_dap::Host {
                found: &on_path,
                pythons: vvim_core::python::candidates(&dir, folder.as_deref()),
                python_has: &vvim_core::python::imports,
                folder,
                node: vvim_core::python::which("node"),
                js_debug: vvim_dap::js_debug(home.as_deref()),
            };
            let planned = match &launch {
                Some(l) => vvim_dap::plan_launch(l, &out_dir, &host),
                None => vvim_dap::plan(&file, &out_dir, &host),
            };
            let result = planned.and_then(|plan| build(&plan).map(|log| (plan, log)));
            glib::idle_add_once(move || {
                with(|a| a.debug_planned(generation, result));
            });
        });
    }

    fn debug_planned(&mut self, generation: u64, result: Result<(Plan, String), String>) {
        if generation != self.debug.generation || self.debug.running.is_some() {
            return;
        }
        match result {
            Err(e) => {
                self.debug_state("can't debug", Tone::Failed);
                self.debug_print(&format!("{e}\n"));
            }
            Ok((plan, log)) => {
                self.debug_print(&log);
                self.debug_launch(plan);
            }
        }
    }

    /// The kernel's answer to F5 in a notebook (`notebook.lua` `M.debug`): its debugger's
    /// port and the cells' files. Attaches (once), sends the breakpoints, runs the cell.
    pub(crate) fn debug_cells(&mut self, buf: i64, path: &str, port: u64, cells: Vec<(PathBuf, u32, u32)>, error: &str) {
        if !self.debug.shown {
            return;
        }
        if !error.is_empty() {
            self.debug_state("can't debug", Tone::Failed);
            self.debug_print(&format!("{error}\nThe kernel's Python needs debugpy (it comes with ipykernel): pip install debugpy\n"));
            return;
        }
        let path = PathBuf::from(path);
        self.debug.cells = cells;
        self.debug.notebook = Some((buf, path.clone()));
        if self.debug.running.is_some() {
            self.debug_send_breakpoints(&path);
            self.debug_run_cell();
            return;
        }
        let generation = self.debug.generation;
        let deliver = move |m: Incoming| {
            glib::idle_add_once(move || {
                with(|a| a.debug_receive(generation, m));
            });
        };
        let session = match Session::connect(&format!("127.0.0.1:{port}"), deliver) {
            Ok(s) => s,
            Err(e) => {
                self.debug_state("can't debug", Tone::Failed);
                self.debug_print(&format!("{e}\n"));
                return;
            }
        };
        self.debug.running = Some(Running { session, pending: HashMap::new(), thread: None, generation });
        self.debug_state("attaching to the kernel…", Tone::Plain);
        self.debug_print("The cell under the cursor runs in the kernel; cells it needs must have run before.\n");
        self.debug_request("initialize", vvim_dap::initialize_args(), |a, reply| {
            if reply["success"] == false {
                a.debug_fail(&format!("the kernel's debugger refused: {}", reply["message"].as_str().unwrap_or("?")));
                return;
            }
            // debugpy answers `attach` after `configurationDone` (sent on `initialized`).
            a.debug_request("attach", json!({ "justMyCode": true }), |a, reply| {
                if reply["success"] == false {
                    a.debug_fail(&format!("attach failed: {}", reply["message"].as_str().unwrap_or("?")));
                }
            });
        });
    }

    /// Runs the cell under the cursor in the notebook being debugged.
    fn debug_run_cell(&mut self) {
        if let Some((buf, _)) = self.debug.notebook.clone() {
            self.lua("require('vvim.notebook').run(...)", vec![buf.into(), false.into()]);
            self.debug_state("attached · F5 runs the cell · Shift+F5 detaches", Tone::Plain);
        }
    }

    fn debug_launch(&mut self, plan: Plan) {
        let generation = self.debug.generation;
        let deliver = move |m: Incoming| {
            glib::idle_add_once(move || {
                with(|a| a.debug_receive(generation, m));
            });
        };
        let started = if plan.listens { Session::serve(&plan.cmd, &plan.cwd, &plan.env, deliver) } else { Session::start(&plan.cmd, &plan.cwd, &plan.env, deliver) };
        let session = match started {
            Ok(s) => s,
            Err(e) => {
                self.debug_state("can't debug", Tone::Failed);
                self.debug_print(&format!("{e}\n"));
                return;
            }
        };
        self.debug.running = Some(Running { session, pending: HashMap::new(), thread: None, generation });
        self.debug_state(&format!("starting {}…", plan.adapter), Tone::Plain);
        let launch = plan.launch.clone();
        self.debug_request("initialize", vvim_dap::initialize_args(), move |a, reply| {
            if reply["success"] == false {
                a.debug_fail(&format!("the debugger refused to start: {}", reply["message"].as_str().unwrap_or("?")));
                return;
            }
            // gdb answers `launch` only after `configurationDone` (sent on `initialized`).
            a.debug_request("launch", launch, |a, reply| {
                if reply["success"] == false {
                    a.debug_fail(&format!("launch failed: {}", reply["message"].as_str().unwrap_or("?")));
                }
            });
        });
    }

    /// Sends a request to the running adapter; `reply` gets the response.
    fn debug_request(&mut self, command: &str, arguments: Json, reply: impl FnOnce(&mut App, &Json) + 'static) {
        let Some(r) = self.debug.running.as_mut() else { return };
        match r.session.request(command, arguments) {
            Ok(seq) => {
                r.pending.insert(seq, Box::new(reply));
            }
            Err(e) => self.notice = Some(format!("debug: {command}: {e}")),
        }
    }

    fn debug_fail(&mut self, message: &str) {
        self.debug_state("failed", Tone::Failed);
        self.debug_print(&format!("{message}\n"));
        self.debug_stop();
    }

    /// `Shift+F5`: ends the program and its debugger.
    fn debug_stop(&mut self) {
        self.lua("require('vvim').debug_line()", vec![]);
        if let Some(r) = self.debug.running.take() {
            r.session.stop();
            self.debug.frames.clear();
            self.debug.vars.clear();
            if ["running", "paused", "starting"].iter().any(|s| self.debug.state.starts_with(s)) {
                self.debug_state("stopped", Tone::Plain);
            }
        }
        self.area.queue_draw();
    }

    /// `continue`, `next` (over), `stepIn`, `stepOut` on the paused thread.
    fn debug_step(&mut self, command: &str) {
        let Some(thread) = self.debug.running.as_ref().and_then(|r| r.thread) else { return };
        self.debug_request(command, json!({ "threadId": thread }), |_, _| {});
        self.debug_resumed();
    }

    fn debug_resumed(&mut self) {
        if let Some(r) = self.debug.running.as_mut() {
            r.thread = None;
        }
        self.lua("require('vvim').debug_line()", vec![]);
        self.debug.frames.clear();
        self.debug.vars.clear();
        // A kernel doesn't end with its cell: the session stays until Shift+F5.
        let state = if self.debug.notebook.is_some() { "attached · F5 runs the cell · Shift+F5 detaches" } else { "running" };
        self.debug_state(state, Tone::Plain);
    }

    /// Neovim's breakpoint lines for one file (after F9 or an edit that moved them).
    pub(crate) fn debug_breakpoints(&mut self, path: &str, lines: Vec<u32>) {
        let path = PathBuf::from(path);
        if lines.is_empty() {
            self.debug.breakpoints.remove(&path);
        } else {
            self.debug.breakpoints.insert(path.clone(), lines);
        }
        if self.debug.running.is_some() {
            self.debug_send_breakpoints(&path);
        }
    }

    fn debug_send_breakpoints(&mut self, path: &Path) {
        // A notebook's breakpoints go to each cell's own file (an empty list clears it).
        if self.debug.notebook.as_ref().is_some_and(|(_, p)| p == path) {
            let lines = self.debug.breakpoints.get(path).cloned().unwrap_or_default();
            for (file, lines) in cell_lines(&self.debug.cells, &lines) {
                let lines: Vec<Json> = lines.iter().map(|l| json!({ "line": l })).collect();
                self.debug_request("setBreakpoints", json!({ "source": { "path": file }, "breakpoints": lines }), |_, _| {});
            }
            return;
        }
        let lines: Vec<Json> = self.debug.breakpoints.get(path).into_iter().flatten().map(|l| json!({ "line": l })).collect();
        self.debug_request("setBreakpoints", json!({ "source": { "path": path }, "breakpoints": lines }), |_, _| {});
    }

    fn debug_receive(&mut self, generation: u64, incoming: Incoming) {
        if self.debug.running.as_ref().map(|r| r.generation) != Some(generation) {
            return;
        }
        let message = match incoming {
            Incoming::Message(m) => m,
            Incoming::Exited => {
                self.debug.running = None;
                self.lua("require('vvim').debug_line()", vec![]);
                if ["running", "paused", "starting"].iter().any(|s| self.debug.state.starts_with(s)) {
                    self.debug_state("debugger ended", Tone::Plain);
                }
                return;
            }
        };
        if message["type"] == "response" {
            let reply = self.debug.running.as_mut().and_then(|r| message["request_seq"].as_i64().and_then(|s| r.pending.remove(&s)));
            if let Some(reply) = reply {
                reply(self, &message);
            }
            return;
        }
        let body = &message["body"];
        match message["event"].as_str() {
            Some("initialized") => {
                let paths: Vec<PathBuf> = self.debug.breakpoints.keys().cloned().collect();
                for path in paths {
                    self.debug_send_breakpoints(&path);
                }
                self.debug_request("setExceptionBreakpoints", json!({ "filters": [] }), |_, _| {});
                // A notebook's cell runs once the kernel's debugger has the breakpoints.
                self.debug_request("configurationDone", json!({}), |a, _| a.debug_run_cell());
                self.debug_state("running", Tone::Plain);
            }
            Some("output") if body["category"] != "telemetry" => self.debug_print(body["output"].as_str().unwrap_or("")),
            Some("stopped") => {
                let thread = body["threadId"].as_i64();
                if let Some(r) = self.debug.running.as_mut() {
                    r.thread = thread;
                }
                let reason = body["reason"].as_str().unwrap_or("paused").to_string();
                self.debug_request("stackTrace", json!({ "threadId": thread, "levels": 30 }), move |a, reply| {
                    let frames = reply["body"]["stackFrames"].as_array().cloned().unwrap_or_default();
                    a.debug.frames_top = 0;
                    a.debug.frames = frames
                        .iter()
                        .map(|f| Frame { id: f["id"].as_i64().unwrap_or(0), name: f["name"].as_str().unwrap_or("?").to_string(), path: f["source"]["path"].as_str().map(PathBuf::from), line: f["line"].as_u64().unwrap_or(0) as u32 })
                        .collect();
                    // A frame in a cell's file shows at its line in the notebook.
                    if let Some((_, book)) = a.debug.notebook.clone() {
                        let cells = a.debug.cells.clone();
                        for f in &mut a.debug.frames {
                            if let Some(line) = f.path.as_deref().and_then(|p| notebook_line(&cells, p, f.line)) {
                                (f.path, f.line) = (Some(book.clone()), line);
                            }
                        }
                    }
                    let line = a.debug.frames.first().map_or(0, |f| f.line);
                    a.debug_state(&format!("paused · {reason} · line {line}"), Tone::Paused);
                    a.debug_frame(0);
                });
            }
            Some("continued") => self.debug_resumed(),
            Some("exited") => {
                let code = body["exitCode"].as_i64().unwrap_or(0);
                self.debug_state(&format!("exited {code}"), if code == 0 { Tone::Plain } else { Tone::Failed });
            }
            Some("terminated") => {
                if !self.debug.state.starts_with("exited") {
                    self.debug_state("ended", Tone::Plain);
                }
                self.debug_stop();
            }
            _ => {}
        }
    }

    /// Shows frame `index` in Neovim and loads its variables.
    fn debug_frame(&mut self, index: usize) {
        let Some(f) = self.debug.frames.get(index) else { return };
        let (id, path, line) = (f.id, f.path.clone(), f.line);
        self.debug.frame = index;
        if let Some(path) = path {
            self.lua("require('vvim').debug_line(...)", vec![path.display().to_string().into(), line.into()]);
        }
        self.debug_request("scopes", json!({ "frameId": id }), |a, reply| {
            let scopes = reply["body"]["scopes"].as_array().cloned().unwrap_or_default();
            a.debug.vars_top = 0;
            a.debug.vars = scopes.iter().map(|s| Var { name: s["name"].as_str().unwrap_or("scope").to_string(), value: String::new(), reference: s["variablesReference"].as_i64().unwrap_or(0), depth: 0, expanded: false, scope: true }).collect();
            // The first scope (locals) opens by itself.
            a.debug_expand(0);
            a.area.queue_draw();
        });
    }

    /// Loads the children of variable row `index` under it, or folds them away.
    fn debug_expand(&mut self, index: usize) {
        let Some(v) = self.debug.vars.get(index) else { return };
        let (reference, depth, expanded) = (v.reference, v.depth, v.expanded);
        if reference <= 0 {
            return;
        }
        if expanded {
            let vars = &mut self.debug.vars;
            let end = vars[index + 1..].iter().position(|v| v.depth <= depth).map_or(vars.len(), |n| index + 1 + n);
            vars.drain(index + 1..end);
            vars[index].expanded = false;
            self.area.queue_draw();
            return;
        }
        self.debug.vars[index].expanded = true;
        self.debug_request("variables", json!({ "variablesReference": reference }), move |a, reply| {
            let vars = reply["body"]["variables"].as_array().cloned().unwrap_or_default();
            // A kernel's top level is full of IPython's own names (In, Out, _i1, exit…).
            let ipython = |name: &str| name.starts_with('_') || ["In", "Out", "exit", "quit", "get_ipython", "open"].contains(&name);
            let hide = a.debug.notebook.is_some() && depth == 0;
            let rows = vars.iter().filter(|v| !(hide && ipython(v["name"].as_str().unwrap_or("")))).map(|v| Var {
                name: v["name"].as_str().unwrap_or("?").to_string(),
                // One line: js-debug gives a function's whole source as its value.
                value: v["value"].as_str().unwrap_or("").lines().map(str::trim).collect::<Vec<_>>().join(" "),
                reference: v["variablesReference"].as_i64().unwrap_or(0),
                depth: depth + 1,
                expanded: false,
                scope: false,
            });
            let at = (index + 1).min(a.debug.vars.len());
            a.debug.vars.splice(at..at, rows);
            a.area.queue_draw();
        });
    }

    /// The wheel over the panel: scrolls the call stack under the pointer, else the variables.
    pub(crate) fn debug_wheel(&mut self, over: Option<Hit>, rows: isize) {
        let d = &mut self.debug;
        let (top, len) = match over {
            Some(Hit::Frame(_)) => (&mut d.frames_top, d.frames.len()),
            _ => (&mut d.vars_top, d.vars.len()),
        };
        *top = top.saturating_add_signed(rows).min(len.saturating_sub(1));
        self.area.queue_draw();
    }

    pub(crate) fn debug_click(&mut self, hit: Hit) {
        match hit {
            Hit::Frame(i) => self.debug_frame(i),
            Hit::Var(i) => self.debug_expand(i),
        }
    }

    /// At the window's edge (`debug.side`) while the panel shows, between the bars.
    pub(crate) fn debug_area(&self) -> Option<Rect> {
        let (w, h) = self.size;
        let (top, bottom) = (self.above(), h - self.below());
        let width = self.settings.num("debug.width").min(w / 2.0);
        let side = Rect { x: 0.0, y: top, w: width, h: (bottom - top).max(0.0) };
        self.debug.shown.then(|| match self.settings.text("debug.side") {
            "left" => side,
            "bottom" => {
                let tall = self.settings.num("debug.height").min(side.h / 2.0);
                Rect { x: 0.0, y: bottom - tall, w, h: tall }
            }
            _ => Rect { x: w - width, ..side },
        })
    }
}

/// The panel: title and state, then boxes for the call stack, the variables and the
/// output, and the keys at the bottom.
pub fn draw(cr: &Context, s: &Settings, d: &Debug, r: Rect) -> Vec<(Rect, Hit)> {
    let layout = pangocairo::functions::create_layout(cr);
    let (f, bold) = (crate::popup::font(s, false), crate::popup::font(s, true));
    let row = (s.ui_px("popup.font_size") * 1.8).round();
    let pad = 14.0;
    let inner = r.w - 2.0 * pad;
    let mut hits = Vec::new();
    let _ = cr.save();
    cr.rectangle(r.x, r.y, r.w, r.h);
    cr.clip();
    back_all(cr, s.color("colors.popup_bg"));
    rgb(cr, s.color("colors.box"));
    // The 1px line on the side facing the tiles.
    match s.text("debug.side") {
        "left" => cr.rectangle(r.x + r.w - 1.0, r.y, 1.0, r.h),
        "bottom" => cr.rectangle(r.x, r.y, r.w, 1.0),
        _ => cr.rectangle(r.x, r.y, 1.0, r.h),
    }
    let _ = cr.fill();

    let mut y = r.y + 10.0;
    crate::popup::clipped(cr, &layout, &bold, &format!("debug · {}", d.title), s.color("colors.fg"), r.x + pad, (y, row), inner);
    y += row;
    let tone = match d.tone {
        Tone::Paused => s.color("colors.focus"),
        Tone::Failed => s.color("colors.error"),
        Tone::Plain => s.color("colors.name_tag"),
    };
    crate::popup::clipped(cr, &layout, &f, &d.state, tone, r.x + pad, (y, row), inner);
    y += row + 14.0;

    let keys_h = row * 2.0 + 8.0;
    let room = (r.y + r.h - keys_h - y).max(0.0);
    // A column at the side; under the tiles (wide, short) the boxes sit side by side.
    let (stack, vars, out) = if s.text("debug.side") == "bottom" {
        let gap = 16.0;
        let unit = (inner - 2.0 * gap) / 10.0;
        let stack = Rect { x: r.x + pad, y, w: 3.0 * unit, h: room - 8.0 };
        let vars = Rect { x: stack.x + stack.w + gap, w: 4.0 * unit, ..stack };
        (stack, vars, Rect { x: vars.x + vars.w + gap, w: 3.0 * unit, ..stack })
    } else {
        let stack_h = ((d.frames.len().max(1) as f64) * row + 24.0).min(room * 0.3);
        let output_h = room * 0.3;
        let vars_h = (room - stack_h - output_h - 32.0).max(row + 24.0);
        let stack = Rect { x: r.x + pad, y, w: inner, h: stack_h };
        let vars = Rect { y: y + stack_h + 16.0, h: vars_h, ..stack };
        (stack, vars, Rect { y: vars.y + vars_h + 16.0, h: output_h, ..stack })
    };

    crate::popup::boxed(cr, s, stack, "call stack", (!d.frames.is_empty()).then(|| d.frames.len().to_string()).as_deref());
    let fit = ((stack.h - 20.0) / row).max(0.0) as usize;
    let top = d.frames_top.min(d.frames.len().saturating_sub(fit));
    for (i, fr) in d.frames.iter().enumerate().skip(top).take(fit) {
        let rr = Rect { x: stack.x + 4.0, y: stack.y + 12.0 + (i - top) as f64 * row, w: stack.w - 8.0, h: row };
        if i == d.frame {
            crate::chrome::select_fill(cr, rr, s.num("rice.radius"), s.color("colors.select"), None);
        }
        let file = fr.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| "?".into(), |n| n.to_string_lossy().into_owned());
        crate::popup::clipped(cr, &layout, &f, &format!("{}  ·  {file}:{}", fr.name, fr.line), s.color("colors.fg"), rr.x + 10.0, (rr.y, rr.h), rr.w - 20.0);
        hits.push((rr, Hit::Frame(i)));
    }

    crate::popup::boxed(cr, s, vars, "variables", None);
    let fit = ((vars.h - 20.0) / row).max(0.0) as usize;
    let top = d.vars_top.min(d.vars.len().saturating_sub(fit));
    if d.vars.len() > fit {
        crate::popup::boxed(cr, s, vars, "variables", Some(&format!("{}–{} of {}", top + 1, (top + fit).min(d.vars.len()), d.vars.len())));
    }
    for (i, v) in d.vars.iter().enumerate().skip(top).take(fit) {
        let rr = Rect { x: vars.x + 4.0, y: vars.y + 12.0 + (i - top) as f64 * row, w: vars.w - 8.0, h: row };
        let x = rr.x + 10.0 + v.depth as f64 * 14.0;
        let arrow = match (v.reference > 0, v.expanded) {
            (false, _) => " ",
            (true, false) => "›",
            (true, true) => "⌄",
        };
        crate::popup::text(cr, &layout, &f, arrow, s.color("colors.name_tag"), x, (rr.y, rr.h));
        let name_w = crate::popup::clipped(cr, &layout, if v.scope { &bold } else { &f }, &v.name, s.color("colors.fg"), x + 14.0, (rr.y, rr.h), rr.w * 0.45);
        if !v.value.is_empty() {
            let vx = x + 14.0 + name_w + 10.0;
            crate::popup::clipped(cr, &layout, &f, &v.value, s.color("colors.name_tag"), vx, (rr.y, rr.h), rr.x + rr.w - vx - 6.0);
        }
        hits.push((rr, Hit::Var(i)));
    }

    crate::popup::boxed(cr, s, out, "output", None);
    let fit = ((out.h - 20.0) / row).max(0.0) as usize;
    let lines: Vec<&str> = d.output.lines().collect();
    for (i, l) in lines[lines.len().saturating_sub(fit)..].iter().enumerate() {
        crate::popup::clipped(cr, &layout, &f, l, s.color("colors.fg"), out.x + 14.0, (out.y + 12.0 + i as f64 * row, row), out.w - 28.0);
    }

    let hint = ["F5 start · continue   F9 breakpoint", "F10 over · F11 into · ⇧F11 out · ⇧F5 stop"];
    for (i, h) in hint.iter().enumerate() {
        crate::popup::clipped(cr, &layout, &f, h, s.color("colors.name_tag"), r.x + pad, (r.y + r.h - keys_h + i as f64 * row, row), inner);
    }
    let _ = cr.restore();
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notebook_lines_map_to_cell_files_and_back() {
        // Two cells: buffer lines 2–4 and 7–8 (line 1 and 6 are their `# %%` headers).
        let cells = vec![(PathBuf::from("/k/a.py"), 2, 3), (PathBuf::from("/k/b.py"), 7, 2)];
        let sent = cell_lines(&cells, &[1, 3, 4, 8]);
        assert_eq!(sent, [(PathBuf::from("/k/a.py"), vec![2, 3]), (PathBuf::from("/k/b.py"), vec![2])]);
        assert_eq!(notebook_line(&cells, Path::new("/k/b.py"), 2), Some(8));
        assert_eq!(notebook_line(&cells, Path::new("/usr/lib/x.py"), 2), None);
    }
}
