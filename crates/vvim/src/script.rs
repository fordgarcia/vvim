//! The `VVIM_SCRIPT` runner: drives a session step by step, for headless tests and screenshots.

use crate::settings::Val;
use crate::{TileDrag, with};
use gtk4::prelude::*;
use gtk4::{gdk, glib};
use std::time::Duration;

/// `VVIM_SCRIPT="wait:500;:e x.py;keys:ihi<Esc>;action:terminal;click:200,15;snapshot:/tmp/a.png;quit"`:
/// drives a session without a keyboard, one step after another (tests and screenshots).
pub(crate) fn run_script(mut steps: std::collections::VecDeque<String>) {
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
                with(|a| a.set_size(w, h));
            }
        }
        "scale" => {
            with(|a| a.rescale(arg.parse().unwrap_or(1.0)));
        }
        "snapshot" => {
            let result = with(|a| a.snapshot(arg));
            eprintln!("vvim: snapshot {arg}: {result:?}");
        }
        // README pictures: the window fills Broadway's page, which a headless browser can
        // screenshot with the browser's page in it (`snapshot` has only VVIM's own drawing).
        // Broadway has no fullscreen: no title bar, maximized.
        "fill" => {
            with(|a| {
                a.window.set_decorated(false);
                a.window.maximize();
            });
        }
        // A tile drag: `drag:x1,y1,x2,y2` (a gap: resize), `altdrag:…` (move a tile).
        "drag" | "altdrag" => {
            let v: Vec<f64> = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            let state = if kind == "altdrag" { gdk::ModifierType::ALT_MASK } else { gdk::ModifierType::empty() };
            if let [x1, y1, x2, y2] = v[..] {
                with(|a| {
                    a.press("left", x1, y1, state);
                    // Edit mode: a part held by its grip drops where the drag ends.
                    if a.arrange.as_ref().is_some_and(|r| r.held.is_some()) {
                        a.pointer = (x2, y2);
                        a.arrange_drop(x2, y2);
                        return;
                    }
                    match a.tile_drag.take() {
                        Some(TileDrag::Border { tile, vertical }) => a.drag_border(tile, vertical, x2, y2),
                        Some(TileDrag::Move { tile }) => a.drop_tile(tile, x2, y2),
                        Some(TileDrag::Tree) => {
                            a.drag_tree(x2);
                            a.save_state("tree.width", Val::Num(a.settings.num("tree.width")));
                        }
                        Some(TileDrag::Slider { row, track }) => a.drag_slider(row, track, x2),
                        Some(TileDrag::HBar { win, track, width, view, grab }) => a.drag_hbar(win, (track, width, view), x2 - grab),
                        None if a.pdfs.motion(x2, y2) => {
                            a.pdf_release();
                        }
                        None => eprintln!("vvim: drag at {x1},{y1} hit no gap or tile"),
                    }
                    a.held = None;
                });
            }
        }
        // `hold:x1,y1,x2,y2`: pressed at the first point and moved to the second, not let go
        // (a held part's drop zones, for snapshots); the next `click` or `quit` ends it.
        "hold" => {
            if let [x1, y1, x2, y2] = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect::<Vec<f64>>()[..] {
                with(|a| {
                    a.press("left", x1, y1, gdk::ModifierType::empty());
                    a.pointer = (x2, y2);
                    a.area.queue_draw();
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
        // `move:x,y`: the pointer rests there (hover info).
        "move" => {
            if let [x, y] = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect::<Vec<f64>>()[..] {
                with(|a| {
                    a.pointer = (x, y);
                    a.hover_at(x, y, gdk::ModifierType::empty());
                    a.area.queue_draw();
                });
            }
        }
        // `wheel:x,y,notches` (negative: up), `swheel:…` with Shift held, `hwheel:x,y,notches` sideways (negative: left).
        "wheel" | "swheel" | "hwheel" => {
            if let [x, y, d] = arg.split(',').filter_map(|v| v.trim().parse().ok()).collect::<Vec<f64>>()[..] {
                let state = if kind == "swheel" { gdk::ModifierType::SHIFT_MASK } else { gdk::ModifierType::empty() };
                with(|a| if kind == "hwheel" { a.wheel_sideways(x, y, d, state) } else { a.wheel(x, y, d, state) });
            }
        }
        "quit" => {
            with(|a| a.rpc.command("qa!"));
        }
        _ => eprintln!("vvim: unknown script step {step}"),
    }
    glib::timeout_add_local_once(Duration::from_millis(delay), move || run_script(steps));
}
