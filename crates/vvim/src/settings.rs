// SPDX-License-Identifier: GPL-3.0-or-later
//! Every setting VVIM has, in one table (`DEFS`): its key, kind, default and the words the
//! settings page shows. Values come from defaults ← `state.lua` (what the settings page
//! saved) ← `vvim.lua` (the user's config, which wins and locks those rows).
//! A new piece of UI adds its rows here; nothing else needs to know the list.

use rmpv::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    Number { min: f64, max: f64 },
    Bool,
    Choice(&'static [&'static str]),
    /// `#rrggbb`.
    Color,
    /// A font family installed here (`mono`: the dropdown lists monospace ones).
    Font { mono: bool },
    /// A folder; the settings page opens the file manager to pick it.
    Folder,
    /// A file or a folder (or a URL, for rices).
    Path,
    /// Comma-separated names; the settings page ticks them in a list.
    List,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Text(String),
    Num(f64),
    Bool(bool),
}

pub struct Def {
    pub key: &'static str,
    pub kind: Kind,
    pub default: &'static str,
    pub label: &'static str,
    pub help: &'static str,
}

const fn def(key: &'static str, kind: Kind, default: &'static str, label: &'static str, help: &'static str) -> Def {
    Def { key, kind, default, label, help }
}

const fn num(min: f64, max: f64) -> Kind {
    Kind::Number { min, max }
}

pub const LAYOUTS: &[&str] = &["grid", "niri", "hyprland", "vertical"];
pub const TOPBAR_EDGES: &[&str] = &["top", "bottom"];
pub const STATUSLINE_EDGES: &[&str] = &["bottom", "top"];
pub const TREE_SIDES: &[&str] = &["left", "right"];
pub const AGENT_FOLLOWS: &[&str] = &["cursor", "line"];
pub const DEBUG_SIDES: &[&str] = &["right", "left", "bottom"];
pub const WINDOW_CONTROLS: &[&str] = &["auto", "on", "off"];
pub const KEYSTROKE_PLACES: &[&str] = &["bottom-right", "bottom-left", "bottom", "top-right", "top-left", "top"];
/// Theme roles (`colors.<name>`).
pub const KEYSTROKE_COLORS: &[&str] = &["focus", "fg", "name_tag", "modified", "warning", "added"];
pub const STATUSLINES: &[&str] = &["vvim", "nvim", "off"];
/// Window styles: `default` is design 004 (BBS), `vrex` is design 002 (Rex).
pub const RICES: &[&str] = &["default", "vrex"];
pub const CORNERS: &[&str] = &["rice", "macos", "square"];
pub const ICON_SETS: &[&str] = &["nerd", "vvim"];
pub const BACKGROUNDS: &[&str] = &["theme", "custom"];
/// Settings VVIM no longer has; a state.lua or vvim.lua still holding them loads without an error.
const RETIRED: &[&str] = &["welcome.hint", "colors.welcome_hint", "colors.welcome_shadow", "colors.stripe_1", "colors.stripe_2", "colors.stripe_3", "colors.stripe_4"];
pub const POPUP_STYLES: &[&str] = &["vrex", "default"];
pub const NEOVIM_SOURCES: &[&str] = &["auto", "system", "vvim"];

/// The settings page's sections, in order; `section` puts each setting in one.
/// In design 002's groups (§11.2): look, work, system (`section_group`).
pub const SECTIONS: &[&str] = &[
    "appearance", "bars", "motion", "theme editor", "editor", "layout", "sidebar / tree", "keybinds", "plugins", "share", "warnings", "debug",
    "nvim view", "nvim editing", "nvim files", "nvim search", "nvim other", "nvim keymaps",
];

/// Neovim's option groups (its `:options` window's, via vvim-better-settings.nvim) folded
/// into the settings page's few Neovim sections; a group Neovim adds or renames lands in "nvim other".
fn neovim_section(group: &str) -> &'static str {
    match group {
        "displaying text" | "syntax, highlighting and spelling" | "multiple windows" | "multiple tab pages" | "messages and info" | "using the mouse" | "terminal" | "GUI" => "nvim view",
        "editing text" | "tabs and indenting" | "folding" | "selecting text" | "command line editing" | "mapping" => "nvim editing",
        "reading and writing files" | "the swap file" | "diff mode" | "running make and jumping to errors (quickfix)" | "executing external commands" => "nvim files",
        "moving around, searching and patterns" | "tags" => "nvim search",
        _ => "nvim other",
    }
}

thread_local! {
    /// Each Neovim option row's group (`nvim:<name>` → Neovim's group name), from `neovim_def`.
    static NEOVIM_GROUPS: std::cell::RefCell<std::collections::HashMap<&'static str, &'static str>> = Default::default();
}

fn neovim_group(key: &str) -> Option<&'static str> {
    NEOVIM_GROUPS.with_borrow(|g| g.get(key).copied())
}

/// A settings-page row for Neovim option `name` (`kind`: Neovim's "boolean", "number" or
/// "string"; `choices`: the values a string takes, when Neovim lists them). Numbers are typed,
/// as their ranges aren't known. Its value lives in Neovim; `Settings::set_neovim` mirrors it.
pub fn neovim_def(name: &str, group: &str, help: &str, kind: &str, choices: &[String], default: &str) -> &'static Def {
    thread_local! {
        static SEEN: std::cell::RefCell<std::collections::HashMap<String, &'static Def>> = Default::default();
    }
    SEEN.with_borrow_mut(|seen| {
        *seen.entry(name.to_string()).or_insert_with(|| {
            let leak = |t: &str| -> &'static str { Box::leak(t.to_string().into_boxed_str()) };
            let key = leak(&format!("nvim:{name}"));
            let kind = match kind {
                "boolean" => Kind::Bool,
                "string" if !choices.is_empty() => Kind::Choice(Box::leak(choices.iter().map(|c| leak(c)).collect::<Vec<_>>().into_boxed_slice())),
                _ => Kind::Text,
            };
            NEOVIM_GROUPS.with_borrow_mut(|g| g.insert(key, leak(group)));
            Box::leak(Box::new(def(key, kind, leak(default), &key[5..], leak(help))))
        })
    })
}

/// Options VVIM sets itself from its own rows (bars, message line, relative numbers): a Neovim
/// row for them would be undone by the next settings change.
pub const VVIM_OWNS: &[&str] = &["laststatus", "showmode", "ruler", "cmdheight", "showtabline", "relativenumber"];

/// The row that adds a keymap from one typed line ("n <leader>w <cmd>w<cr>").
pub fn neovim_add_def() -> &'static Def {
    static ADD: Def = def("nvimkey:add", Kind::Text, "", "add a keymap", "Type the mode, the keys and what they do: n <leader>w <cmd>w<cr>");
    NEOVIM_GROUPS.with_borrow_mut(|g| g.insert("nvimkey:add", "add"));
    &ADD
}

/// A settings-page row for a Neovim keymap (`mode`: n, i, v or t); its value is what the keys do.
pub fn neovim_key_def(mode: &str, lhs: &str, does: &str) -> &'static Def {
    let mode_name = match mode {
        "n" => "normal",
        "i" => "insert",
        "v" => "visual",
        "t" => "terminal",
        _ => "",
    };
    let key: &'static str = Box::leak(format!("nvimkey:{mode} {lhs}").into_boxed_str());
    let help = format!("{mode_name} · {does}");
    NEOVIM_GROUPS.with_borrow_mut(|g| g.insert(key, Box::leak(format!("{mode_name} mode").into_boxed_str())));
    // shortcut: leaks one Def per keymap each time the page opens; cache by key if the page is opened hundreds of times a session.
    Box::leak(Box::new(def(key, Kind::Text, "", &key[10..], Box::leak(help.into_boxed_str()))))
}

/// A section's group on the vrex settings page.
pub fn section_group(section: &str) -> &'static str {
    match section {
        "appearance" | "bars" | "motion" | "theme editor" => "look",
        "editor" | "layout" | "sidebar / tree" | "keybinds" => "work",
        s if s.starts_with("nvim ") => "neovim",
        _ => "system",
    }
}

/// The first-start window's sections (`setup_section` fills them).
/// The first-start setup's steps (design 005); welcome and done have no rows, `popup::SettingsPage` draws them.
pub const SETUP_SECTIONS: &[&str] = &["welcome", "look", "layout", "keys", "plugins", "done"];

/// The browser's own settings page (Alt+, with the browser tile focused); `web_section` fills it.
pub const WEB_SECTIONS: &[&str] = &["general", "search", "privacy", "permissions", "scripts", "memory", "look", "keybinds"];

/// Filter lists offered in the settings (`browser.blocklists`): (address, name).
pub const KNOWN_BLOCKLISTS: &[(&str, &str)] = &[
    ("https://easylist.to/easylist/easylist.txt", "EasyList (ads)"),
    ("https://easylist.to/easylist/easyprivacy.txt", "EasyPrivacy (trackers)"),
    ("https://ublockorigin.github.io/uAssets/filters/filters.txt", "uBlock filters"),
    ("https://ublockorigin.github.io/uAssets/filters/privacy.txt", "uBlock privacy"),
    ("https://ublockorigin.github.io/uAssets/filters/badware.txt", "uBlock badware risks"),
    ("https://ublockorigin.github.io/uAssets/filters/quick-fixes.txt", "uBlock quick fixes"),
    ("https://ublockorigin.github.io/uAssets/filters/annoyances-cookies.txt", "uBlock cookie notices"),
    ("https://secure.fanboy.co.nz/fanboy-annoyance.txt", "Fanboy's annoyances"),
    ("https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=1&mimetype=plaintext", "Peter Lowe's list"),
];

/// Search engines that don't profile you; `browser::target` has their addresses.
pub const ENGINES: &[&str] = &["duckduckgo", "brave", "startpage", "mojeek"];

const SETUP_LOOK: &[&str] = &["rice", "theme", "theme.omarchy", "ui.scale"];
const SETUP_LAYOUT: &[&str] = &[
    "layout", "tree.side", "topbar.edge", "statusline.edge", "topbar.show", "topbar.wordmark", "topbar.clock", "topbar.tools", "topbar.tree_toggle", "tree.open", "statusline.source", "tiles.name_tags", "welcome.show", "welcome.quotes", "message_line", "statusline.commandline", "cmdline.popup", "zen",
];

pub fn setup_section(key: &str) -> Option<&'static str> {
    match key {
        k if SETUP_LOOK.contains(&k) => Some("look"),
        k if SETUP_LAYOUT.contains(&k) => Some("layout"),
        "editor.vim_keys" => Some("keys"),
        k if k.starts_with("plugin:") || k.starts_with("github:") => Some("plugins"),
        "plugins.browser" | "plugins.lazy_load" | "plugins.idle_minutes" => Some("plugins"),
        _ => None,
    }
}

pub fn web_section(key: &str) -> Option<&'static str> {
    if key.starts_with("script:") {
        return Some("scripts");
    }
    if let Some(action) = key.strip_prefix("bind.") {
        return (action == "browser" || action.starts_with("web_")).then_some("keybinds");
    }
    Some(match key.strip_prefix("browser.")? {
        "search" => "search",
        "private" | "adblock" | "adblock_off" | "blocklists" | "third_party_cookies" | "tracking_prevention" | "https_only" | "strip_tracking" | "gpc" | "webrtc" | "javascript" | "resist_fingerprinting" | "canvas_readback" | "webgl" | "prefetch" => "privacy",
        "permission_prompts" | "camera" | "location" | "notifications" | "site_permissions" | "popups" | "autoplay" => "permissions",
        "address_bar" | "private_mark" | "zoom" | "font_size" | "smooth_scroll" => "look",
        "live_tabs" | "memory_limit" | "page_cache" => "memory",
        "scripts_off" => "scripts",
        _ => "general",
    })
}

/// Whether setting `key` does anything in the current rice: the settings page lists only
/// those. vrex has no top bar or statusline (its panes carry a header and a footer), and
/// the default rice has no cards.
pub fn applies(key: &str, vrex: bool) -> bool {
    let default_only = key.starts_with("topbar.") && key != "topbar.wordmark"
        || key.starts_with("statusline.visualizer")
        || matches!(
            key,
            "statusline.source" | "statusline.edge" | "statusline.height" | "statusline.project" | "statusline.lsp" | "statusline.filetype" | "statusline.notebook" | "statusline.python" | "statusline.icon_size" | "statusline.commandline" | "tiles.gap" | "tiles.title_bar" | "tiles.name_tags" | "popup.dim" | "ui.font"
        );
    let vrex_only = matches!(key, "rice.font" | "rice.gap" | "rice.pane_actions" | "rice.pane_path" | "rice.contents_button" | "rice.preview_button" | "rice.message_row" | "rice.footer" | "rice.popups");
    if vrex { !default_only } else { !vrex_only }
}

/// Design 003: a setting's named group on its page and the setting it hangs under (drawn
/// indented, with a guide line). Unlisted settings form one unnamed group per page.
pub fn group(key: &str) -> (&'static str, Option<&'static str>) {
    if let Some(g) = neovim_group(key) {
        return (g, None);
    }
    match key {
        "theme" | "window.opaque" => ("colour", None),
        "theme.omarchy" => ("colour", Some("theme")),
        "window.transparency" => ("colour", Some("window.opaque")),
        "rice" => ("frame", None),
        "rice.font" | "rice.gap" | "rice.pane_actions" | "rice.pane_path" | "rice.contents_button" | "rice.preview_button" | "rice.message_row" | "rice.footer" | "rice.popups" => ("frame", Some("rice")),
        "icons" => ("icons", None),
        "rice.corners" => ("corners", None),
        "rice.radius" => ("corners", Some("rice.corners")),
        k if k.starts_with("code.") => ("code text", None),
        "ui.font" | "ui.size" | "ui.scale" | "popup.font_size" => ("interface text", None),
        "plugins.lsp_install" | "plugins.browser" | "plugins.lazy_load" | "plugins.thumbnails" | "plugins.card_width" => ("built in", None),
        "plugins.idle_minutes" => ("built in", Some("plugins.lazy_load")),
        k if k.starts_with("plugin:") => ("lazy.nvim", None),
        "welcome.show" => ("welcome", None),
        k if k.starts_with("welcome.") => ("welcome", Some("welcome.show")),
        "background" => ("background", None),
        k if k.starts_with("background.") => ("background", Some("background")),
        "topbar.show" => ("top bar", None),
        "topbar.edge" | "topbar.height" | "topbar.wordmark" | "topbar.clock" | "topbar.tools" | "topbar.window_controls" | "topbar.font_size" | "topbar.icon_size" => ("top bar", Some("topbar.show")),
        "statusline.source" => ("statusline", None),
        "statusline.edge" | "statusline.height" | "statusline.font_size" | "statusline.icon_size" => ("statusline", Some("statusline.source")),
        "statusline.visualizer" => ("visualizer", None),
        k if k.starts_with("statusline.visualizer_") => ("visualizer", Some("statusline.visualizer")),
        "message_line" | "cmdline.popup" | "statusline.commandline" => ("command line", None),
        k if k.starts_with("statusline.") => ("statusline segments", None),
        "keystrokes.show" => ("keystrokes", None),
        k if k.starts_with("keystrokes.") => ("keystrokes", Some("keystrokes.show")),
        "zen" => ("zen", None),
        "motion.smooth_scroll" | "motion.popup_fade" => ("animation", None),
        "cursor.blink" => ("cursor", None),
        "editor.vim_keys" | "editor.completion" | "editor.signature" | "editor.hover" => ("typing", None),
        "neovim.source" => ("neovim", None),
        "editor.gutter_match" | "editor.relative_numbers" | "editor.end_of_buffer" => ("gutter", None),
        "notebook.enabled" => ("notebooks", None),
        k if k.starts_with("notebook.") => ("notebooks", Some("notebook.enabled")),
        "agent.follow_speed" => ("agent mode", Some("agent.follow")),
        "agent.idle" => ("agent mode", Some("agent.live_tile")),
        k if k.starts_with("agent.") => ("agent mode", None),
        "pdf.render" | "image.render" | "document.color_mode" | "contents.width" => ("documents", None),
        "layout" => ("layout", None),
        // Peeking only happens in the scrolling layouts.
        "tiles.peek" | "tiles.peek_tags" => ("layout", Some("layout")),
        "tiles.edit_mode" => ("arrange", None),
        "tiles.gap" | "tiles.padding_top" | "tiles.terminal_padding" => ("spacing", None),
        "tiles.focus_line" | "tiles.unfocused_dim" => ("focus", None),
        "tiles.hscrollbar" => ("scrolling", None),
        "tiles.title_bar" | "tiles.name_tags" => ("tile labels", None),
        "tiles.name_tag_size" => ("tile labels", Some("tiles.name_tags")),
        "tree.open" => ("sidebar", None),
        "tree.width" | "tree.side" | "topbar.tree_toggle" => ("sidebar", Some("tree.open")),
        "tree.font_size" | "tree.icon_size" | "tree.row_height" | "tree.header_height" => ("tree sizes", None),
        "tree.guides" | "tree.git_marks" | "tree.show_hidden" | "tree.workspace_tiles" => ("tree rows", None),
        "debug.side" => ("debug panel", None),
        "debug.width" | "debug.height" => ("debug panel", Some("debug.side")),
        "share.export_rice" => ("export", None),
        k if k.starts_with("share.") => ("import", None),
        "warn.agent_close" => ("warnings", None),
        "colors.bg" | "colors.window" | "colors.fg" | "colors.gap" | "colors.focus" | "colors.modified" | "colors.select" | "colors.name_tag" => ("basics", None),
        "colors.on_fill" | "colors.mode_picker" | "colors.position" => ("mode blocks", None),
        k if k.starts_with("colors.mode_") => ("mode blocks", None),
        "colors.wordmark" | "colors.workspace" | "colors.workspace_active" | "colors.add" | "colors.tools" | "colors.clock" | "colors.stripe_5" => ("top bar colours", None),
        "colors.bar" | "colors.bar_text" | "colors.branch" | "colors.project" | "colors.error" | "colors.warning" | "colors.added" => ("statusline colours", None),
        k if k.starts_with("colors.tree_") => ("tree colours", None),
        k if k.starts_with("colors.icon_") => ("file icons", None),
        "popup.dim" | "colors.popup_bg" | "colors.popup_shadow" | "colors.box" | "colors.box_title" | "colors.picker" | "colors.folder_tag" | "colors.keys_tag" | "colors.run_tag" => ("popup colours", None),
        k if k.starts_with("colors.welcome_") => ("welcome colours", None),
        _ => ("", None),
    }
}

/// The order of `group`'s groups on a page.
pub const GROUPS: &[&str] = &[
    "colour", "background", "frame", "corners", "icons", "code text", "interface text", "welcome",
    "top bar", "statusline", "statusline segments", "visualizer", "command line", "keystrokes", "zen",
    "animation", "cursor",
    "typing", "neovim", "gutter", "notebooks", "agent mode", "documents",
    "layout", "arrange", "spacing", "focus", "scrolling", "tile labels",
    "sidebar", "tree sizes", "tree rows",
    "debug panel", "import", "export", "warnings",
    "basics", "mode blocks", "top bar colours", "statusline colours", "tree colours", "file icons", "popup colours", "welcome colours",
    "built in", "lazy.nvim",
];

/// A number's unit, from the first word of its help ("px between…", "ms a scroll…").
/// Design 006: why a setting does nothing right now; its row is dimmed with this as its help.
pub fn inert(s: &Settings, key: &str) -> Option<&'static str> {
    let vrex = crate::chrome::vrex(s);
    match key {
        "rice.radius" if s.text("rice.corners") == "square" || s.text("rice.corners") == "rice" && !vrex => Some("Off while the corners are square."),
        "tiles.name_tags" if !vrex && s.flag("tiles.title_bar") => Some("Off while the title bars name the files."),
        k if k.starts_with("background.") && s.text("background") != "custom" => Some("Off while the background is the theme's colour."),
        "icons" if s.text("icons") == "nerd" && crate::chrome::nerd_family().is_none() => Some("No Nerd Font installed: VVIM's own icons show."),
        _ => None,
    }
}

pub fn unit(help: &str) -> &'static str {
    let first = help.strip_prefix("vrex: ").unwrap_or(help).split([' ', ';', ',']).next().unwrap_or("");
    match first {
        "px" => "px",
        "ms" => "ms",
        "seconds" => "s",
        "%" => "%",
        "MB" => "MB",
        _ => "",
    }
}

/// The settings page's help line for `key`: its own short form when the help's first clause is
/// too long for a line, else that clause without the rice note or the unit (the number field
/// shows it), as a sentence. The full help stays in `vvim.lua`.
pub fn short_help(key: &str, help: &str) -> String {
    let short = match key {
        "theme" => "The colour scheme.",
        "theme.omarchy" => "Use Omarchy's current theme.",
        "code.font" => "The tiles' text.",
        "code.size" => "The tiles' text size.",
        "tiles.hscrollbar" => "With wrap off, a bar under a tile whose lines are wider than it.",
        "contents.width" => "Of the contents panel: a PDF's, Markdown file's or notebook's headings.",
        "rice" => "Bars and tags, or cards and a sidebar.",
        "rice.corners" => "Rounded, macOS-smooth or square.",
        "rice.popups" => "Design 003 popups, or the earlier boxed ones.",
        "window.opaque" => "No see-through or blur.",
        "window.transparency" => "How see-through the backgrounds are.",
        "editor.gutter_match" => "Line numbers and signs on the editor's background.",
        "neovim.source" => "Which Neovim runs: yours, or VVIM's own.",
        "notebook.plots" => "Plots and images under their cells.",
        "notebook.table_scroll" => "Wide tables scroll sideways.",
        "warn.agent_close" => "Ask before closing an agent: it can't come back.",
        "agent.commands" => "Agent programs agent mode offers, comma separated.",
        "layout" => "How tiles are arranged.",
        "tiles.peek_tags" => "Tiles out of view show as strips at the edge.",
        "topbar.window_controls" => "Minimize, maximize and close in the top bar.",
        "plugins.lsp_install" => "Install a language's server on its first file.",
        "plugins.browser" => "Web pages in a tile.",
        "plugins.lazy_load" => "Heavy parts start on first use and stop when idle.",
        "plugins.thumbnails" => "Pictures and stars on Discover's cards.",
        "agent.signs" => "+ and − beside the lines the agent changed.",
        "browser.memory_limit" => "MB per page before WebKit frees memory.",
        "browser.private" => "Nothing is written to disk.",
        "browser.blocklists" => "Ad block lists, comma separated.",
        "browser.resist_fingerprinting" => "Pages see a generic Safari on a Mac.",
        "browser.permission_prompts" => "Ask when a page wants the camera, location or alerts.",
        "share.import_vscode" => "Themes, snippets and extensions from VS Code.",
        "statusline.commandline" => "Commands and messages in the statusline's middle.",
        "rice.pane_actions" => "Split, pop out, maximize and close in each pane's header.",
        "rice.pane_path" => "The file's folder after its name in each pane's header.",
        "code.bold" => "Keywords and functions in bold, as the colour scheme asks.",
        "zen" => "Hides the bars, name tags and tree.",
        "editor.hover" => "Resting the mouse on a name shows its type and docs.",
        "agent.live_tile" => "The files the agent writes open in a tile beside it.",
        "agent.idle" => "Seconds without a change before the file tile closes.",
        "tiles.peek" => "How much of the next column or row shows at the edge.",
        "welcome.quotes" => "A changing quote under the welcome logo.",
        "background" => "The theme's colour, or pictures.",
        "background.logo_image" => "The picture in the welcome logo's letters.",
        "background.dim" => "How much the theme's colour covers the picture.",
        "statusline.source" => "VVIM draws it, your config draws it, or none.",
        "statusline.edge" => "The window's bottom edge, or the top.",
        "browser.tracking_prevention" => "Cross-site trackers lose their cookies.",
        "browser.https_only" => "Pages load over https:// when the site has it.",
        "share.import_rice" => "A folder or git URL with settings, themes and plugins.",
        "share.export_rice" => "Your settings, themes and plugins, into a folder.",
        _ => "",
    };
    if !short.is_empty() {
        return short.into();
    }
    let h = help.strip_prefix("vrex: ").unwrap_or(help);
    // The unit's whole first word goes ("seconds", not just its "s").
    let first = h.split([' ', ';', ',']).next().unwrap_or("");
    let h = if unit(h).is_empty() { h } else { h[first.len()..].trim_start_matches([' ', ';', ',']) };
    let clause = h.split("; ").next().unwrap_or(h).trim().trim_end_matches('.');
    // A long clause loses its closing aside "(…)": the full help is in vvim.lua.
    let clause = match clause.rfind(" (") {
        Some(i) if clause.len() > 60 && clause.ends_with(')') => &clause[..i],
        _ => clause,
    };
    let mut out: String = clause.chars().take(1).flat_map(char::to_uppercase).chain(clause.chars().skip(1)).collect();
    if !out.is_empty() {
        out.push('.');
    }
    out
}

pub fn section(key: &str) -> &'static str {
    match key {
        k if k.starts_with("nvimkey:") => "nvim keymaps",
        k if k.starts_with("nvim:") => neovim_section(neovim_group(k).unwrap_or("")),
        k if k.starts_with("colors.") || k == "popup.dim" => "theme editor",
        k if k.starts_with("tree.") || k == "topbar.tree_toggle" => "sidebar / tree",
        k if k.starts_with("topbar.") || k.starts_with("statusline.") || k == "message_line" || k == "cmdline.popup" || k == "zen" || k.starts_with("keystrokes.") => "bars",
        k if k == "layout" || k.starts_with("tiles.") => "layout",
        "cursor.blink" | "motion.smooth_scroll" | "motion.popup_fade" => "motion",
        k if k.starts_with("editor.") || k.starts_with("neovim.") || k.starts_with("agent.") || k.starts_with("notebook.") || k.starts_with("pdf.") || k.starts_with("image.") || k.starts_with("document.") || k.starts_with("contents.") => "editor",
        k if k.starts_with("debug.") => "debug",
        k if k.starts_with("plugins.") || k.starts_with("plugin:") || k.starts_with("github:") => "plugins",
        k if k.starts_with("share.") => "share",
        k if k.starts_with("warn.") => "warnings",
        k if k.starts_with("bind.") => "keybinds",
        _ => "appearance",
    }
}

pub const DEFS: &[Def] = &[
    def("theme", Kind::Text, "kanagawa-dragon", "theme", "bbs, rex, base16-ocean, kanagawa-dragon, {hard,medium,soft}-everforest-{dark,light}, a ~/.config/vvim/themes/<name>.txt, or omarchy/<name> for an installed Omarchy theme"),
    def("rice", Kind::Choice(RICES), "default", "rice", "default: top bar, statusline and name tags · vrex: a sidebar, and panes as cards with their own header, message row and footer"),
    def("rice.font", Kind::Font { mono: false }, "Inter", "frame font", "vrex: sidebar, pane titles and settings labels (the code stays in the code font)"),
    def("icons", Kind::Choice(ICON_SETS), "nerd", "icons", "nerd: a Nerd Font's icons and file-type devicons, when one is installed (else VVIM's own) · vvim: VVIM's own icons"),
    def("rice.corners", Kind::Choice(CORNERS), "rice", "corner style", "rice: each rice's own (default: square, vrex: round) · macos: smooth continuous corners, as macOS draws them · square: none"),
    def("rice.radius", num(0.0, 24.0), "8", "corner radius", "vrex: px radius of the panes, popups and controls; 0 = square"),
    def("rice.gap", num(0.0, 40.0), "8", "pane gap", "vrex: px between the cards and around the window"),
    def("rice.pane_path", Kind::Bool, "false", "pane path", "vrex: the file's folder (a terminal's: its folder) after the name in each pane's header"),
    def("rice.pane_actions", Kind::Bool, "true", "pane buttons", "vrex: split right, split below, pop out, maximize and close in each pane's header"),
    def("rice.contents_button", Kind::Bool, "true", "contents button", "vrex: a contents button in the header of PDF, Markdown and notebook panes; Alt+Shift+O opens the contents too"),
    def("rice.preview_button", Kind::Bool, "true", "preview button", "vrex: a preview button in the header of Markdown and HTML panes; Alt+R opens the preview too"),
    def("rice.message_row", Kind::Bool, "true", "message row", "vrex: the command line and notices in the focused pane's ❯ row; off = Neovim's message line at the bottom"),
    def("rice.footer", Kind::Bool, "true", "pane footer", "vrex: mode, file, git and diagnostics under each pane"),
    def("rice.popups", Kind::Choice(POPUP_STYLES), "vrex", "popup style", "vrex: design 003 (outlined search field, group headings, plain buttons) · default: the earlier vrex popups (boxed lists, [ bracketed ] buttons)"),
    def("window.opaque", Kind::Bool, "true", "opaque window", "turn off the compositor's transparency and blur (Hyprland/Omarchy) so the theme's background shows"),
    def("window.transparency", num(0.0, 0.9), "0", "transparency", "how see-through the backgrounds are (tiles, bars, tree, popups), with the compositor's blur behind; text, icons and plots stay solid; 0 = off"),
    def("theme.omarchy", Kind::Bool, "false", "follow Omarchy", "use Omarchy's current theme and follow its switches; off = the theme set above"),
    def("code.font", Kind::Font { mono: true }, "Monospace", "code font", "font family of the tiles' text"),
    def("code.size", num(6.0, 48.0), "14", "code size", "px; Alt+= / Alt+- change it"),
    def("code.line_height", num(1.0, 3.0), "1.7", "line height", "times the code size"),
    def("code.bold", Kind::Bool, "true", "bold code", "keywords, functions… in bold where the colour scheme asks for it; off: never"),
    def("code.italic", Kind::Bool, "true", "italic code", "comments… in italics where the colour scheme asks for it; off: never"),
    def("editor.gutter_match", Kind::Bool, "true", "matching gutter", "line numbers and signs on the editor's background, whatever the colour scheme sets"),
    def("ui.font", Kind::Font { mono: false }, "Sans", "interface font", "bars and popups"),
    def("ui.size", num(8.0, 32.0), "11", "interface size", "px; the parts below set 0 to use it"),
    def("ui.scale", num(50.0, 300.0), "74", "zoom", "% for the whole window, code included, like a browser's zoom; Alt+Ctrl+= / Alt+Ctrl+- / Alt+Ctrl+0"),
    def("topbar.font_size", num(0.0, 32.0), "12", "top bar text", "px; 0 = interface size"),
    def("topbar.icon_size", num(8.0, 40.0), "16", "top bar icons", "px"),
    def("statusline.font_size", num(0.0, 32.0), "12", "statusline text", "px; 0 = interface size"),
    def("statusline.icon_size", num(8.0, 40.0), "12", "statusline icons", "px"),
    def("tree.font_size", num(0.0, 32.0), "15", "tree text", "px; 0 = interface size"),
    def("tree.icon_size", num(8.0, 40.0), "13", "tree icons", "px"),
    def("tiles.edit_mode", Kind::Bool, "false", "edit mode", "drag the sidebar or tree, the bars and the debug panel to an edge, and hide parts by their eye, as KDE Plasma's edit mode; Alt+Shift+G; it ends with Done or Esc and isn't kept"),
    def("tiles.name_tag_size", num(0.0, 32.0), "0", "name tag text", "px; 0 = interface size"),
    def("popup.font_size", num(0.0, 32.0), "15", "popup text", "px (popups, settings, debug panel); 0 = interface size"),
    def("zen", Kind::Bool, "false", "zen mode", "hides the top bar, statusline, message line, name tags and tree; Alt+Shift+Z toggles"),
    def("keystrokes.show", Kind::Bool, "true", "show keystrokes", "shows the keys you press in a corner (screencasts); Alt+Shift+K toggles"),
    def("keystrokes.max", num(1.0, 32.0), "5", "keystrokes shown", "the newest keys kept in the box"),
    def("keystrokes.seconds", num(0.5, 10.0), "2", "keystrokes stay", "seconds after the last key"),
    def("keystrokes.place", Kind::Choice(KEYSTROKE_PLACES), "bottom-right", "keystrokes place", "corner of the tiles"),
    def("keystrokes.size", num(0.0, 48.0), "0", "keystrokes text", "px; 0 = interface size"),
    def("keystrokes.color", Kind::Choice(KEYSTROKE_COLORS), "focus", "keystrokes colour", "a theme colour, so it follows theme changes"),
    def("keystrokes.background", Kind::Bool, "false", "keystrokes background", "the box behind the keys; off = text only"),
    def("editor.vim_keys", Kind::Bool, "true", "Vim keys", "off: no modes, you always type; Ctrl+S save, Ctrl+Z/Y undo/redo, Ctrl+A all, Ctrl+F find, Shift+arrows or the mouse select, Ctrl+C/X/V"),
    def("neovim.source", Kind::Choice(NEOVIM_SOURCES), "auto", "Neovim", "auto: your nvim when it is 0.10 or newer, else the one VVIM downloaded · system · vvim (VVIM's own, in ~/.local/share/vvim/nvim); on restart"),
    def("editor.completion", Kind::Bool, "true", "completion", "suggestions while typing, with their docs (VVIM's default config)"),
    def("editor.signature", Kind::Bool, "true", "signature help", "a function's parameters while typing its arguments (VVIM's default config); applies on restart"),
    def("editor.hover", Kind::Bool, "true", "hover info", "resting the mouse on a name shows its type and docs from the language server; Alt+I: at the cursor"),
    def("editor.end_of_buffer", Kind::Bool, "false", "end-of-file tildes", "Vim's ~ on the empty lines after a file's last line (fillchars eob)"),
    def("editor.relative_numbers", Kind::Bool, "false", "relative line numbers", "numbers count from the cursor line (Vim's relativenumber)"),
    def("notebook.enabled", Kind::Bool, "true", "notebooks", ".ipynb files open as cells (off: as JSON); reopen the file to apply"),
    def("notebook.python", Kind::Text, "", "notebook Python", "runs the kernel (needs jupyter_client + ipykernel); empty: the Python Alt+R uses (chosen for the folder, $VIRTUAL_ENV, the nearest virtualenv, python3), the first with Jupyter"),
    def("notebook.plots", Kind::Bool, "true", "plots and images", "draw image outputs (matplotlib) under their cell, and images in Markdown cells (files beside the notebook, pasted PNGs)"),
    def("notebook.boxes", Kind::Bool, "true", "cell boxes", "a border round each code cell, lit on the current one; off: a line between cells"),
    def("notebook.plot_rows", num(4.0, 60.0), "16", "plot height", "most text rows a plot takes"),
    def("notebook.plot_theme", Kind::Bool, "true", "themed plots", "matplotlib in the theme's colours on a clear background; restart the kernel to apply"),
    def("notebook.output_lines", num(1.0, 500.0), "40", "output lines", "most lines shown per output; the rest is counted"),
    def("notebook.table_scroll", Kind::Bool, "true", "wide tables scroll", "a table wider than the tile scrolls sideways (sideways wheel or Shift+wheel) with a bar under it; off: it is cut at the tile's edge"),
    def("warn.agent_close", Kind::Bool, "true", "closing an agent", "ask before an agent's tile or sidebar row ends it: a closed agent can't be brought back"),
    def("agent.commands", Kind::List, "codex, gemini, aider, opencode, goose, amp, crush, cursor-agent, qwen", "agent commands", "coding-agent programs Alt+Shift+A offers, comma separated (each a command, arguments allowed); the installed ones are listed"),
    def("agent.live_tile", Kind::Bool, "true", "agent's files", "agent mode (Alt+Shift+A): the files the agent writes open in a tile beside it"),
    def("agent.follow", Kind::Choice(AGENT_FOLLOWS), "cursor", "agent follow", "cursor: each save is replayed, the cursor walking through the changed lines (added and changed ones lit) · line: the file tile jumps to the first line the agent changed; line when the system asks for reduced motion"),
    def("agent.follow_speed", num(0.0, 200.0), "30", "follow speed", "agent follow = cursor: ms per changed line, sped up so a save replays in about 1.5 s at most; 0 = from change to change"),
    def("agent.idle", num(2.0, 300.0), "10", "agent idle", "seconds without a file change before the agent's file tile closes; the next change opens it again"),
    def("agent.signs", Kind::Bool, "true", "agent signs", "+ in the sign column on the lines the agent added or changed, − where it removed lines, counted from the file as it was before the agent's first write; they go when the agent ends"),
    def("debug.width", num(240.0, 900.0), "400", "debug panel width", "px; the panel shows from F5 until Shift+F5 after the session"),
    def("debug.side", Kind::Choice(DEBUG_SIDES), "right", "debug panel place", "the window's right or left edge, or under the tiles"),
    def("debug.height", num(120.0, 900.0), "260", "debug panel height", "px, when it is under the tiles"),
    def("layout", Kind::Choice(LAYOUTS), "grid", "layout", "grid: equal cells · niri: scrolling columns · hyprland: dwindle splits · vertical: rows scrolling up and down"),
    def("tiles.gap", num(0.0, 40.0), "1", "gap", "px between tiles"),
    def("tiles.padding_top", num(0.0, 40.0), "10", "top padding", "px above each tile's text"),
    def("tiles.hscrollbar", Kind::Bool, "true", "sideways scrollbar", "with wrap off (Alt+W), a bar under a tile whose lines are wider than it; drag or click it to scroll sideways (Shift+wheel too)"),
    def("tiles.terminal_padding", num(0.0, 40.0), "12", "terminal padding", "px left and right of a terminal's text"),
    def("tiles.peek", num(0.0, 200.0), "48", "peek", "px of the next column (niri) or row (vertical) showing at the window's edge; 0 = none"),
    def("tiles.peek_tags", Kind::Bool, "false", "peek tags", "tiles scrolled out of view (niri, vertical) show as a strip at the edge with their name and +N more; a click goes there"),
    def("tiles.title_bar", Kind::Bool, "true", "title bars", "each tile's file, its folder (vertical layout: N of M) and × on top, as Neovim's winbar"),
    def("tiles.focus_line", num(0.0, 8.0), "0", "focus line", "px line on the focused tile's top edge; 0 hides it"),
    def("tiles.unfocused_dim", num(0.0, 1.0), "0.3", "dim unfocused", "how far unfocused tiles fade toward the window colour; 0 = off"),
    def("topbar.show", Kind::Bool, "true", "top bar", "wordmark, workspaces, clock, theme and settings"),
    def("topbar.edge", Kind::Choice(TOPBAR_EDGES), "top", "top bar place", "the window's top or bottom edge (above the statusline there)"),
    def("topbar.height", num(20.0, 60.0), "21", "top bar height", "px"),
    def("topbar.wordmark", Kind::Bool, "true", "wordmark", "the VVIM name in the top bar (vrex: at the top of the sidebar)"),
    def("topbar.clock", Kind::Bool, "true", "clock", "HH:MM in the top bar"),
    def("topbar.tools", Kind::Bool, "true", "theme + settings", "palette and gear buttons"),
    def("tree.open", Kind::Bool, "true", "sidebar (file tree)", "the file tree beside the tiles, shown at start; Alt+B or the top bar's tree button toggles it"),
    def("tree.width", num(160.0, 600.0), "214", "tree width", "px"),
    def("tree.side", Kind::Choice(TREE_SIDES), "left", "tree place", "left or right of the tiles; the browser's tab list and vrex's sidebar follow it"),
    def("tree.row_height", num(18.0, 40.0), "26", "tree row height", "px"),
    def("tree.header_height", num(28.0, 64.0), "44", "tree header height", "px"),
    def("tree.guides", Kind::Bool, "false", "tree guides", "├ └ │ lines; off: no lines, children still indented"),
    def("tree.workspace_tiles", Kind::Bool, "false", "tiles per workspace", "vrex: how many tiles each sidebar workspace has, beside its name"),
    def("tree.git_marks", Kind::Bool, "true", "git marks", "M, A, ? beside files"),
    def("tree.show_hidden", Kind::Bool, "true", "hidden files", "dotfiles in the tree (.git never shows)"),
    def("topbar.tree_toggle", Kind::Bool, "false", "tree button", "in the top bar's left corner"),
    def("topbar.window_controls", Kind::Choice(WINDOW_CONTROLS), "auto", "window buttons", "minimize, maximize and close in the top bar, in place of the desktop's title bar (drag the bar to move the window) · auto: on desktops with title bars (GNOME, KDE…), off on tiling window managers"),
    def("tiles.name_tags", Kind::Bool, "true", "name tags", "file name in each tile's top-right corner"),
    def("background", Kind::Choice(BACKGROUNDS), "custom", "background", "theme: the theme's background colour · custom: the pictures below under the theme's colour, the welcome logo filled with both (double exposure)"),
    def("background.image", Kind::Path, "", "picture", "a picture file (PNG, JPEG, WebP…) covering the window; empty: VVIM's gold streaks"),
    def("background.logo_image", Kind::Path, "", "logo picture", "the picture in the welcome logo's letters, with the background picture blended over it; empty: VVIM's nebula"),
    def("background.sidebar", Kind::Bool, "true", "apply to sidebar", "the picture shows behind the sidebar and the tree"),
    def("background.tiles", Kind::Bool, "true", "apply to tiles", "the picture shows behind every tile's text (cells with their own colour stay solid)"),
    def("background.dim", num(0.0, 100.0), "84", "dim level", "% of the theme's colour over the background picture; 0 = the picture as it is"),
    def("welcome.show", Kind::Bool, "true", "welcome", "logo and quote in an empty tile"),
    def("welcome.logo", Kind::Bool, "true", "welcome logo", "the VVIM wordmark on the welcome; off leaves the quote"),
    def("welcome.font", Kind::Font { mono: false }, "Sans", "logo font", "the wordmark's font, drawn at its heaviest weight"),
    def("welcome.quotes", Kind::Bool, "true", "quotes", "a quote under the logo instead of \"versatile vim\", changing every few seconds"),
    def("welcome.quote_seconds", num(3.0, 600.0), "10", "quote time", "seconds each quote shows"),
    def("motion.smooth_scroll", num(0.0, 400.0), "120", "smooth scroll", "ms a scroll glides into place; 0 = off; off when the system asks for reduced motion"),
    def("motion.popup_fade", num(0.0, 400.0), "140", "popup fade", "ms a popup takes to fade in; 0 = off; off when the system asks for reduced motion"),
    def("cursor.blink", Kind::Bool, "true", "blinking cursor", "off when the system asks for reduced motion"),
    def("statusline.source", Kind::Choice(STATUSLINES), "vvim", "statusline", "vvim draws it, nvim lets your config (lualine…) draw it, or off"),
    def("statusline.edge", Kind::Choice(STATUSLINE_EDGES), "bottom", "statusline place", "the window's bottom edge (above the message line) or the top (under the top bar)"),
    def("statusline.height", num(16.0, 64.0), "17", "statusline height", "px"),
    def("statusline.branch", Kind::Bool, "true", "branch", "git branch segment"),
    def("statusline.project", Kind::Bool, "true", "project", "folder segment"),
    def("statusline.diagnostics", Kind::Bool, "true", "diagnostics", "error and warning counts"),
    def("statusline.git", Kind::Bool, "true", "git changes", "+added ~changed -removed"),
    def("statusline.lsp", Kind::Bool, "true", "LSP", "language servers attached"),
    def("statusline.filetype", Kind::Bool, "true", "file type", ""),
    def("statusline.notebook", Kind::Bool, "true", "notebook kernel", "kernel and its state (idle, busy) in a notebook"),
    def("statusline.python", Kind::Bool, "true", "Python", "the project's Python on Python files and notebooks; click it (or Alt+Shift+E) for the environment menu"),
    def("statusline.visualizer", Kind::Bool, "true", "audio visualizer", "the bottom bar's top edge moves with the sound playing (needs pactl and parec)"),
    def("statusline.visualizer_height", num(2.0, 64.0), "23", "visualizer height", "px of the bar's top row the bars rise in (2–64)"),
    def("statusline.visualizer_bars", num(4.0, 256.0), "38", "visualizer bars", "how many; they share the bar's width, so fewer are wider"),
    def("statusline.visualizer_background", Kind::Bool, "false", "visualizer background", "a dimmed bar behind the bars; off: the editor's background"),
    def("cmdline.popup", Kind::Bool, "false", "command-line popup", "the : and / line as a popup in the middle, as LazyVim (noice.nvim); restart VVIM to apply"),
    def("plugins.off", Kind::List, "", "plugins off", "names lazy.nvim skips, comma separated (the rows below toggle them); restart VVIM to apply"),
    def("plugins.lsp_install", Kind::Bool, "true", "install language servers", "on a language's first file, its server (completion, lint, hover docs) installs through Mason; others: :Mason"),
    def("plugins.browser", Kind::Bool, "true", "browser", "web pages in a tile (Alt+Shift+M), its tabs in the tree's place while it has the focus; turning it on installs WebKitGTK (webkitgtk-6.0) and video codecs in a terminal tile when it is missing"),
    def("plugins.lazy_load", Kind::Bool, "true", "lazy-load", "heavy parts start on first use and stop when idle: the browser's pages, notebook kernels (their variables go with them)"),
    def("plugins.idle_minutes", num(5.0, 120.0), "30", "idle minutes", "lazy-load stops a part unused this long"),
    def("plugins.card_width", num(160.0, 480.0), "240", "plugin card width", "px each plugin card is wide at most on the plugins page's Discover tab"),
    def("plugins.thumbnails", Kind::Bool, "true", "plugin pictures", "Discover's cards show each plugin's first README picture and GitHub stars, fetched as they come into view; off: only the details view fetches them"),
    def("browser.live_tabs", num(1.0, 20.0), "2", "loaded tabs", "pages kept in memory; older tabs unload and reload when you open them, with their history (unsent form text is lost)"),
    def("browser.memory_limit", num(256.0, 8192.0), "1024", "page memory limit", "MB per page: WebKit frees caches above a third, harder above half, and stops a page at twice this; reloads open pages"),
    def("browser.page_cache", Kind::Bool, "false", "back/forward cache", "keeps pages you left in memory so Back is instant; off saves memory, Back reloads"),
    def("pdf.render", Kind::Bool, "true", "PDF pages", "PDFs show as their pages (poppler); / searches (regex too), j/k and n/N move the cursor, the wheel scrolls, a click puts the cursor there, a drag selects text (Alt+C copies), Alt+= / Alt+- zoom, Shift+wheel pans; off: as their text"),
    def("image.render", Kind::Bool, "true", "image files", "PNG, JPEG, GIF, WebP, BMP, ICO and TIFF files show as their picture, fitted to the tile, never enlarged; SVG stays text; off: as their bytes"),
    def("contents.width", num(160.0, 480.0), "240", "contents width", "px of the contents panel (Alt+Shift+O): a PDF's, Markdown file's or notebook's headings, and a PDF's pages"),
    def("document.color_mode", Kind::Choice(crate::pdf::COLOR_MODES), "twilight", "document color mode", "how document pages are coloured: day (as printed), night (inverted), night_contrast, sepia, sepia_contrast, twilight (dim grey), console (green on black); pictures are recoloured too"),
    def("browser.restore", Kind::Bool, "true", "restore tabs", "reopen the last tabs (never in private mode)"),
    def("browser.home", Kind::Text, "", "new tab page", "an address; empty: a blank page with the search bar ready"),
    def("browser.downloads", Kind::Folder, "~/Downloads", "downloads", "folder downloads are saved to"),
    def("browser.dev_tools", Kind::Bool, "false", "developer tools", "right-click › Inspect Element"),
    def("browser.search", Kind::Choice(ENGINES), "duckduckgo", "search engine", "what the search bar asks when you type words, not an address"),
    def("browser.private", Kind::Bool, "true", "private mode", "nothing written to disk: cookies, history and cache end with VVIM (LibreWolf's default); off: normal mode keeps logins and tabs; Ctrl+Shift+P switches, reloading open pages"),
    def("browser.third_party_cookies", Kind::Bool, "false", "third-party cookies", "cookies for sites other than the one you visit"),
    def("browser.tracking_prevention", Kind::Bool, "true", "tracking prevention", "WebKit's Intelligent Tracking Prevention: cross-site trackers lose their cookies"),
    def("browser.https_only", Kind::Bool, "true", "HTTPS upgrade", "http:// addresses load over https://, falling back when a site has none"),
    def("browser.strip_tracking", Kind::Bool, "true", "strip tracking", "removes utm_*, fbclid, gclid… from addresses before they load"),
    def("browser.adblock", Kind::Bool, "true", "block ads and trackers", "Brave's filter engine on the lists below; their requests never load and their boxes hide"),
    def("browser.adblock_off", Kind::List, "", "ads allowed on", "sites where ad blocking is off, comma separated; Ctrl+Shift+B switches the current site"),
    def("browser.blocklists", Kind::List, "https://easylist.to/easylist/easylist.txt, https://easylist.to/easylist/easyprivacy.txt, https://ublockorigin.github.io/uAssets/filters/filters.txt, https://ublockorigin.github.io/uAssets/filters/privacy.txt", "filter lists", "uBlock / EasyList lists, comma separated: https:// addresses (refreshed every 4 days) or files"),
    def("browser.gpc", Kind::Bool, "true", "Global Privacy Control", "tells sites not to sell or share your data; new tabs"),
    def("browser.resist_fingerprinting", Kind::Bool, "true", "resist fingerprinting", "LibreWolf's default: pages see Safari on a Mac, 2 CPU cores, a screen the size of the window and the UTC time zone; new tabs"),
    def("browser.canvas_readback", Kind::Bool, "false", "canvas readback", "pages read back what they draw; off, as LibreWolf: they get a blank image, so drawings can't fingerprint you; new tabs"),
    def("browser.webgl", Kind::Bool, "false", "WebGL", "3D in pages (some maps and games); off, as LibreWolf: it can't fingerprint your graphics card"),
    def("browser.prefetch", Kind::Bool, "false", "DNS prefetching", "looks up the sites of a page's links before you click"),
    def("browser.webrtc", Kind::Bool, "false", "WebRTC", "calls in pages; off keeps your local IP address from leaking"),
    def("browser.javascript", Kind::Bool, "true", "JavaScript", ""),
    def("browser.permission_prompts", Kind::Bool, "false", "ask me", "a page asking for camera, location or notifications asks you: once, or always for its site; off: the switches below answer"),
    def("browser.camera", Kind::Bool, "false", "camera and microphone", "when not asked: pages get them; off: refused"),
    def("browser.location", Kind::Bool, "false", "location", "when not asked: pages get it; off: refused"),
    def("browser.notifications", Kind::Bool, "false", "notifications", "when not asked: pages may notify; off: refused"),
    def("browser.site_permissions", Kind::List, "", "answers per site", "kept answers, `site kind=allow|deny`, comma separated; empty forgets them all"),
    def("browser.popups", Kind::Bool, "false", "pop-ups", "pages open windows (as tabs) without a click"),
    def("browser.autoplay", Kind::Bool, "false", "autoplay", "video and sound start without a click"),
    def("browser.scripts_off", Kind::List, "", "scripts off", "user scripts and styles skipped, comma separated (the rows below toggle them); they live in ~/.config/vvim/web/: *.user.js (Greasemonkey header: @match, @include, @exclude, @run-at) and *.css (@match in a ==UserStyle== header); reload a page to apply"),
    def("browser.private_mark", Kind::Bool, "true", "private mark", "\"private\" beside the search bar in private mode"),
    def("browser.address_bar", Kind::Bool, "true", "search bar", "address and search in the top bar"),
    def("browser.zoom", num(0.3, 3.0), "1", "page zoom", ""),
    def("browser.font_size", num(8.0, 32.0), "16", "page text", "px, for pages that don't set it"),
    def("browser.smooth_scroll", Kind::Bool, "true", "smooth scrolling", ""),
    def("share.import_rice", Kind::Folder, "", "import a rice", "a folder or git URL with settings.lua, themes/*.txt, plugins/*.lua; pick it, or type a git URL (your own files are kept)"),
    def("share.import_theme", Kind::Path, "", "import a theme", "a palette .txt, an Omarchy colors.toml or theme folder; picking it imports and uses it"),
    def("share.import_vscode", Kind::Folder, "~/.vscode/extensions", "import from VS Code", "its colour themes (as vscode-<name>), snippets, and extensions matched to language servers and Neovim plugins; VSCodium's and Cursor's too; picking the folder imports"),
    def("share.export_rice", Kind::Folder, "~/vvim-rice", "export my rice", "your settings, themes and plugins into this folder, to import elsewhere; picking the folder exports"),
    def("message_line", Kind::Bool, "true", "message line", "under the statusline; when off, it shows only while you type a command"),
    def("statusline.commandline", Kind::Bool, "true", "command line in the statusline", "commands and messages show in the middle of VVIM's statusline, so there is one bottom bar; off: the message line under it"),
    def("colors.bg", Kind::Color, "#0b0d0b", "background", "tiles, when the colour scheme leaves it transparent"),
    def("colors.window", Kind::Color, "#0b0d0b", "window", "vrex: behind the pane cards and under the sidebar"),
    def("colors.fg", Kind::Color, "#dcd7c3", "text", "when the colour scheme sets none"),
    def("colors.gap", Kind::Color, "#262b25", "gap colour", "between tiles"),
    def("colors.bar", Kind::Color, "#000200", "bar colour", "statusline background"),
    def("colors.bar_text", Kind::Color, "#a7a897", "bar text", "statusline text"),
    def("colors.on_fill", Kind::Color, "#000200", "text on fills", "mode block text"),
    def("colors.focus", Kind::Color, "#6B9E63", "focus colour", "focus line"),
    def("colors.modified", Kind::Color, "#B9A05E", "modified mark", "[+] on unsaved files"),
    def("colors.mode_normal", Kind::Color, "#6B9E63", "NORMAL", "mode block fill"),
    def("colors.mode_insert", Kind::Color, "#B9A05E", "INSERT", "mode block fill"),
    def("colors.mode_visual", Kind::Color, "#B06482", "VISUAL", "mode block fill"),
    def("colors.mode_command", Kind::Color, "#B1BB1C", "COMMAND", "mode block fill"),
    def("colors.mode_cell", Kind::Color, "#86A699", "CELL", "mode block fill in a notebook's cell mode"),
    def("colors.mode_terminal", Kind::Color, "#5e9a94", "TERMINAL", "mode block fill"),
    def("colors.wordmark", Kind::Color, "#6B9E63", "wordmark", ""),
    def("colors.workspace", Kind::Color, "#dcd7c3", "workspace", "inactive workspace names"),
    def("colors.workspace_active", Kind::Color, "#6B9E63", "active workspace", "fill"),
    def("colors.add", Kind::Color, "#B9A05E", "add workspace", "+"),
    def("colors.tools", Kind::Color, "#B06482", "theme + settings", "block fill"),
    def("colors.clock", Kind::Color, "#dcd7c3", "clock", ""),
    def("colors.name_tag", Kind::Color, "#7f8477", "name tag", "unfocused tiles"),
    def("colors.branch", Kind::Color, "#262b25", "branch segment", "fill"),
    def("colors.project", Kind::Color, "#171b17", "project segment", "fill"),
    def("colors.error", Kind::Color, "#b8697a", "errors", "statusline count, removed lines"),
    def("colors.warning", Kind::Color, "#B9A05E", "warnings", "statusline count, changed lines"),
    def("colors.added", Kind::Color, "#6B9E63", "added lines", ""),
    def("colors.welcome_art", Kind::Color, "#6B9E63", "welcome logo", "the wordmark's colour while the background is the theme's"),
    def("colors.welcome_text", Kind::Color, "#86A699", "welcome subtitle", ""),
    def("colors.stripe_5", Kind::Color, "#86A699", "badge 4", "the fourth workspace badge in the sidebar"),
    def("colors.select", Kind::Color, "#1e231e", "selected row", "tree and lists"),
    def("colors.tree_select_idle", Kind::Color, "#171b17", "selected row (unfocused)", "tree row when the tiles have focus"),
    def("colors.tree_guide", Kind::Color, "#3d4842", "tree guides", ""),
    def("colors.tree_toggle", Kind::Color, "#4C827D", "tree button", "fill while the tree shows"),
    def("colors.tree_toggle_text", Kind::Color, "#5e9a94", "tree button text", "while the tree is hidden"),
    def("colors.icon_folder", Kind::Color, "#5e9a94", "folder icon", ""),
    def("colors.icon_folder_back", Kind::Color, "#4C827D", "open folder back", ""),
    def("colors.icon_py", Kind::Color, "#6B9E63", ".py icon", ""),
    def("colors.icon_ipynb", Kind::Color, "#B06482", ".ipynb icon", ""),
    def("colors.icon_csv", Kind::Color, "#5e9a94", ".csv icon", ""),
    def("colors.icon_md", Kind::Color, "#86A699", ".md icon", ""),
    def("colors.icon_lua", Kind::Color, "#a7a897", ".lua icon", ""),
    def("colors.icon_file", Kind::Color, "#a7a897", "other files", ""),
    def("popup.dim", num(0.0, 1.0), "0.35", "behind popups", "how much of the tiles shows behind a popup (1 = all)"),
    def("colors.popup_bg", Kind::Color, "#0e110e", "popup background", ""),
    def("colors.popup_shadow", Kind::Color, "#000200", "popup shadow", "hard shadow"),
    def("colors.box", Kind::Color, "#3d4842", "box border", "boxes in popups"),
    def("colors.box_title", Kind::Color, "#86A699", "box title", "on the border"),
    def("colors.picker", Kind::Color, "#B1BB1C", "find file", "tag, prompt, matches"),
    def("colors.folder_tag", Kind::Color, "#B9A05E", "change folder", "tag, prompt, new path, matches"),
    def("colors.keys_tag", Kind::Color, "#86A699", "keys", "tag and prompt"),
    def("colors.run_tag", Kind::Color, "#6B9E63", "run", "tag, exit 0, run again"),
    def("colors.mode_picker", Kind::Color, "#5e9a94", "PICKER", "mode block fill while a picker is open"),
    def("colors.position", Kind::Color, "#4C827D", "position block", "line:col block fill"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Bind {
    /// Lower case, `+`-joined, sorted: `alt`, `alt+shift`, `ctrl+alt+shift`.
    pub mods: String,
    /// GDK key name, lower case: `return`, `left`, `q`.
    pub key: String,
    pub action: String,
}

pub const DEFAULT_BINDS: &[(&str, &str, &str)] = &[
    ("alt", "return", "terminal"),
    ("alt", "w", "close"),
    ("alt+shift", "w", "close_workspace"),
    ("alt", "e", "open_file"),
    ("alt+shift", "e", "python"),
    ("alt+shift", "g", "arrange"),
    ("alt", "f", "files"),
    ("alt", "s", "split"),
    ("alt", "z", "wrap"),
    ("alt+shift", "z", "zen"),
    ("alt+shift", "k", "keystrokes"),
    ("alt+shift", "v", "next_layout"),
    ("alt", "c", "copy"),
    ("alt", "v", "paste"),
    ("alt+shift", "p", "plugins"),
    ("alt", "t", "themes"),
    ("alt+shift", "c", "config_workspace"),
    ("alt", "comma", "settings"),
    ("alt", "i", "hover"),
    ("alt", "escape", "quit"),
    ("alt", "u", "unsaved"),
    ("alt", "left", "focus_left"),
    ("alt", "right", "focus_right"),
    ("alt", "up", "focus_up"),
    ("alt", "down", "focus_down"),
    ("alt+shift", "left", "resize_left"),
    ("alt+shift", "right", "resize_right"),
    ("alt+shift", "up", "resize_up"),
    ("alt+shift", "down", "resize_down"),
    ("alt+ctrl+shift", "left", "move_left"),
    ("alt+ctrl+shift", "right", "move_right"),
    ("alt+ctrl+shift", "up", "move_up"),
    ("alt+ctrl+shift", "down", "move_down"),
    ("alt", "equal", "code_bigger"),
    ("alt+ctrl", "equal", "zoom_in"),
    ("alt+ctrl", "minus", "zoom_out"),
    ("alt+ctrl", "0", "zoom_reset"),
    ("alt", "minus", "code_smaller"),
    ("alt", "b", "toggle_tree"),
    ("alt", "p", "files"),
    ("alt", "o", "folder"),
    ("alt", "d", "folder"),
    ("alt", "k", "keys"),
    ("alt", "r", "run"),
    ("alt", "l", "launch"),
    ("alt+shift", "r", "test"),
    ("alt+shift", "a", "agent"),
    ("alt+shift", "d", "add_folder"),
    ("alt+shift", "o", "contents"),
    ("", "f8", "next_failure"),
    ("alt+shift", "m", "browser"),
    ("alt", "m", "maximize"),
    ("ctrl", "l", "web_address"),
    ("ctrl", "t", "web_new_tab"),
    ("ctrl", "w", "web_close_tab"),
    ("ctrl", "tab", "web_next_tab"),
    ("ctrl+shift", "iso_left_tab", "web_prev_tab"),
    ("ctrl", "r", "web_reload"),
    ("ctrl+shift", "b", "web_site_adblock"),
    ("ctrl+shift", "p", "web_private"),
    ("ctrl", "bracketleft", "web_back"),
    ("ctrl", "bracketright", "web_forward"),
    ("ctrl", "equal", "web_zoom_in"),
    ("ctrl+shift", "plus", "web_zoom_in"),
    ("ctrl", "kp_add", "web_zoom_in"),
    ("ctrl", "minus", "web_zoom_out"),
    ("ctrl", "kp_subtract", "web_zoom_out"),
    ("ctrl", "0", "web_zoom_reset"),
    ("", "f5", "debug_start"),
    ("shift", "f5", "debug_stop"),
    ("", "f9", "breakpoint"),
    ("", "f10", "debug_over"),
    ("", "f11", "debug_into"),
    ("shift", "f11", "debug_out"),
    ("alt", "1", "workspace_1"),
    ("alt", "2", "workspace_2"),
    ("alt", "3", "workspace_3"),
    ("alt", "4", "workspace_4"),
    ("alt", "5", "workspace_5"),
    ("alt", "6", "workspace_6"),
    ("alt", "7", "workspace_7"),
    ("alt", "8", "workspace_8"),
    ("alt", "9", "workspace_9"),
    ("alt", "0", "workspace_10"),
];

pub const ACTIONS: &[&str] = &[
    "terminal", "split", "vsplit", "close", "focus_left", "focus_right", "focus_up", "focus_down", "resize_left", "resize_right", "resize_up", "resize_down", "move_left", "move_right", "move_up", "move_down",
    "code_bigger", "code_smaller", "zoom_in", "zoom_out", "zoom_reset", "new_workspace", "toggle_omarchy", "toggle_tree", "files", "folder", "open_file", "keys", "run", "settings", "close_workspace", "wrap", "zen", "keystrokes", "next_layout", "themes",
    "config_workspace", "maximize", "pop_out", "hover", "quit", "unsaved", "copy", "paste", "plugins", "launch", "test", "next_failure", "debug_start", "debug_stop", "breakpoint", "debug_over", "debug_into", "debug_out", "setup", "browser", "web_address", "web_new_tab", "web_close_tab", "web_next_tab", "web_prev_tab", "web_reload", "web_back", "web_forward", "web_zoom_in", "web_zoom_out", "web_zoom_reset", "web_site_adblock", "web_private", "python", "agent", "minimize", "add_folder", "contents", "arrange", "none",
];

/// A bindable action: one of `ACTIONS` or `workspace_1` … `workspace_10`.
pub fn known_action(action: &str) -> bool {
    ACTIONS.contains(&action) || action.strip_prefix("workspace_").and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=10).contains(&n))
}

#[derive(Debug, Clone)]
pub struct Settings {
    values: BTreeMap<&'static str, Val>,
    /// What `state.lua` holds (the settings page's and toggles' choices), rewritten whole.
    state: BTreeMap<&'static str, Val>,
    /// Keys set in `vvim.lua`: shown locked on the settings page.
    pub locked: BTreeSet<&'static str>,
    pub binds: Vec<Bind>,
    /// The keybinds section's choices, `["bind.<action>"] = "alt+p"` in state.lua ("": unbound).
    rebinds: BTreeMap<String, String>,
    /// Actions bound in vvim.lua (`vvim.bind`, `bind.<action>`): locked on the keybinds section.
    pub bind_locked: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        let values = DEFS.iter().map(|d| (d.key, parse(d, d.default).expect("defaults are valid"))).collect();
        let binds = DEFAULT_BINDS.iter().map(|&(m, k, a)| Bind { mods: m.into(), key: k.into(), action: a.into() }).collect();
        Settings { values, state: BTreeMap::new(), locked: BTreeSet::new(), binds, rebinds: BTreeMap::new(), bind_locked: BTreeSet::new() }
    }
}

fn parse(d: &Def, text: &str) -> Option<Val> {
    match d.kind {
        Kind::Text | Kind::Font { .. } | Kind::Folder | Kind::Path | Kind::List => Some(Val::Text(text.into())),
        Kind::Number { min, max } => text.parse::<f64>().ok().filter(|n| (min..=max).contains(n)).map(Val::Num),
        Kind::Bool => text.parse().ok().map(Val::Bool),
        Kind::Choice(options) => {
            let text = match text {
                "columns" => "niri",
                "dwindle" => "hyprland",
                "stack" => "vertical",
                t => t,
            };
            options.contains(&text).then(|| Val::Text(text.into()))
        }
        Kind::Color => rgb(text).map(|_| Val::Text(text.into())),
    }
}

/// A settings-page row for one lazy.nvim plugin (`ours`: in VVIM's default set). Its
/// value lives in `plugins.off`.
// shortcut: leaks one small Def per plugin each time lazy.nvim reports (once per start);
// keep owned rows in SettingsPage if the list is ever reported repeatedly.
pub fn plugin_def(name: &str, ours: bool) -> &'static Def {
    let key: &'static str = Box::leak(format!("plugin:{name}").into_boxed_str());
    let help = if ours { "VVIM's default set" } else { "your spec in lua/plugins/" };
    Box::leak(Box::new(def(key, Kind::Bool, "true", &key[7..], help)))
}

/// A settings-page row for one user script or style in `~/.config/vvim/web/`; its value lives in `browser.scripts_off`.
pub fn script_def(name: &str) -> &'static Def {
    thread_local! {
        static SEEN: std::cell::RefCell<std::collections::HashMap<String, &'static Def>> = Default::default();
    }
    SEEN.with_borrow_mut(|seen| {
        *seen.entry(name.to_string()).or_insert_with(|| {
            let key: &'static str = Box::leak(format!("script:{name}").into_boxed_str());
            let help = if name.ends_with(".css") { "user style" } else { "user script" };
            Box::leak(Box::new(def(key, Kind::Bool, "true", &key[7..], help)))
        })
    })
}

/// A row whose on/off lives in a list setting: (that setting, the row's name).
pub fn off_list(key: &str) -> Option<(&'static str, &str)> {
    key.strip_prefix("plugin:").map(|n| ("plugins.off", n)).or_else(|| key.strip_prefix("script:").map(|n| ("browser.scripts_off", n)))
}

/// A plugin-search row for a GitHub repo (`owner/name`); on = its spec file is in lua/plugins/.
// shortcut: leaks one small Def per distinct repo found (cached, so repeated searches add
// none); keep owned rows in SettingsPage if sessions ever search thousands of repos.
// shortcut: the spec names only the repo, so a plugin that needs others (telescope → plenary)
// relies on lazy.nvim reading its rockspec / lazy.lua; add `dependencies` if that misses.
pub fn github_def(repo: &str, about: &str, stars: u64) -> &'static Def {
    repo_def(repo, || {
        let about = if about.is_empty() { String::new() } else { format!(" · {about}") };
        format!("github · ★ {}{about}", stars_text(stars))
    })
}

pub fn stars_text(stars: u64) -> String {
    if stars >= 1000 { format!("{:.1}k", stars as f64 / 1000.0) } else { stars.to_string() }
}

/// A picture's file extension from its first bytes (README links often have none), for
/// the formats the image tile opens.
pub fn image_ext(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        [b'B', b'M', ..] => Some("bmp"),
        _ => None,
    }
}

/// The extensions `image_ext` gives, for finding a cached picture.
pub const IMAGE_EXTS: &[&str] = &["png", "jpg", "gif", "webp", "bmp"];

/// GitHub's facts about a plugin's repo, for its dropdown.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    pub author: String,
    /// The last push, as YYYY-MM-DD.
    pub updated: String,
    pub stars: u64,
    pub license: String,
    pub language: String,
    pub issues: u64,
    pub archived: bool,
}

impl Facts {
    /// One line: by author · updated … · ★ … · license · language · issues.
    pub fn line(&self) -> String {
        let mut parts = vec![format!("by {}", self.author), format!("updated {}", self.updated), format!("★ {}", stars_text(self.stars))];
        parts.extend([self.license.clone(), self.language.clone()].into_iter().filter(|t| !t.is_empty()));
        parts.push(format!("{} open issues", self.issues));
        if self.archived {
            parts.push("archived: no longer maintained".into());
        }
        parts.join(" · ")
    }
}

/// GitHub's `repos/<owner>/<name>` answer → `Facts`, or its message (the rate limit).
pub fn repo_facts(json: &str) -> Result<Facts, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let Some(author) = v["owner"]["login"].as_str() else { return Err(v["message"].as_str().unwrap_or("no answer").to_string()) };
    let license = v["license"]["spdx_id"].as_str().filter(|l| *l != "NOASSERTION").unwrap_or("");
    Ok(Facts {
        author: author.to_string(),
        updated: v["pushed_at"].as_str().unwrap_or("").chars().take(10).collect(),
        stars: v["stargazers_count"].as_u64().unwrap_or(0),
        license: license.to_string(),
        language: v["language"].as_str().unwrap_or("").to_string(),
        issues: v["open_issues_count"].as_u64().unwrap_or(0),
        archived: v["archived"].as_bool().unwrap_or(false),
    })
}

/// A plugins-section row for an awesome-neovim entry that lazy.nvim doesn't have yet.
pub fn catalog_def(repo: &str, category: &str) -> &'static Def {
    repo_def(repo, || format!("not installed · {category}"))
}

/// A `catalog_def` row's category (empty for a GitHub search row).
pub fn catalog_category(d: &Def) -> &'static str {
    d.help.strip_prefix("not installed · ").unwrap_or("")
}

/// One leaked row per repo, whichever list found it first (the catalog and the search share them).
fn repo_def(repo: &str, help: impl FnOnce() -> String) -> &'static Def {
    thread_local! {
        static SEEN: std::cell::RefCell<std::collections::HashMap<String, &'static Def>> = Default::default();
    }
    SEEN.with_borrow_mut(|seen| {
        *seen.entry(repo.to_string()).or_insert_with(|| {
            let key: &'static str = Box::leak(format!("github:{repo}").into_boxed_str());
            let help: &'static str = Box::leak(help().into_boxed_str());
            Box::leak(Box::new(def(key, Kind::Bool, "false", &key[7..], help)))
        })
    })
}

/// awesome-neovim's README: every `- [owner/name](https://github.com/owner/name) - About.`
/// → (`owner/name`, its `##` category, about), each repo once.
pub fn catalog(md: &str) -> Vec<(String, String, String)> {
    let mut category = "";
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in md.lines() {
        if let Some(h) = line.strip_prefix("## ").or_else(|| line.strip_prefix("### ")) {
            category = h.trim();
            continue;
        }
        let Some((repo, rest)) = line.strip_prefix("- [").and_then(|l| l.split_once("](https://github.com/")) else { continue };
        // A link to a subfolder or anchor (mini.nvim#mini.deps) is not a repo of its own.
        let Some(rest) = rest.strip_prefix(repo).and_then(|r| r.strip_prefix(')')) else { continue };
        if repo.split('/').count() != 2 || !seen.insert(repo.to_lowercase()) {
            continue;
        }
        let about = rest.trim_start_matches([' ', '-']).trim();
        out.push((repo.to_string(), category.to_string(), about.to_string()));
    }
    out
}

/// The first picture in `repo`'s README (badges skipped) as a URL; relative paths point
/// into the repo's default branch.
pub fn readme_image(repo: &str, md: &str) -> Option<String> {
    let urls = md.split("![").skip(1).filter_map(|s| s.split_once("](").map(|(_, r)| r.split([')', ' ']).next().unwrap_or("")));
    let tags = md.split("<img").skip(1).filter_map(|s| {
        let at = s.find("src=")? + 4;
        let quote = s[at..].chars().next()?;
        s[at + 1..].split(quote).next()
    });
    let badge = |u: &str| ["shields.io", "badge", "badgen", "travis-ci", "codecov", "awesome.re", "githubusercontent.com/u/", ".svg"].iter().any(|b| u.contains(b));
    let url = urls.chain(tags).map(str::trim).find(|u| !u.is_empty() && !badge(u))?;
    Some(if url.starts_with("http") {
        // A github.com/…/blob/… page shows the file; ?raw=true gives the bytes.
        if url.contains("github.com/") && url.contains("/blob/") { format!("{url}?raw=true") } else { url.to_string() }
    } else {
        format!("https://raw.githubusercontent.com/{repo}/HEAD/{}", url.trim_start_matches("./").trim_start_matches('/'))
    })
}

/// GitHub's repository search answer → (`owner/name`, description, stars).
pub fn github_repos(json: &str) -> Result<Vec<(String, String, u64)>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let items = v["items"].as_array().ok_or_else(|| v["message"].as_str().unwrap_or("no results").to_string())?;
    Ok(items.iter().filter_map(|r| Some((r["full_name"].as_str()?.to_string(), r["description"].as_str().unwrap_or("").to_string(), r["stargazers_count"].as_u64().unwrap_or(0)))).collect())
}

/// The first line of a spec file the plugin search writes; only such files does it delete.
pub const SEARCH_SPEC_MARK: &str = "-- Added by VVIM's plugin search; turning it off there deletes this file.";

/// The spec file for `owner/name`: `lua/plugins/<owner>-<name>.lua` (the owner keeps forks
/// apart; dots made dashes, as Lua module names can't hold them) and its text.
pub fn search_spec(repo: &str) -> (String, String) {
    let name = repo.replace(['/', '.'], "-");
    (format!("{name}.lua"), format!("{SEARCH_SPEC_MARK}\nreturn {{ {repo:?} }}\n"))
}

/// `#rrggbb` → 0xrrggbb.
pub fn rgb(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6)?;
    u32::from_str_radix(hex, 16).ok()
}

fn lua_table<'a>(comment: &str, entries: impl Iterator<Item = (&'a str, &'a Val)>) -> String {
    let mut out = format!("{comment}\nreturn {{\n");
    for (k, v) in entries {
        let v = match v {
            Val::Text(t) => format!("{t:?}"),
            Val::Num(n) => n.to_string(),
            Val::Bool(b) => b.to_string(),
        };
        out.push_str(&format!("  [{k:?}] = {v},\n"));
    }
    out.push_str("}\n");
    out
}

/// The `["key"] = value,` lines of a state.lua-form file, values as `parse` reads them.
/// Read as text, never run: a rice comes from someone else.
// shortcut: only the form VVIM writes (one setting per line, quoted keys), enough for exported rices.
pub fn read_lua_table(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.trim().strip_prefix("[\"")?.split_once("\"] = ")?;
            let v = v.trim_end_matches(',').trim();
            let v = match v.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
                Some(quoted) => quoted.replace("\\\"", "\"").replace("\\\\", "\\"),
                None => v.to_string(),
            };
            Some((k.to_string(), v))
        })
        .collect()
}

/// A Lua value as the text `parse` reads.
fn as_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => s.as_str().map(str::to_string),
        Value::Boolean(b) => Some(b.to_string()),
        Value::Integer(i) => Some(i.to_string()),
        Value::F32(f) => Some(f.to_string()),
        Value::F64(f) => Some(f.to_string()),
        _ => None,
    }
}

/// Nested tables to dotted keys: `{ tiles = { gap = 2 } }` → `tiles.gap = 2`.
fn flatten(prefix: &str, v: &Value, out: &mut Vec<(String, Value)>) {
    match v.as_map() {
        Some(map) => {
            for (k, v) in map {
                let Some(k) = k.as_str() else { continue };
                let key = if prefix.is_empty() { k.to_string() } else { format!("{prefix}.{k}") };
                // A table setting a known key directly (none are tables today) would stop here.
                flatten(&key, v, out);
            }
        }
        // An empty Lua table arrives as an empty array.
        None if prefix.is_empty() || v.as_array().is_some_and(Vec::is_empty) => {}
        None => out.push((prefix.to_string(), v.clone())),
    }
}

impl Settings {
    /// Merges the tables the Lua side read: `{ state = {…}, config = {…}, binds = {…} }`.
    /// Returns a message per bad entry; bad entries keep the earlier value.
    pub fn load(read: &Value) -> (Settings, Vec<String>) {
        let mut s = Settings::default();
        let mut errors = Vec::new();
        let field = |name: &str| read.as_map().and_then(|m| m.iter().find(|(k, _)| k.as_str() == Some(name))).map(|(_, v)| v.clone());
        for (source, lock) in [("state", false), ("config", true)] {
            let mut entries = Vec::new();
            if let Some(table) = field(source) {
                flatten("", &table, &mut entries);
            }
            for (key, value) in entries {
                let file = if lock { "vvim.lua" } else { "state.lua" };
                if let Some(action) = key.strip_prefix("bind.") {
                    match as_text(&value).filter(|c| known_action(action) && (c.is_empty() || split_combo(c).is_some())) {
                        Some(combo) => {
                            rebind(&mut s.binds, action, &combo);
                            if lock {
                                s.bind_locked.insert(action.to_string());
                            } else {
                                s.rebinds.insert(action.to_string(), combo);
                            }
                        }
                        None => errors.push(format!("{file}: {key} = {value}: needs a known action and keys like \"alt+p\"")),
                    }
                    continue;
                }
                // pdf.dark became document.color_mode (0.8.0-alpha.61): its "on" is night.
                let (key, value) = if key == "pdf.dark" {
                    ("document.color_mode".to_string(), Value::from(if as_text(&value).as_deref() == Some("true") { "night" } else { "day" }))
                } else {
                    (key, value)
                };
                let Some(d) = DEFS.iter().find(|d| d.key == key) else {
                    // The settings page may have saved it before it was removed: nothing to fix by hand.
                    if !RETIRED.contains(&key.as_str()) {
                        errors.push(format!("{file}: unknown setting {key}"));
                    }
                    continue;
                };
                match as_text(&value).and_then(|t| parse(d, &t)) {
                    Some(v) => {
                        s.values.insert(d.key, v.clone());
                        if !lock {
                            s.state.insert(d.key, v);
                        }
                        if lock {
                            s.locked.insert(d.key);
                        }
                    }
                    None => errors.push(format!("{file}: {key} = {value} is not a valid {}", kind_name(d.kind))),
                }
            }
        }
        for b in field("binds").as_ref().and_then(Value::as_array).map_or(&[][..], Vec::as_slice) {
            let get = |k: &str| b.as_map().and_then(|m| m.iter().find(|(key, _)| key.as_str() == Some(k))).and_then(|(_, v)| v.as_str()).map(str::to_lowercase);
            let (Some(mods), Some(key), Some(action)) = (get("mods"), get("key"), get("action")) else {
                errors.push("vvim.bind needs (mods, key, action)".into());
                continue;
            };
            if !known_action(&action) {
                errors.push(format!("vvim.bind: unknown action {action}"));
                continue;
            }
            let mods = normal_mods(&mods);
            s.bind_locked.insert(action.clone());
            s.binds.retain(|old| !(old.mods == mods && old.key == key));
            s.binds.push(Bind { mods, key, action });
        }
        (s, errors)
    }

    pub fn text(&self, key: &str) -> &str {
        match self.values.get(key) {
            Some(Val::Text(t)) => t,
            _ => panic!("{key} is not a text setting"),
        }
    }

    pub fn num(&self, key: &str) -> f64 {
        match self.values.get(key) {
            Some(Val::Num(n)) => *n,
            _ => panic!("{key} is not a number setting"),
        }
    }

    /// `name` isn't in the off list `list` (`plugins.off`, `browser.scripts_off`).
    pub fn listed_on(&self, list: &str, name: &str) -> bool {
        !self.text(list).split(',').any(|n| n.trim() == name)
    }

    /// The off list `list` with `name` switched.
    pub fn toggle_listed(&self, list: &str, name: &str) -> Val {
        let mut off: Vec<&str> = self.text(list).split(',').map(str::trim).filter(|n| !n.is_empty() && *n != name).collect();
        if self.listed_on(list, name) {
            off.push(name);
        }
        Val::Text(off.join(","))
    }

    /// The frame's font family: `rice.font` in vrex (design 002 §3: Inter), else `ui.font`.
    pub fn ui_family(&self) -> &str {
        if crate::chrome::vrex(self) { self.text("rice.font") } else { self.text("ui.font") }
    }

    /// A part's own interface size, or `ui.size` when it is 0.
    pub fn ui_px(&self, key: &str) -> f64 {
        let v = self.num(key);
        if v > 0.0 { v } else { self.num("ui.size") }
    }

    pub fn flag(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(Val::Bool(b)) => *b,
            _ => panic!("{key} is not a bool setting"),
        }
    }

    pub fn color(&self, key: &str) -> u32 {
        rgb(self.text(key)).unwrap_or(0)
    }

    /// For in-session changes (Alt+= etc.); ignored for locked keys and bad values.
    pub fn set_num(&mut self, key: &'static str, value: f64) -> bool {
        let Some(d) = DEFS.iter().find(|d| d.key == key) else { return false };
        if self.locked.contains(key) {
            return false;
        }
        match parse(d, &value.to_string()) {
            Some(v) => {
                self.values.insert(d.key, v);
                true
            }
            None => false,
        }
    }

    /// Mirrors a Neovim option or keymap row's value (`neovim_def`, `neovim_key_def`): never
    /// saved by VVIM, as vvim-better-settings.nvim keeps its own file.
    pub fn set_neovim(&mut self, d: &'static Def, value: &str) {
        let v = if d.kind == Kind::Bool { Val::Bool(value == "true") } else { Val::Text(value.into()) };
        self.values.insert(d.key, v);
    }

    /// Keeps `old`'s Neovim rows' values in a freshly read `Settings` (they come from Neovim, not the files).
    pub fn keep_neovim(&mut self, old: &Settings) {
        for (k, v) in old.values.iter().filter(|(k, _)| k.starts_with("nvim")) {
            self.values.entry(k).or_insert_with(|| v.clone());
        }
    }

    /// Sets `key` for this session only (theme previews); false when locked or invalid.
    pub fn set_session(&mut self, key: &str, value: &str) -> bool {
        let Some(d) = DEFS.iter().find(|d| d.key == key) else { return false };
        match parse(d, value).filter(|_| !self.locked.contains(d.key)) {
            Some(v) => {
                self.values.insert(d.key, v);
                true
            }
            None => false,
        }
    }

    /// Sets `key` for this session and in `state.lua`; returns that file's new text, or
    /// `None` when vvim.lua locks the key or the value doesn't fit.
    pub fn set_state(&mut self, key: &str, value: Val) -> Option<String> {
        let d = DEFS.iter().find(|d| d.key == key)?;
        if self.locked.contains(d.key) {
            return None;
        }
        let text = match &value {
            Val::Text(t) => t.clone(),
            Val::Num(n) => n.to_string(),
            Val::Bool(b) => b.to_string(),
        };
        let value = parse(d, &text)?;
        self.values.insert(d.key, value.clone());
        self.state.insert(d.key, value);
        Some(self.state_text())
    }

    fn state_text(&self) -> String {
        let binds: Vec<(String, Val)> = self.rebinds.iter().map(|(a, c)| (format!("bind.{a}"), Val::Text(c.clone()))).collect();
        lua_table("-- Written by VVIM (settings page and toggles). vvim.lua wins over this file.", self.state.iter().map(|(k, v)| (*k, v)).chain(binds.iter().map(|(k, v)| (k.as_str(), v))))
    }

    /// The keybinds section: `action` on `combo` alone (`""`: no keys); whoever had `combo`
    /// loses it. Returns state.lua's new text, or `None` when vvim.lua binds `action`.
    pub fn rebind(&mut self, action: &str, combo: &str) -> Option<String> {
        if self.bind_locked.contains(action) || !known_action(action) || !(combo.is_empty() || split_combo(combo).is_some()) {
            return None;
        }
        for c in self.rebinds.values_mut().filter(|c| c.as_str() == combo) {
            c.clear();
        }
        rebind(&mut self.binds, action, combo);
        self.rebinds.insert(action.to_string(), combo.to_string());
        Some(self.state_text())
    }

    /// The keys `action` is on, as `mods+key` (the first, when several).
    pub fn combo_of(&self, action: &str) -> Option<String> {
        self.binds.iter().find(|b| b.action == action).map(|b| if b.mods.is_empty() { b.key.clone() } else { format!("{}+{}", b.mods, b.key) })
    }

    /// A rice's `settings.lua`: what the user chose (state.lua and vvim.lua), in state.lua's form.
    pub fn rice_settings(&self) -> String {
        let chosen: BTreeMap<&str, &Val> = self.state.iter().map(|(k, v)| (*k, v)).chain(self.locked.iter().filter_map(|k| Some((*k, self.values.get(k)?)))).filter(|(k, _)| !k.starts_with("share.")).collect();
        lua_table("-- A VVIM rice's settings (state.lua's form).", chosen.into_iter())
    }

    /// A theme's colours for every colour setting the user hasn't set (in vvim.lua or
    /// state.lua).
    pub fn apply_theme(&mut self, colours: &[(&str, u32)]) {
        for (key, colour) in colours {
            if let Some(d) = DEFS.iter().find(|d| d.key == *key)
                && !self.locked.contains(d.key)
                && !self.state.contains_key(d.key)
            {
                self.values.insert(d.key, Val::Text(format!("#{colour:06x}")));
            }
        }
    }

    pub fn action(&self, mods: &str, key: &str) -> Option<&str> {
        self.binds.iter().rev().find(|b| b.mods == mods && b.key == key).map(|b| b.action.as_str()).filter(|a| *a != "none")
    }
}

fn kind_name(kind: Kind) -> String {
    match kind {
        Kind::Text => "text".into(),
        Kind::Number { min, max } => format!("number from {min} to {max}"),
        Kind::Bool => "true/false".into(),
        Kind::Choice(o) => format!("choice ({})", o.join(", ")),
        Kind::Color => "#rrggbb colour".into(),
        Kind::Font { .. } => "font family".into(),
        Kind::Folder => "folder".into(),
        Kind::Path => "file or folder".into(),
        Kind::List => "comma-separated list".into(),
    }
}

/// `"ctrl+shift+tab"` → (`ctrl+shift`, `tab`); `None` for keys a bind can't take: VVIM's binds
/// need Alt, Ctrl or Super, or an F key, so typing keeps its keys.
pub fn split_combo(combo: &str) -> Option<(String, String)> {
    let combo = combo.trim().to_lowercase();
    let (mods, key) = combo.rsplit_once('+').unwrap_or(("", combo.as_str()));
    let mods = normal_mods(mods);
    let held = mods.split('+').any(|m| ["alt", "ctrl", "super"].contains(&m));
    (!key.is_empty() && (held || crate::keys::is_function(key))).then(|| (mods, key.to_string()))
}

/// `action` on `combo` only, taking it from whoever had it.
fn rebind(binds: &mut Vec<Bind>, action: &str, combo: &str) {
    binds.retain(|b| b.action != action);
    if let Some((mods, key)) = split_combo(combo) {
        binds.retain(|b| !(b.mods == mods && b.key == key));
        binds.push(Bind { mods, key, action: action.to_string() });
    }
}

/// `Shift+Alt` → `alt+shift`: modifiers in one order, so binds compare as strings.
pub fn normal_mods(mods: &str) -> String {
    let mut parts: Vec<&str> = mods.split(['+', '-', ' ']).map(str::trim).filter(|p| !p.is_empty()).collect();
    let rank = |p: &&str| ["alt", "ctrl", "shift", "super"].iter().position(|r| r == p).unwrap_or(9);
    parts.sort_by_key(rank);
    parts.join("+").to_lowercase()
}

/// A Lua value for `template`.
fn lua_value(d: &Def) -> String {
    match d.kind {
        Kind::Number { .. } | Kind::Bool => d.default.to_string(),
        _ => format!("{:?}", d.default),
    }
}

/// `key`'s text value before Neovim runs (the settings come from Lua): an uncommented
/// `["key"] = "value"` line in vvim.lua, else in state.lua.
// shortcut: a value vvim.lua computes in Lua isn't seen, fine for a choice set once.
pub fn early_text(key: &str, vvim_lua: &str, state_lua: &str) -> Option<String> {
    let find = |text: &str| {
        let prefix = format!("[{key:?}]");
        text.lines().find_map(|l| {
            let rest = l.trim().strip_prefix(&prefix)?.trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
            Some(rest[..rest.find('"')?].to_string())
        })
    };
    find(vvim_lua).or_else(|| find(state_lua))
}

/// The `vvim.lua` written on first start: every setting, commented out at its default.
pub fn template() -> String {
    let mut out = String::from(
        "-- VVIM's settings. Uncomment a line to set it; settings made here are locked on the\n\
         -- settings page. `vvim --settings` lists them with their help.\n\
         local vvim = require(\"vvim\")\n\nvvim.setup({\n",
    );
    // share.* rows are actions on the settings page, not settings to keep.
    for d in DEFS.iter().filter(|d| !d.key.starts_with("share.")) {
        out.push_str(&format!("  -- [{:?}] = {}, -- {}: {}\n", d.key, lua_value(d), d.label, d.help));
    }
    out.push_str("})\n\n-- Keys: vvim.bind(mods, key, action); \"none\" removes a default.\n");
    out.push_str(&format!("-- Actions: {}\n", ACTIONS.join(", ")));
    out.push_str("-- vvim.bind(\"alt\", \"t\", \"terminal\")\n");
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn help_lines_and_units_for_design_003() {
        assert_eq!(unit("vrex: px between the cards and around the window"), "px");
        assert_eq!(short_help("", "vrex: px between the cards and around the window"), "Between the cards and around the window.");
        assert_eq!(short_help("", "px; 0 = interface size"), "0 = interface size.");
        assert_eq!(unit("ms a scroll glides into place; 0 = off"), "ms");
        assert_eq!(short_help("", ""), "");
        assert_eq!(short_help("", "seconds after the last key"), "After the last key.");
        assert_eq!(short_help("", "sidebar, pane titles and settings labels (the code stays in the code font)"), "Sidebar, pane titles and settings labels.");
        assert_eq!(short_help("window.opaque", "turn off the compositor's transparency"), "No see-through or blur.");
        assert_eq!(group("rice.radius"), ("corners", Some("rice.corners")));
        assert!(GROUPS.contains(&group("theme").0));
    }

    #[test]
    fn neovim_options_fold_into_the_neovim_sections() {
        let wrap = neovim_def("wrap", "displaying text", "long lines wrap", "boolean", &[], "true");
        assert_eq!((wrap.key, wrap.kind), ("nvim:wrap", Kind::Bool));
        assert_eq!(section(wrap.key), "nvim view");
        assert_eq!(group(wrap.key), ("displaying text", None));
        let bg = neovim_def("background", "syntax, highlighting and spelling", "", "string", &["light".into(), "dark".into()], "dark");
        assert!(matches!(bg.kind, Kind::Choice(["light", "dark"])));
        assert_eq!(section(neovim_def("x", "a group Neovim added", "", "number", &[], "0").key), "nvim other");
        assert_eq!(section(neovim_key_def("n", "<leader>w", "save").key), "nvim keymaps");
        assert_eq!(section_group("nvim keymaps"), "neovim");
        let mut s = Settings::default();
        s.set_neovim(wrap, "false");
        let mut fresh = Settings::default();
        fresh.keep_neovim(&s);
        assert!(!fresh.flag("nvim:wrap"));
    }

    #[test]
    fn every_group_is_ordered_and_every_parent_is_a_row_on_the_same_page() {
        for d in DEFS {
            let (g, parent) = group(d.key);
            assert!(g.is_empty() || GROUPS.contains(&g), "{}: group {g} missing from GROUPS", d.key);
            if let Some(p) = parent {
                assert!(DEFS.iter().any(|x| x.key == p), "{}: parent {p} is no setting", d.key);
                assert_eq!(section(p), section(d.key), "{}: parent {p} is on another page", d.key);
                assert_eq!(group(p).0, g, "{}: parent {p} is in another group", d.key);
            }
        }
    }

    use super::*;

    fn map(pairs: Vec<(&str, Value)>) -> Value {
        Value::Map(pairs.into_iter().map(|(k, v)| (Value::from(k), v)).collect())
    }

    #[test]
    fn reads_a_setting_before_neovim_runs() {
        let template = template();
        assert_eq!(early_text("neovim.source", &template, "return {\n  [\"neovim.source\"] = \"vvim\",\n}"), Some("vvim".into()), "commented lines are skipped");
        assert_eq!(early_text("neovim.source", "vvim.setup({\n  [\"neovim.source\"] = \"system\", -- Neovim\n})", "  [\"neovim.source\"] = \"vvim\","), Some("system".into()));
        assert_eq!(early_text("neovim.source", "", ""), None);
    }

    #[test]
    fn config_wins_over_state_and_locks() {
        let read = map(vec![
            ("state", map(vec![("tiles", map(vec![("gap", 4.into())])), ("layout", "columns".into())])),
            ("config", map(vec![("tiles", map(vec![("gap", 8.into())])), ("statusline", map(vec![("source", "nvim".into())]))])),
        ]);
        let (s, errors) = Settings::load(&read);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(s.num("tiles.gap"), 8.0);
        assert_eq!(s.text("layout"), "niri", "old layout names still load");
        assert_eq!(s.text("statusline.source"), "nvim");
        assert!(s.locked.contains("tiles.gap") && !s.locked.contains("layout"));
    }

    #[test]
    fn plugins_toggle_in_and_out_of_the_off_list() {
        let read = map(vec![("state", map(vec![("plugins", map(vec![("off", "noice.nvim, gitsigns.nvim".into())]))]))]);
        let (s, _) = Settings::load(&read);
        assert!(!s.listed_on("plugins.off", "gitsigns.nvim") && s.listed_on("plugins.off", "which-key.nvim"));
        assert_eq!(s.toggle_listed("plugins.off", "gitsigns.nvim"), Val::Text("noice.nvim".into()));
        assert_eq!(s.toggle_listed("plugins.off", "which-key.nvim"), Val::Text("noice.nvim,gitsigns.nvim,which-key.nvim".into()));
    }

    #[test]
    fn plugin_search_reads_github_and_names_specs() {
        let json = r#"{"total_count":2,"items":[{"full_name":"nvim-telescope/telescope.nvim","description":"Find, Filter","stargazers_count":17000},{"full_name":"a/b","description":null}]}"#;
        assert_eq!(github_repos(json).unwrap(), vec![("nvim-telescope/telescope.nvim".into(), "Find, Filter".into(), 17000), ("a/b".into(), String::new(), 0)]);
        assert_eq!(github_repos(r#"{"message":"API rate limit exceeded"}"#), Err("API rate limit exceeded".into()));
        let (file, text) = search_spec("nvim-telescope/telescope.nvim");
        assert_eq!(file, "nvim-telescope-telescope-nvim.lua");
        assert_ne!(search_spec("a/foo.nvim").0, search_spec("b/foo.nvim").0);
        assert!(text.starts_with(SEARCH_SPEC_MARK) && text.ends_with("return { \"nvim-telescope/telescope.nvim\" }\n"));
        assert!(std::ptr::eq(github_def("a/b", "", 0), github_def("a/b", "x", 1)));
        assert!(std::ptr::eq(catalog_def("a/b", "LSP"), github_def("a/b", "", 0)));
        let md = "## Contents\n- [LSP](#lsp)\n## LSP\n- [neovim/nvim-lspconfig](https://github.com/neovim/nvim-lspconfig) - Quickstart configs.\n- [nvim-mini/mini.nvim#mini.deps](https://github.com/nvim-mini/mini.nvim/blob/main/readmes/mini-deps.md) - Module.\n### Diagnostics\n- [Neovim/nvim-lspconfig](https://github.com/Neovim/nvim-lspconfig) - Twice.\n- [folke/trouble.nvim](https://github.com/folke/trouble.nvim) - A list.\n";
        assert_eq!(catalog(md), vec![("neovim/nvim-lspconfig".into(), "LSP".into(), "Quickstart configs.".into()), ("folke/trouble.nvim".into(), "Diagnostics".into(), "A list.".into())]);
        let readme = "[![CI](https://img.shields.io/x.svg)](ci)\n![shot](./media/demo.gif)\n<img src=\"https://x.io/a.png\">";
        assert_eq!(readme_image("a/b", readme).as_deref(), Some("https://raw.githubusercontent.com/a/b/HEAD/media/demo.gif"));
        assert_eq!(readme_image("a/b", "<img width=\"9\" src='https://x.io/a.png'>").as_deref(), Some("https://x.io/a.png"));
        assert_eq!(readme_image("a/b", "![](https://github.com/a/b/blob/main/s.png \"t\")").as_deref(), Some("https://github.com/a/b/blob/main/s.png?raw=true"));
        assert_eq!(readme_image("a/b", "no pictures"), None);
        assert_eq!((image_ext(b"\x89PNG\r\n"), image_ext(b"GIF89a"), image_ext(b"RIFF\0\0\0\0WEBPVP8"), image_ext(b"<svg")), (Some("png"), Some("gif"), Some("webp"), None));
        let facts = repo_facts(r#"{"owner":{"login":"folke"},"pushed_at":"2026-10-02T08:00:00Z","stargazers_count":15200,"license":{"spdx_id":"Apache-2.0"},"language":"Lua","open_issues_count":3,"archived":false}"#).unwrap();
        assert_eq!(facts.line(), "by folke · updated 2026-10-02 · ★ 15.2k · Apache-2.0 · Lua · 3 open issues");
        assert_eq!(repo_facts(r#"{"message":"API rate limit exceeded"}"#), Err("API rate limit exceeded".into()));
        assert_eq!(github_def("nvim-telescope/telescope.nvim", "", 17000).label, "nvim-telescope/telescope.nvim");
    }

    #[test]
    fn dark_pdf_pages_become_the_night_mode() {
        let read = map(vec![("config", map(vec![("pdf", map(vec![("dark", true.into())]))]))]);
        let (s, errors) = Settings::load(&read);
        assert_eq!((s.text("document.color_mode"), errors.len()), ("night", 0));
        let read = map(vec![("state", map(vec![("pdf", map(vec![("dark", false.into())]))]))]);
        assert_eq!(Settings::load(&read).0.text("document.color_mode"), "day");
    }

    #[test]
    fn removed_settings_load_quietly() {
        let read = map(vec![("state", map(vec![("colors", map(vec![("stripe_1", "#ff0000".into())]))]))]);
        assert!(Settings::load(&read).1.is_empty());
    }

    #[test]
    fn bad_entries_keep_the_default_and_say_why() {
        let read = map(vec![("config", map(vec![("tiles", map(vec![("gap", 400.into()), ("gapp", 1.into())])), ("layout", "spiral".into())]))]);
        let (s, errors) = Settings::load(&read);
        assert_eq!(s.num("tiles.gap"), 1.0);
        assert_eq!(s.text("layout"), "grid");
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("unknown setting tiles.gapp")));
    }

    #[test]
    fn binds_replace_defaults_and_none_unbinds() {
        let bind = |m: &str, k: &str, a: &str| map(vec![("mods", m.into()), ("key", k.into()), ("action", a.into())]);
        let read = map(vec![("binds", Value::Array(vec![bind("Shift+Alt", "Left", "move_left"), bind("alt", "q", "none"), bind("alt", "x", "explode")]))]);
        let (s, errors) = Settings::load(&read);
        assert_eq!(s.action("alt+shift", "left"), Some("move_left"));
        assert_eq!(s.action("alt", "q"), None);
        assert_eq!(s.action("alt", "return"), Some("terminal"));
        assert_eq!(errors, ["vvim.bind: unknown action explode"]);
    }

    #[test]
    fn the_keybinds_section_moves_keys_and_saves_them() {
        let mut s = Settings::default();
        let holder = s.action("alt", "p").unwrap().to_string();
        let text = s.rebind("zen", "alt+p").unwrap();
        assert_eq!(s.action("alt", "p"), Some("zen"));
        assert_ne!(s.combo_of(&holder).as_deref(), Some("alt+p"), "the old holder loses the keys");
        assert!(text.contains("[\"bind.zen\"] = \"alt+p\""));
        assert!(s.rebind("zen", "shift+a").is_none() && s.rebind("zen", "q").is_none(), "typing keeps its keys");
        assert!(s.rebind("zen", "f4").is_some());
        let (again, errors) = Settings::load(&map(vec![("state", map(vec![("bind.zen", "alt+p".into())]))]));
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(again.action("alt", "p"), Some("zen"));
        let (mut locked, _) = Settings::load(&map(vec![("config", map(vec![("bind", map(vec![("zen", "alt+z".into())]))]))]));
        assert_eq!(locked.action("alt", "z"), Some("zen"));
        assert!(locked.rebind("zen", "alt+y").is_none(), "vvim.lua's binds are locked");
    }

    #[test]
    fn state_keeps_earlier_choices_and_respects_locks() {
        let read = map(vec![("state", map(vec![("layout", "columns".into())])), ("config", map(vec![("tiles", map(vec![("gap", 3.into())]))]))]);
        let (mut s, _) = Settings::load(&read);
        let text = s.set_state("theme.omarchy", Val::Bool(true)).unwrap();
        assert!(s.flag("theme.omarchy"));
        assert!(text.contains("[\"layout\"] = \"niri\",") && text.contains("[\"theme.omarchy\"] = true,"), "{text}");
        assert!(!text.contains("tiles.gap"), "vvim.lua's values stay out of state.lua");
        assert!(s.set_state("tiles.gap", Val::Num(5.0)).is_none(), "locked");
    }

    #[test]
    fn a_theme_fills_only_colours_the_user_left_alone() {
        let read = map(vec![("config", map(vec![("colors", map(vec![("focus", "#123456".into())]))]))]);
        let (mut s, _) = Settings::load(&read);
        s.apply_theme(&[("colors.focus", 0xff0000), ("colors.gap", 0x00ff00)]);
        assert_eq!(s.color("colors.focus"), 0x123456);
        assert_eq!(s.color("colors.gap"), 0x00ff00);
    }

    #[test]
    fn empty_lua_tables_are_no_settings() {
        let read = map(vec![("state", Value::Array(vec![])), ("config", map(vec![("tiles", Value::Array(vec![]))]))]);
        assert!(Settings::load(&read).1.is_empty());
    }

    #[test]
    fn each_rice_lists_its_own_settings() {
        assert!(applies("topbar.clock", false) && !applies("topbar.clock", true) && applies("topbar.wordmark", true));
        assert!(applies("rice.gap", true) && !applies("rice.gap", false));
        assert!(applies("rice.popups", true) && !applies("rice.popups", false));
        assert!(applies("statusline.git", true) && applies("code.font", true) && applies("rice", false));
        for key in ["topbar.clock", "statusline.source", "tiles.gap", "ui.font", "rice.font", "rice.footer", "rice.popups"] {
            assert!(DEFS.iter().any(|d| d.key == key), "{key} is no setting");
        }
    }

    #[test]
    fn the_template_lists_every_setting_commented_out() {
        let t = template();
        for d in DEFS.iter().filter(|d| !d.key.starts_with("share.")) {
            assert!(t.contains(&format!("-- [{:?}]", d.key)), "{}", d.key);
        }
        assert!(t.contains("-- [\"tiles.gap\"] = 1,") && t.contains("-- [\"layout\"] = \"grid\","));
    }

    #[test]
    fn rows_that_do_nothing_say_why() {
        let mut s = Settings::default();
        s.set_session("rice", "vrex");
        assert_eq!(inert(&s, "rice.radius"), None, "vrex's own corners are round");
        s.set_session("rice", "default");
        assert!(inert(&s, "rice.radius").is_some() && inert(&s, "tiles.name_tags").is_some());
        s.set_session("rice.corners", "macos");
        assert_eq!(inert(&s, "rice.radius"), None);
    }

    #[test]
    fn short_help_names_no_keys() {
        // Design 006 / P-4: the keys list (Alt+K) holds the keys; a row's help says what it does.
        let keyed: Vec<String> = DEFS.iter().map(|d| format!("{}: {}", d.key, short_help(d.key, d.help))).filter(|h| h.contains("Alt+") || h.contains("Ctrl+")).collect();
        assert!(keyed.is_empty(), "{keyed:#?}");
    }

    #[test]
    fn every_default_parses() {
        let s = Settings::default();
        for d in DEFS {
            assert!(s.values.contains_key(d.key), "{}", d.key);
        }
        for (i, (m, k, a)) in DEFAULT_BINDS.iter().enumerate() {
            assert!(known_action(a), "{a}");
            assert!(!DEFAULT_BINDS[..i].iter().any(|(m2, k2, _)| m2 == m && k2 == k), "{m}+{k} is bound twice");
        }
        assert!(!known_action("workspace_11") && !known_action("explode"));
    }
}
