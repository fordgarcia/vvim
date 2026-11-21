// SPDX-License-Identifier: GPL-3.0-or-later
//! Colour themes. A theme is a palette file of `name - #rrggbb` lines (Everforest's
//! `bg0`…`grey2`, or ANSI `Background`, `Red`… as in design 004's theme files), turned
//! into the roles design 004 gives its colours. The roles colour both VVIM's chrome
//! (`chrome_colours`) and Neovim (`runtime/theme.lua`). `bbs` is design 004 itself.
//! Users add themes as `~/.config/vvim/themes/<name>.txt`; Omarchy's installed themes
//! come in as `omarchy/<name>` from their `colors.toml`. NvChad's base46 themes are
//! bundled in one file (`themes/base46.txt`, MIT), one `== name ==` block each.

use crate::settings::rgb;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const BASE46: &str = include_str!("../themes/base46.txt");

/// base46's themes: (name, its palette lines).
fn base46() -> impl Iterator<Item = (&'static str, &'static str)> {
    BASE46.split("\n== ").skip(1).filter_map(|block| {
        let (head, body) = block.split_once('\n')?;
        Some((head.trim_end_matches(" ==").trim(), body))
    })
}

const BUILT_IN: &[(&str, &str)] = &[
    ("base16-ocean", include_str!("../themes/base16-ocean.txt")),
    ("hard-everforest-dark", include_str!("../themes/hard-everforest-dark.txt")),
    ("hard-everforest-light", include_str!("../themes/hard-everforest-light.txt")),
    ("kanagawa-dragon", include_str!("../themes/kanagawa-dragon.txt")),
    ("medium-everforest-dark", include_str!("../themes/medium-everforest-dark.txt")),
    ("medium-everforest-light", include_str!("../themes/medium-everforest-light.txt")),
    ("soft-everforest-dark", include_str!("../themes/soft-everforest-dark.txt")),
    ("soft-everforest-light", include_str!("../themes/soft-everforest-light.txt")),
];

/// Role → colour. Names follow `runtime/theme.lua`.
pub type Roles = BTreeMap<&'static str, u32>;

/// Design 004 §2.
fn bbs() -> Roles {
    [
        ("bg", 0x0b0d0b),
        ("popup", 0x0e110e),
        ("raised", 0x171b17),
        ("select", 0x1e231e),
        ("cursorline", 0x151915),
        ("line", 0x262b25),
        ("box", 0x3d4842),
        ("fg", 0xdcd7c3),
        ("fg2", 0xa7a897),
        ("muted", 0x7f8477),
        ("sage", 0x86A699),
        ("moss", 0x6B9E63),
        ("teal", 0x4C827D),
        ("rose", 0xB06482),
        ("olive", 0xB1BB1C),
        ("sand", 0xB9A05E),
        ("red", 0x99505F),
        ("black", 0x000200),
        ("bar", 0x000200),
        ("rose_text", 0xc47a97),
        ("teal_text", 0x5e9a94),
        ("red_text", 0xb8697a),
        ("hit_bg", 0x3a3a1a),
        ("hit_fg", 0xe8ec9a),
        ("shadow", 0x1f2e1f),
        ("window", 0x0b0d0b),
        // Design 004 gives NORMAL, focus and the wordmark moss, INSERT sand.
        ("accent", 0x6B9E63),
        ("insert", 0xB9A05E),
    ]
    .into_iter()
    .collect()
}

/// HSL saturation, 0–1.
fn saturation(c: u32) -> f64 {
    let ch = |s: u32| ((c >> s) & 0xff) as f64 / 255.0;
    let (r, g, b) = (ch(16), ch(8), ch(0));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    if max == min { 0.0 } else { (max - min) / (1.0 - (2.0 * l - 1.0).abs()) }
}

/// Design 002 §2 ("Rex"): bbs's palette with the editor on the cards' `bg-pane` and the
/// window behind them a shade darker.
fn rex() -> Roles {
    let mut r = bbs();
    r.insert("bg", 0x0e110e);
    r.insert("window", 0x0b0d0b);
    r
}

/// `name - #rrggbb` lines (or Omarchy's `name = "#rrggbb"`); names lower-cased, spaces
/// and parentheses dropped.
fn parse(text: &str) -> BTreeMap<String, u32> {
    text.lines()
        .filter_map(|l| {
            let (name, value) = l.split_once('=').map(|(n, v)| (n, v.trim().trim_matches('"'))).or_else(|| l.rsplit_once('-'))?;
            let key = name.split('(').next()?.trim().to_lowercase().replace(' ', "_");
            Some((key, rgb(value.trim())?))
        })
        .collect()
}

pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let ch = |c: u32, s: u32| (c >> s) & 0xff;
    let m = |s: u32| ((ch(a, s) as f64) * (1.0 - t) + (ch(b, s) as f64) * t).round() as u32;
    (m(16) << 16) | (m(8) << 8) | m(0)
}

fn luminance(c: u32) -> f64 {
    let ch = |s: u32| ((c >> s) & 0xff) as f64 / 255.0;
    0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
}

/// A palette in the roles. `None` when it has neither the Everforest nor the ANSI names.
fn roles(p: &BTreeMap<String, u32>) -> Option<Roles> {
    let get = |k: &str| p.get(k).copied();
    if let Some(bg) = get("bg0") {
        let dark = luminance(bg) < 0.5;
        let (fg, red, yellow) = (get("fg")?, get("red")?, get("yellow")?);
        let ink = if dark { get("bg_dim")? } else { fg };
        return Some(
            [
                ("bg", bg),
                ("popup", get("bg_dim")?),
                ("raised", get("bg1")?),
                ("select", get("bg2")?),
                ("cursorline", get("bg1")?),
                ("line", get("bg3")?),
                ("box", get("bg4")?),
                ("fg", fg),
                ("fg2", get("grey2")?),
                ("muted", get("grey1")?),
                // Everforest's aqua is a second green: titles and tags take its blue-green instead.
                ("sage", get("blue")?),
                ("moss", get("green")?),
                ("teal", get("blue")?),
                ("rose", get("purple")?),
                ("olive", get("orange")?),
                ("sand", yellow),
                ("red", red),
                ("black", ink),
                ("bar", get("bg_dim")?),
                ("rose_text", red),
                ("teal_text", get("blue")?),
                ("red_text", red),
                ("hit_bg", get("bg_yellow")?),
                ("hit_fg", fg),
                ("shadow", mix(get("green")?, bg, 0.75)),
                ("window", if dark { get("bg_dim")? } else { mix(bg, fg, 0.05) }),
                ("accent", get("blue")?),
                ("insert", get("green")?),
            ]
            .into_iter()
            .collect(),
        );
    }
    let bg = get("background")?;
    let fg = get("foreground").or(get("bright_white"))?;
    let black = get("black").unwrap_or(bg);
    // The darkest of the background and ANSI black, for bars and text on fills.
    let deep = if luminance(black) < luminance(bg) { black } else { mix(bg, 0x000000, 0.35) };
    // Muted palettes (kanagawa-dragon) keep their life in the bright half: a hue near grey
    // takes its bright twin when that one has colour.
    let hue = |name: &str| {
        let normal = get(name)?;
        Some(match get(&format!("bright_{name}")) {
            Some(bright) if saturation(normal) < 0.25 && saturation(bright) > saturation(normal) => bright,
            _ => normal,
        })
    };
    let (green, yellow, red) = (hue("green")?, hue("yellow")?, hue("red")?);
    let (cyan, magenta) = (hue("cyan")?, hue("magenta")?);
    // The theme's own accent (Omarchy's colors.toml names one), else its blue.
    let accent = get("accent").or_else(|| hue("blue")).unwrap_or(cyan);
    // Light themes: bars a shade under the background, text on fills in the foreground.
    let light = luminance(bg) > 0.5;
    let (deep, bar) = if light { (fg, mix(bg, fg, 0.08)) } else { (deep, deep) };
    Some(
        [
            ("bg", bg),
            ("popup", if light { mix(bg, fg, 0.03) } else { mix(bg, deep, 0.5) }),
            ("raised", mix(bg, fg, 0.06)),
            ("select", mix(bg, fg, 0.12)),
            ("cursorline", mix(bg, fg, 0.04)),
            ("line", mix(bg, fg, 0.15)),
            ("box", mix(bg, fg, 0.3)),
            ("fg", fg),
            ("fg2", mix(fg, bg, 0.25)),
            ("muted", get("bright_black").filter(|c| (luminance(*c) - luminance(bg)).abs() > 0.2).unwrap_or(mix(fg, bg, 0.45))),
            ("sage", cyan),
            ("moss", green),
            ("teal", cyan),
            ("rose", magenta),
            ("olive", get("orange").or(get("bright_yellow")).unwrap_or(yellow)),
            ("sand", yellow),
            ("red", red),
            ("black", deep),
            ("bar", bar),
            ("rose_text", magenta),
            ("teal_text", cyan),
            ("red_text", red),
            ("hit_bg", mix(bg, yellow, 0.25)),
            ("hit_fg", fg),
            ("shadow", mix(green, bg, 0.75)),
            ("window", if light { mix(bg, fg, 0.05) } else { mix(bg, deep, 0.3) }),
            ("accent", accent),
            ("insert", green),
        ]
        .into_iter()
        .collect(),
    )
}

/// The theme called `name`: `bbs`, a built-in file, or `<themes_dir>/<name>.txt`.
pub fn load(name: &str, themes_dir: &Path) -> Result<Roles, String> {
    match name {
        "bbs" => return Ok(bbs()),
        "rex" => return Ok(rex()),
        _ => {}
    }
    let text = match BUILT_IN.iter().copied().chain(base46()).find(|(n, _)| *n == name) {
        Some((_, text)) => text.to_string(),
        None if name.starts_with("omarchy/") => omarchy_file(name, "colors.toml").and_then(|p| std::fs::read_to_string(p).ok()).ok_or_else(|| format!("theme {name}: Omarchy has no such theme"))?,
        None => std::fs::read_to_string(themes_dir.join(format!("{name}.txt"))).map_err(|_| format!("theme {name}: no such theme (built in: bbs, {})", names().join(", ")))?,
    };
    roles(&parse(&text)).ok_or_else(|| format!("theme {name}: needs Everforest (bg0, fg, red…) or ANSI (Background, Red…) colour names"))
}

/// Whether `text` (a palette file) names enough colours to be a theme.
pub fn valid(text: &str) -> bool {
    roles(&parse(text)).is_some()
}

/// Every theme to pick: `bbs`, the built-in files, then the user's `<dir>/*.txt`.
pub fn all(themes_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = ["bbs", "rex"].into_iter().chain(names()).map(str::to_string).collect();
    let mut own: Vec<String> = std::fs::read_dir(themes_dir)
        .map(|it| it.filter_map(Result::ok).filter_map(|e| e.path().file_stem().filter(|_| e.path().extension().is_some_and(|x| x == "txt")).map(|s| s.to_string_lossy().into_owned())).collect())
        .unwrap_or_default();
    own.sort();
    out.extend(own.into_iter().filter(|n| n != "bbs" && n != "rex" && !names().contains(&n.as_str())));
    let mut omarchy: Vec<String> = omarchy_dirs().iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().filter(|e| e.path().join("colors.toml").is_file()).map(|e| format!("omarchy/{}", e.file_name().to_string_lossy())).collect();
    omarchy.sort();
    omarchy.dedup();
    out.extend(omarchy);
    out
}

/// A file of the installed Omarchy theme `omarchy/<name>`, the user's own copy first.
pub fn omarchy_file(name: &str, file: &str) -> Option<PathBuf> {
    let theme = name.strip_prefix("omarchy/").filter(|n| !n.contains('/'))?;
    omarchy_dirs().into_iter().map(|d| d.join(theme).join(file)).find(|p| p.is_file())
}

/// Where Omarchy keeps themes, the user's own first.
fn omarchy_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    vec![home.join(".config/omarchy/themes"), home.join(".local/share/omarchy/themes"), PathBuf::from("/usr/share/omarchy/themes")]
}

/// A theme's colours for its strip in the themes tray, top to bottom.
pub fn strip(r: &Roles) -> [u32; 5] {
    [r["sand"], r["rose"], r["teal"], r["accent"], r["bg"]]
}

pub fn names() -> Vec<&'static str> {
    BUILT_IN.iter().copied().chain(base46()).map(|(n, _)| n).collect()
}

/// VVIM's colour settings a theme sets (design 004's assignment of roles to parts).
pub fn chrome_colours(r: &Roles) -> Vec<(&'static str, u32)> {
    let role = |k: &str| r[k];
    [
        ("colors.bg", "bg"),
        ("colors.window", "window"),
        ("colors.fg", "fg"),
        ("colors.gap", "line"),
        ("colors.bar", "bar"),
        ("colors.bar_text", "fg2"),
        ("colors.on_fill", "black"),
        ("colors.focus", "accent"),
        ("colors.modified", "sand"),
        ("colors.mode_normal", "accent"),
        ("colors.mode_insert", "insert"),
        ("colors.mode_visual", "rose"),
        ("colors.mode_command", "olive"),
        ("colors.mode_terminal", "teal_text"),
        ("colors.position", "teal"),
        ("colors.wordmark", "accent"),
        ("colors.workspace", "fg"),
        ("colors.workspace_active", "accent"),
        ("colors.add", "sand"),
        ("colors.tools", "rose"),
        ("colors.clock", "fg"),
        ("colors.name_tag", "muted"),
        ("colors.branch", "line"),
        ("colors.project", "raised"),
        ("colors.error", "red_text"),
        ("colors.warning", "sand"),
        ("colors.added", "moss"),
        ("colors.welcome_art", "accent"),
        ("colors.welcome_text", "sage"),
        ("colors.stripe_5", "sage"),
        ("colors.select", "select"),
        ("colors.tree_select_idle", "raised"),
        ("colors.tree_guide", "box"),
        ("colors.tree_toggle", "teal"),
        ("colors.tree_toggle_text", "teal_text"),
        ("colors.icon_folder", "teal_text"),
        ("colors.icon_folder_back", "teal"),
        ("colors.icon_py", "moss"),
        ("colors.icon_ipynb", "rose"),
        ("colors.icon_csv", "teal_text"),
        ("colors.icon_md", "sage"),
        ("colors.icon_lua", "fg2"),
        ("colors.icon_file", "fg2"),
        ("colors.popup_bg", "popup"),
        ("colors.popup_shadow", "black"),
        ("colors.box", "box"),
        ("colors.box_title", "sage"),
        ("colors.picker", "olive"),
        ("colors.keys_tag", "sage"),
        ("colors.run_tag", "moss"),
        ("colors.mode_picker", "teal_text"),
    ]
    .into_iter()
    .map(|(key, r)| (key, role(r)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{DEFS, Settings};

    /// Hue families (red, orange, yellow, green, cyan, blue, purple; greys apart) of `c`.
    fn family(c: u32) -> &'static str {
        // Muted themes (kanagawa-dragon) tint at 15–20 %: still their hue, not grey.
        if saturation(c) < 0.12 {
            return "grey";
        }
        let ch = |s: u32| ((c >> s) & 0xff) as f64;
        let (r, g, b) = (ch(16), ch(8), ch(0));
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let h = if max == r { 60.0 * ((g - b) / (max - min)).rem_euclid(6.0) } else if max == g { 60.0 * ((b - r) / (max - min) + 2.0) } else { 60.0 * ((r - g) / (max - min) + 4.0) };
        ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "red"][[12.0, 45.0, 70.0, 160.0, 200.0, 260.0, 340.0, 361.0].iter().position(|l| h < *l).unwrap_or(7)]
    }

    #[test]
    fn every_theme_spreads_its_hues_over_the_parts() {
        let accents = ["colors.focus", "colors.mode_insert", "colors.mode_visual", "colors.mode_command", "colors.mode_terminal", "colors.added", "colors.error", "colors.keys_tag"];
        for name in names() {
            let roles = load(name, Path::new("")).unwrap();
            let colours = chrome_colours(&roles);
            let mut families: Vec<&str> = accents.iter().map(|k| family(colours.iter().find(|(c, _)| c == k).unwrap().1)).filter(|f| *f != "grey").collect();
            families.sort();
            families.dedup();
            // base46 keeps its authors' palettes; a few (poimandres, falcon…) have only three hues.
            let least = if BUILT_IN.iter().any(|(n, _)| *n == name) { 4 } else { 3 };
            assert!(families.len() >= least, "{name}: the modes and marks are only {families:?}");
            let greens = colours.iter().filter(|(_, c)| family(*c) == "green").count();
            // Some base46 palettes make their cyan a green (gruvbox-material's aqua): theirs to keep.
            assert!(least == 3 || greens <= 8, "{name}: {greens} parts are green");
        }
        let ethereal = roles(&parse("background = \"#060B1E\"\nforeground = \"#ffcead\"\naccent = \"#7d82d9\"\nred = \"#ED5B5A\"\nyellow = \"#E9BB4F\"\ngreen = \"#92a593\"\ncyan = \"#a3bfd1\"\nmagenta = \"#c89dc1\"\n")).unwrap();
        assert_eq!(ethereal["accent"], 0x7d82d9, "Omarchy's own accent leads");
    }

    #[test]
    fn every_built_in_theme_has_every_role() {
        let all = bbs();
        for name in names() {
            let r = load(name, Path::new("/nonexistent")).unwrap();
            for k in all.keys() {
                assert!(r.contains_key(k), "{name} lacks {k}");
            }
        }
    }

    #[test]
    fn rex_puts_the_cards_over_a_darker_window() {
        let r = load("rex", Path::new("/nonexistent")).unwrap();
        assert!(bbs().keys().all(|k| r.contains_key(k)));
        assert!(luminance(r["bg"]) > luminance(r["window"]));
    }

    #[test]
    fn bbs_is_exactly_the_settings_defaults() {
        let s = Settings::default();
        for (key, colour) in chrome_colours(&bbs()) {
            assert!(DEFS.iter().any(|d| d.key == key), "{key} is no setting");
            assert_eq!(s.color(key), colour, "{key}");
        }
    }

    #[test]
    fn light_themes_put_dark_text_on_fills() {
        let r = load("medium-everforest-light", Path::new("/nonexistent")).unwrap();
        assert!(luminance(r["bg"]) > 0.5 && luminance(r["black"]) < 0.5);
        let k = load("kanagawa-dragon", Path::new("/nonexistent")).unwrap();
        assert_eq!(k["bg"], 0x181616);
        assert_eq!(k["black"], 0x0D0C0C, "ANSI black is darker than the background");
    }

    #[test]
    fn omarchy_colors_toml_maps_onto_the_roles() {
        let dark = roles(&parse("mode = \"dark\"\nbackground = \"#1f1f28\"\nforeground = \"#dcd7ba\"\nred = \"#c34043\"\nyellow = \"#c0a36e\"\ngreen = \"#76946a\"\ncyan = \"#6a9589\"\nmagenta = \"#957fb8\"\n")).unwrap();
        assert_eq!((dark["bg"], dark["moss"], dark["rose"]), (0x1f1f28, 0x76946a, 0x957fb8));
        assert!(bbs().keys().all(|k| dark.contains_key(k)));
        let light = roles(&parse("background = \"#eff1f5\"\nforeground = \"#4c4f69\"\nred = \"#d20f39\"\nyellow = \"#df8e1d\"\ngreen = \"#40a02b\"\ncyan = \"#179299\"\nmagenta = \"#8839ef\"\n")).unwrap();
        assert!(luminance(light["bar"]) > 0.5 && luminance(light["black"]) < 0.5, "light bars, dark text on fills");
    }

    #[test]
    fn unknown_themes_say_what_exists() {
        let e = load("nope", Path::new("/nonexistent")).unwrap_err();
        assert!(e.contains("bbs") && e.contains("kanagawa-dragon"), "{e}");
    }
}
