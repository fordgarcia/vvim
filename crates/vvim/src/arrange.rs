//! Arranging the window (design 005; KDE Plasma's edit mode): a handle on each part, the
//! edges a held part may go to lit as drop zones, and an eye that hides or shows it. A part
//! is its existing settings (a place, a show switch), so a drop or an eye saves a setting and
//! there stays one layout system. Parts snap to edges; no free placement.

use crate::popup::{boundary, button003, button003_w, code_font, font, text, width_of};
use crate::render::rgb;
use crate::settings::{Kind, Settings, DEFS};
use gtk4::cairo::Context;
use vvim_core::tiles::Rect;

pub struct Part {
    pub name: &'static str,
    /// The place setting (a `Kind::Choice` of edges); `None`: the part stays where it is.
    pub place: Option<&'static str>,
    /// The switch that shows it; `None`: always shown while it exists (the debug panel).
    pub show: Option<&'static str>,
}

const VREX: &[Part] = &[
    Part { name: "Sidebar", place: Some("tree.side"), show: Some("tree.open") },
    Part { name: "Tile buttons", place: None, show: Some("rice.pane_actions") },
    Part { name: "Tile footers", place: None, show: Some("rice.footer") },
    Part { name: "Clock", place: None, show: Some("topbar.clock") },
    Part { name: "Debug panel", place: Some("debug.side"), show: None },
];

const DEFAULT: &[Part] = &[
    Part { name: "Top bar", place: Some("topbar.edge"), show: Some("topbar.show") },
    Part { name: "Statusline", place: Some("statusline.edge"), show: None },
    Part { name: "Tree", place: Some("tree.side"), show: Some("tree.open") },
    Part { name: "Name tags", place: None, show: Some("tiles.name_tags") },
    Part { name: "Message line", place: None, show: Some("message_line") },
    Part { name: "Clock", place: None, show: Some("topbar.clock") },
    Part { name: "Debug panel", place: Some("debug.side"), show: None },
];

pub fn parts(vrex: bool) -> &'static [Part] {
    if vrex { VREX } else { DEFAULT }
}

/// The edges a place setting allows, in its `DEFS` order.
pub fn places(key: &str) -> &'static [&'static str] {
    DEFS.iter().find(|d| d.key == key).and_then(|d| if let Kind::Choice(c) = d.kind { Some(c) } else { None }).unwrap_or(&[])
}

/// Every setting the parts use: what Reset puts back to its default.
pub fn keys(vrex: bool) -> impl Iterator<Item = &'static str> {
    parts(vrex).iter().flat_map(|p| p.place.into_iter().chain(p.show))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Grip(usize),
    Eye(usize),
    Reset,
    Back,
    Next,
}

#[derive(Default)]
pub struct Arrange {
    /// The part Tab picked (the keys move and hide it).
    pub picked: usize,
    /// The part being dragged by its grip.
    pub held: Option<usize>,
    /// Opened from the setup's layout step: Back and Next return to the setup.
    pub setup: Option<Box<crate::popup::SettingsPage>>,
    pub hits: Vec<(Rect, Hit)>,
}

impl Arrange {
    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map(|(_, h)| *h)
    }
}

/// Draws the edit mode over the window. `at`: each part's rect (`None`: hidden or not on
/// screen now); `zones`: the held part's edges with the setting value each one means.
#[allow(clippy::too_many_arguments)]
pub fn draw(cr: &Context, s: &Settings, a: &mut Arrange, vrex: bool, at: &[Option<Rect>], zones: &[(Rect, &'static str)], window: Rect, pointer: (f64, f64)) {
    a.hits.clear();
    let list = parts(vrex);
    let inside = |r: &Rect| pointer.0 >= r.x && pointer.0 < r.x + r.w && pointer.1 >= r.y && pointer.1 < r.y + r.h;
    let (fg, muted, accent) = (s.color("colors.fg"), s.color("colors.name_tag"), s.color("colors.focus"));
    // Each part's outline, dashed: what the handles belong to.
    rgb(cr, boundary(s));
    cr.set_line_width(1.0);
    cr.set_dash(&[4.0, 3.0], 0.0);
    for r in at.iter().flatten() {
        cr.rectangle(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0);
        let _ = cr.stroke();
    }
    cr.set_dash(&[], 0.0);
    // A part that moves can be grabbed anywhere on it, as KDE's panels; its handle is on top.
    for (i, (part, r)) in list.iter().zip(at).enumerate() {
        if let (Some(r), Some(_)) = (r, part.place) {
            a.hits.push((*r, Hit::Grip(i)));
        }
    }
    let f = font(s, false);
    let layout = pangocairo::functions::create_layout(cr);
    // The held part's edges: the one under the pointer lights up.
    for (r, value) in zones {
        let hot = inside(r);
        if hot {
            cr.set_source_rgba(((accent >> 16) & 0xff) as f64 / 255.0, ((accent >> 8) & 0xff) as f64 / 255.0, (accent & 0xff) as f64 / 255.0, 0.18);
            cr.rectangle(r.x, r.y, r.w, r.h);
            let _ = cr.fill();
        }
        rgb(cr, if hot { accent } else { boundary(s) });
        cr.set_line_width(2.0);
        cr.set_dash(&[6.0, 4.0], 0.0);
        cr.rectangle(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
        let _ = cr.stroke();
        cr.set_dash(&[], 0.0);
        let label = zone_label(value);
        let w = width_of(&layout, &f, label);
        text(cr, &layout, &f, label, if hot { fg } else { muted }, r.x + (r.w - w) / 2.0, (r.y + r.h / 2.0 - 12.0, 24.0));
    }
    // A handle at each part's top-right corner, the held one at the pointer.
    for (i, (part, r)) in list.iter().zip(at).enumerate() {
        let Some(r) = r else { continue };
        let w = handle_w(cr, s, part);
        // Top-right of the part; a bar as wide as the window has it in the middle, clear of
        // the parts at its ends (the clock in the top bar).
        let bar = r.w > window.w * 0.6 && r.h < 60.0;
        let x = if bar { r.x + (r.w - w) / 2.0 } else { (r.x + r.w - w - 10.0).max(r.x + 4.0) };
        let (x, y) = if a.held == Some(i) { (pointer.0 - 14.0, pointer.1 - 14.0) } else { (x, r.y + (r.h - 28.0).clamp(0.0, 8.0)) };
        // A thin bar at the window's edge keeps its handle inside the window.
        // `max`: a window narrower than the handle would give clamp a minimum above its maximum (a panic).
        let (x, y) = (x.clamp(window.x + 2.0, (window.x + window.w - w - 2.0).max(window.x + 2.0)), y.clamp(window.y + 2.0, (window.y + window.h - 30.0).max(window.y + 2.0)));
        handle(cr, s, a, i, part, Rect { x, y, w, h: 28.0 }, true, a.picked == i || inside(&Rect { x, y, w, h: 28.0 }));
    }
    // While a part is held the guide steps aside, so the edges and the part stay in view.
    if a.held.is_some() {
        return;
    }
    // The guide: what to do, the parts not on screen now, and the buttons.
    let hidden: Vec<usize> = (0..list.len()).filter(|&i| at.get(i).is_none_or(|r| r.is_none())).collect();
    let gw = 580.0_f64.min(window.w - 32.0);
    let gh = 150.0 + if hidden.is_empty() { 0.0 } else { 40.0 };
    let g = Rect { x: window.x + (window.w - gw) / 2.0, y: window.y + window.h - gh - 24.0, w: gw, h: gh };
    crate::chrome::soft_shadow(cr, g, 10.0);
    rgb(cr, s.color("colors.popup_bg"));
    crate::chrome::rounded(cr, g, 10.0);
    let _ = cr.fill_preserve();
    rgb(cr, boundary(s));
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    let bold = crate::chrome::frame(s, s.ui_px("popup.font_size") * 1.3, true);
    let mut y = g.y + 14.0;
    text(cr, &layout, &bold, if a.setup.is_some() { "Layout" } else { "Arranging the window" }, fg, g.x + 16.0, (y, 28.0));
    y += 32.0;
    let movable: Vec<&str> = list.iter().filter(|p| p.place.is_some()).map(|p| p.name).collect();
    let says = format!("Drag the {} to a lit edge. The eye hides a part.", movable.join(" or ").to_lowercase());
    crate::popup::clipped(cr, &layout, &f, &says, muted, g.x + 16.0, (y, 22.0), g.w - 32.0);
    y += 26.0;
    text(cr, &layout, &code_font(s), "Tab picks a part · arrows move it · H hides · Enter done", muted, g.x + 16.0, (y, 22.0));
    y += 30.0;
    if !hidden.is_empty() {
        let small = crate::chrome::frame(s, s.ui_px("popup.font_size") * 0.85, true);
        let mut x = g.x + 16.0 + text(cr, &layout, &small, "NOT ON SCREEN NOW", muted, g.x + 16.0, (y, 28.0)) + 12.0;
        for i in hidden {
            let w = handle_w(cr, s, &list[i]);
            if x + w > g.x + g.w - 16.0 {
                break;
            }
            handle(cr, s, a, i, &list[i], Rect { x, y, w, h: 28.0 }, false, a.picked == i);
            x += w + 8.0;
        }
        y += 40.0;
    }
    let _ = y;
    let by = g.y + g.h - 44.0;
    let (next, back) = if a.setup.is_some() { ("Next: keys", Some("Back")) } else { ("Done", None) };
    let mut x = g.x + g.w - 16.0 - button003_w(cr, s, next, "");
    a.hits.push((button003(cr, s, x, by, next, "", true, s.color("colors.on_fill"), boundary(s)), Hit::Next));
    if let Some(back) = back {
        x -= 10.0 + button003_w(cr, s, back, "");
        a.hits.push((button003(cr, s, x, by, back, "", false, fg, boundary(s)), Hit::Back));
    }
    x -= 10.0 + button003_w(cr, s, "Reset", "");
    a.hits.push((button003(cr, s, x, by, "Reset", "", false, fg, boundary(s)), Hit::Reset));
}

fn handle_w(cr: &Context, s: &Settings, part: &Part) -> f64 {
    let layout = pangocairo::functions::create_layout(cr);
    width_of(&layout, &font(s, true), part.name) + 32.0 + if part.show.is_some() { 30.0 } else { 0.0 }
}

/// A part's handle: grip, name, eye. Lit (a lighter fill) while picked or under the pointer;
/// the grip is dimmed when the part stays in place, the eye crossed when it is hidden.
#[allow(clippy::too_many_arguments)]
fn handle(cr: &Context, s: &Settings, a: &mut Arrange, i: usize, part: &Part, r: Rect, on: bool, lit: bool) {
    let layout = pangocairo::functions::create_layout(cr);
    let fg = s.color("colors.fg");
    // The eye shows the switch: a part can be on yet not on screen (no debugging, or another setting hides it).
    let shown = part.show.is_none_or(|k| s.flag(k)) && (on || part.show.is_some());
    let fill = s.color("colors.popup_bg");
    rgb(cr, if lit { crate::themes::mix(fill, fg, 0.14) } else { fill });
    crate::chrome::rounded(cr, r, 6.0);
    let _ = cr.fill_preserve();
    rgb(cr, boundary(s));
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    let ink = if shown { fg } else { s.color("colors.name_tag") };
    // The grip (six dots) only on a part that moves: one that stays has nothing to drag.
    if part.place.is_some() {
        rgb(cr, ink);
        for (dx, dy) in [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0), (5.0, 5.0), (0.0, 10.0), (5.0, 10.0)] {
            cr.arc(r.x + 11.5 + dx, r.y + 9.0 + dy, 1.3, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
    }
    let nw = text(cr, &layout, &font(s, true), part.name, ink, r.x + 28.0, (r.y, r.h));
    if part.place.is_some() && on {
        // The whole handle grabs, its eye excepted (pushed after, so it wins).
        a.hits.push((r, Hit::Grip(i)));
    }
    // A part with no switch (the debug panel shows while debugging) has no eye.
    if part.show.is_none() {
        return;
    }
    // The eye, after a hairline.
    let eye = Rect { x: r.x + 28.0 + nw + 6.0, y: r.y + 2.0, w: 24.0, h: 24.0 };
    rgb(cr, boundary(s));
    cr.rectangle(eye.x - 1.0, r.y + 5.0, 1.0, r.h - 10.0);
    let _ = cr.fill();
    rgb(cr, ink);
    cr.set_line_width(1.4);
    let (cx, cy) = (eye.x + 12.0, eye.y + 12.0);
    let _ = cr.save();
    cr.translate(cx, cy);
    cr.scale(1.0, 0.6);
    cr.arc(0.0, 0.0, 7.0, 0.0, std::f64::consts::TAU);
    let _ = cr.restore();
    let _ = cr.stroke();
    cr.arc(cx, cy, 2.2, 0.0, std::f64::consts::TAU);
    let _ = cr.fill();
    if !shown {
        cr.move_to(cx - 7.0, cy + 6.0);
        cr.line_to(cx + 7.0, cy - 6.0);
        let _ = cr.stroke();
    }
    a.hits.push((eye, Hit::Eye(i)));
}

/// The text a value shows as in a drop zone ("left" → "← left").
pub fn zone_label(value: &'static str) -> &'static str {
    match value {
        "left" => "← left",
        "right" => "right →",
        "top" => "↑ top",
        "bottom" => "↓ bottom",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_part_names_real_settings() {
        for vrex in [true, false] {
            for p in super::parts(vrex) {
                if let Some(k) = p.place {
                    assert!(super::places(k).len() >= 2, "{k} is a choice of edges");
                }
                if let Some(k) = p.show {
                    assert!(crate::settings::DEFS.iter().any(|d| d.key == k && matches!(d.kind, super::Kind::Bool)), "{k} is a switch");
                }
            }
        }
    }
}
