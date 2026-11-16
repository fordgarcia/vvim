//! Agent mode (Alt+Shift+A): a coding agent's CLI in a terminal tile, and the files it
//! writes opened live in a tile on its right. Edits are noticed by watching the workspace
//! folder, so every agent works without its own hooks.

use gtk4::gio::prelude::*;
use gtk4::{gio, glib};
use rmpv::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{App, popup, screen, with};

/// `agent.commands` (comma separated) whose program is on `PATH`, in the list's order.
pub fn found(s: &crate::settings::Settings) -> Vec<String> {
    s.text("agent.commands")
        .split(',')
        .map(str::trim)
        .filter(|c| c.split_whitespace().next().is_some_and(vvim_core::run::on_path))
        .map(str::to_string)
        .collect()
}

/// Folders never watched: version control, dependencies, build output.
const SKIP: &[&str] = &[".git", "node_modules", "target", "__pycache__", ".venv", "venv", ".mypy_cache", ".pytest_cache", ".ruff_cache", "dist", "build", ".cache"];
/// shortcut: at most this many folders are watched (one inotify watch each); a bigger tree's deeper folders go unseen, until a recursive watcher is worth a dependency.
const MAX_DIRS: usize = 2000;

/// One workspace's agent.
pub struct Agent {
    /// The workspace's tabpage.
    pub tab: i64,
    /// The command it runs, and the folder it works in (its sidebar row's).
    pub program: String,
    pub folder: PathBuf,
    /// The agent's terminal window.
    pub win: i64,
    /// The tile showing the file it last wrote.
    pub live: Option<i64>,
    /// Bumped on each edit; an idle timer only closes the tile if no edit came after it.
    pub edits: u64,
    /// The file last written, shown once a burst of events settles.
    pending: Option<PathBuf>,
    monitors: Vec<gio::FileMonitor>,
}

impl Agent {
    pub fn new(tab: i64, win: i64, program: String, folder: PathBuf) -> Self {
        Agent { tab, program, folder, win, live: None, edits: 0, pending: None, monitors: Vec::new() }
    }

    /// Watches `root` and its folders; `on_file` gets each file written, created or moved in.
    /// shortcut: folders made after the agent started aren't watched, until an agent's work in a new folder goes unseen in practice.
    pub fn watch(&mut self, root: &Path, on_file: impl Fn(PathBuf) + Clone + 'static) {
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            if self.monitors.len() >= MAX_DIRS {
                break;
            }
            self.watch_dir(root, &dir, on_file.clone());
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                // Hidden folders' files are never shown (`wanted`), so they aren't watched.
                if e.file_type().is_ok_and(|t| t.is_dir()) && !skipped(&name) && !name.starts_with('.') {
                    stack.push(e.path());
                }
            }
        }
    }

    /// shortcut: every write counts as the agent's, so a file the user saves in another tile shows in the live tile too, until agent hooks (per agent) tell the two apart.
    fn watch_dir(&mut self, root: &Path, dir: &Path, on_file: impl Fn(PathBuf) + Clone + 'static) {
        let root = root.to_path_buf();
        let Ok(m) = gio::File::for_path(dir).monitor_directory(gio::FileMonitorFlags::WATCH_MOVES, None::<&gio::Cancellable>) else { return };
        m.connect_changed(move |_, file, other, event| {
            use gio::FileMonitorEvent as E;
            let path = match event {
                E::ChangesDoneHint | E::Created | E::MovedIn => file.path(),
                // An atomic write: a temporary file renamed over the real one.
                E::Renamed => other.and_then(|o| o.path()),
                _ => None,
            };
            if let Some(p) = path.filter(|p| wanted(&root, p)) {
                on_file(p);
            }
        });
        self.monitors.push(m);
    }
}

impl App {
    /// A new agent instance (Alt+Shift+A, or Alt+Enter in an agent workspace): the picker
    /// of the agents installed, then (`agent_folder`) the folder it works in.
    pub(crate) fn agent_action(&mut self) {
        let found = found(&self.settings);
        let items = if found.is_empty() {
            vec![("no coding agent: add its command in Settings › editor › agent commands".to_string(), "agent_none", false)]
        } else {
            found.into_iter().map(|command| (command, "agent", false)).collect()
        };
        let r = self.tiles_area();
        self.show(popup::Popup::Menu(popup::Menu { items, at: (r.x + r.w / 2.0 - 200.0, r.y + 60.0), selected: 0, path: None }));
    }

    /// The agent picked: the folder picker comes next.
    pub(crate) fn agent_folder(&mut self, selected: usize) {
        let Some(program) = found(&self.settings).into_iter().nth(selected) else { return };
        self.action("folder");
        self.pending_agent = Some(program);
    }

    /// The agent starts in `folder`, in a terminal tile, and the folder is watched.
    pub(crate) fn agent_start(&mut self, program: String, root: PathBuf) {
        let dir = root.display().to_string();
        self.rpc.request("nvim_exec_lua", vec!["return require('vvim').agent_open(...)".into(), Value::Array(vec![program.clone().into(), self.on_welcome().into(), dir.into()])], Some(Box::new(move |r| {
            with(|a| {
                let ids: Vec<i64> = r.ok().as_ref().and_then(Value::as_array).map_or(Vec::new(), |v| v.iter().filter_map(|v| screen::handle_number(v).or_else(|| v.as_i64())).collect());
                let [win, tab] = ids[..] else {
                    a.notice = Some(format!("vvim: couldn't start {program}"));
                    return;
                };
                a.modes.insert(tab, "agent");
                let mut agent = Agent::new(tab, win, program, root.clone());
                agent.watch(&root, move |path| {
                    with(|a| a.agent_wrote(win, path));
                });
                a.agents.push(agent);
            });
        })));
    }

    /// A file the agent at `win` wrote: shown once its events settle (one write sends several).
    fn agent_wrote(&mut self, win: i64, path: PathBuf) {
        let Some(agent) = self.agents.iter_mut().find(|a| a.win == win) else { return };
        if agent.pending.replace(path).is_none() {
            glib::timeout_add_local_once(Duration::from_millis(200), move || {
                with(|a| a.agent_show(win));
            });
        }
    }

    fn agent_show(&mut self, win: i64) {
        let live_tile = self.settings.flag("agent.live_tile");
        let idle = Duration::from_secs_f64(self.settings.num("agent.idle"));
        let Some(agent) = self.agents.iter_mut().find(|a| a.win == win) else { return };
        let Some(path) = agent.pending.take().filter(|_| live_tile) else { return };
        agent.edits += 1;
        let (edits, live) = (agent.edits, agent.live.unwrap_or(-1));
        self.rpc.request("nvim_exec_lua", vec!["return require('vvim').agent_show(...)".into(), Value::Array(vec![win.into(), live.into(), path.display().to_string().into()])], Some(Box::new(move |r| {
            with(|a| {
                let live = r.ok().as_ref().and_then(|v| screen::handle_number(v).or_else(|| v.as_i64())).filter(|w| *w > 0);
                if let Some(agent) = a.agents.iter_mut().find(|a| a.win == win) {
                    agent.live = live;
                }
            });
        })));
        // Done: no edit for `agent.idle` seconds closes the tile; the next edit opens it again.
        glib::timeout_add_local_once(idle, move || {
            with(|a| {
                // The id stays: Neovim never reuses window ids, and `agent_show` makes a new tile
                // only when this one is gone (it stays while the user is in it).
                let Some(agent) = a.agents.iter().find(|a| a.win == win && a.edits == edits) else { return };
                if let Some(live) = agent.live {
                    a.lua("require('vvim').agent_hide(...)", vec![live.into()]);
                }
            });
        });
    }

    /// Closing the agent at `win` (its tile or its row): asks first with `warn.agent_close`.
    pub(crate) fn agent_close(&mut self, win: i64) {
        if !self.settings.flag("warn.agent_close") {
            return self.agent_end(win);
        }
        let Some(agent) = self.agents.iter().find(|a| a.win == win) else { return };
        let folder = agent.folder.file_name().map_or_else(|| agent.folder.display().to_string(), |n| n.to_string_lossy().into_owned());
        let items = vec![(format!("end {} in {folder}: it can't be brought back", agent.program), "agent_end", true), ("keep it running".to_string(), "agent_keep", false)];
        self.agent_closing = Some(win);
        let r = self.tiles_area();
        self.show(popup::Popup::Menu(popup::Menu { items, at: (r.x + r.w / 2.0 - 200.0, r.y + 60.0), selected: 1, path: None }));
    }

    /// Ends the agent: its tile closes (or, the workspace's last, empties), and `agent_closed` follows.
    pub(crate) fn agent_end(&mut self, win: i64) {
        self.lua("require('vvim').agent_end(...)", vec![win.into()]);
    }

    /// The agent's terminal tile closed: the mode ends in that workspace.
    pub(crate) fn agent_closed(&mut self, win: i64) {
        if let Some(i) = self.agents.iter().position(|a| a.win == win) {
            let agent = self.agents.remove(i);
            // The last instance gone: the workspace is an ordinary (folderless) one again
            // (unless another mode took it over, which is what closed the agents).
            if !self.agents.iter().any(|a| a.tab == agent.tab) && self.modes.get(&agent.tab) == Some(&"agent") {
                self.modes.remove(&agent.tab);
                // Its folder row goes with it: the next state report sets the plain tree.
                self.lua("require('vvim').report_state()", vec![]);
            }
            if let Some(live) = agent.live {
                self.lua("require('vvim').agent_hide(...)", vec![live.into()]);
            }
        }
    }
}

fn skipped(name: &str) -> bool {
    SKIP.contains(&name)
}

/// A file an agent wrote under `root`: not a folder, a hidden or skipped folder's file, nor
/// an editor's swap or backup file.
pub fn wanted(root: &Path, path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = name.starts_with(".#") || name.ends_with('~') || name.ends_with(".swp") || name.ends_with(".tmp") || name == "4913";
    let hidden = path.strip_prefix(root).unwrap_or(path).components().any(|c| {
        let c = c.as_os_str().to_string_lossy();
        skipped(&c) || (c.starts_with('.') && c.len() > 1 && c != "..")
    });
    !temp && !hidden && path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_skips_temp_hidden_and_build_files() {
        // Under a hidden folder: only the part below the root counts.
        let dir = std::env::temp_dir().join(format!(".vvim-agent-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        for f in ["src/main.rs", "src/main.rs~", "src/.main.rs.swp", "target/out.rs"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        assert!(wanted(&dir, &dir.join("src/main.rs")));
        assert!(!wanted(&dir, &dir.join("src/main.rs~")));
        assert!(!wanted(&dir, &dir.join("src/.main.rs.swp")));
        assert!(!wanted(&dir, &dir.join("target/out.rs")));
        assert!(!wanted(&dir, &dir.join("src")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
