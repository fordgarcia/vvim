// SPDX-License-Identifier: GPL-3.0-or-later
//! VS Code import (settings → share): colour themes become VVIM palettes, snippets go where
//! blink.cmp reads them, and known extensions become language servers (mason) or Neovim
//! plugins in `lua/plugins/vscode.lua`. Nothing of VS Code runs: there is no extension host.

use serde_json::Value;
use std::path::{Path, PathBuf};
use vvim_core::launch::strip_jsonc;

/// What an extension maps to.
enum Match {
    /// A mason-lspconfig server name.
    Server(&'static str),
    /// A lazy.nvim spec.
    Plugin(&'static str),
    /// VVIM or its default config already does it.
    BuiltIn(&'static str),
}

/// Popular extensions, by `publisher.name` (lower case).
const MAP: &[(&str, Match)] = &[
    ("ms-python.python", Match::Server("pyright")),
    ("ms-python.vscode-pylance", Match::Server("pyright")),
    ("charliermarsh.ruff", Match::Server("ruff")),
    ("rust-lang.rust-analyzer", Match::Server("rust_analyzer")),
    ("golang.go", Match::Server("gopls")),
    ("ms-vscode.cpptools", Match::Server("clangd")),
    ("llvm-vs-code-extensions.vscode-clangd", Match::Server("clangd")),
    ("dbaeumer.vscode-eslint", Match::Server("eslint")),
    ("ms-vscode.vscode-typescript-next", Match::Server("ts_ls")),
    ("bradlc.vscode-tailwindcss", Match::Server("tailwindcss")),
    ("redhat.vscode-yaml", Match::Server("yamlls")),
    ("redhat.java", Match::Server("jdtls")),
    ("sumneko.lua", Match::Server("lua_ls")),
    ("ms-azuretools.vscode-docker", Match::Server("dockerls")),
    ("devsense.phptools-vscode", Match::Server("intelephense")),
    ("bmewburn.vscode-intelephense-client", Match::Server("intelephense")),
    ("vue.volar", Match::Server("vue_ls")),
    ("svelte.svelte-vscode", Match::Server("svelte")),
    ("tamasfe.even-better-toml", Match::Server("taplo")),
    ("hashicorp.terraform", Match::Server("terraformls")),
    ("prisma.prisma", Match::Server("prismals")),
    (
        "esbenp.prettier-vscode",
        Match::Plugin(r#"{ "stevearc/conform.nvim", event = "BufWritePre", opts = { formatters_by_ft = { javascript = { "prettier" }, typescript = { "prettier" }, css = { "prettier" }, html = { "prettier" }, json = { "prettier" }, markdown = { "prettier" }, yaml = { "prettier" } }, format_on_save = { timeout_ms = 1000, lsp_format = "fallback" } } }"#),
    ),
    ("formulahendry.auto-rename-tag", Match::Plugin(r#"{ "windwp/nvim-ts-autotag", event = "InsertEnter", opts = {} }"#)),
    ("oderwat.indent-rainbow", Match::Plugin(r#"{ "lukas-reineke/indent-blankline.nvim", main = "ibl", event = "BufReadPost", opts = {} }"#)),
    ("mechatroner.rainbow-csv", Match::Plugin(r#"{ "cameron-wags/rainbow_csv.nvim", ft = { "csv", "tsv" }, opts = {} }"#)),
    ("yzhang.markdown-all-in-one", Match::Plugin(r#"{ "MeanderingProgrammer/render-markdown.nvim", ft = "markdown", opts = {} }"#)),
    ("usernamehw.errorlens", Match::Plugin(r#"{ "rachartier/tiny-inline-diagnostic.nvim", event = "LspAttach", opts = {} }"#)),
    ("wakatime.vscode-wakatime", Match::Plugin(r#"{ "wakatime/vim-wakatime", event = "VeryLazy" }"#)),
    ("vscodevim.vim", Match::BuiltIn("Vim keys")),
    ("eamodio.gitlens", Match::BuiltIn("git signs")),
    ("ms-python.debugpy", Match::BuiltIn("debugger")),
    ("ms-python.vscode-python-envs", Match::BuiltIn("Python finder")),
    ("ms-toolsai.jupyter", Match::BuiltIn("notebooks")),
    ("ms-toolsai.jupyter-keymap", Match::BuiltIn("notebooks")),
    ("ms-toolsai.jupyter-renderers", Match::BuiltIn("notebooks")),
    ("ms-toolsai.vscode-jupyter-cell-tags", Match::BuiltIn("notebooks")),
    ("ms-toolsai.vscode-jupyter-slideshow", Match::BuiltIn("notebooks")),
    ("editorconfig.editorconfig", Match::BuiltIn("Neovim's editorconfig")),
    ("christian-kohler.path-intellisense", Match::BuiltIn("completion")),
    ("alefragnani.project-manager", Match::BuiltIn("workspaces")),
];

/// The first line of the plugin file VVIM writes; a file without it is the user's own.
const HEADER: &str = "-- Written by VVIM's VS Code import (settings → share); rewritten on the next import.";

/// Where VS Code and its forks keep extensions and user snippets (`$HOME`-relative).
pub const EXTENSION_DIRS: &[&str] = &[".vscode/extensions", ".vscode-oss/extensions", ".cursor/extensions"];
pub const USER_SNIPPETS: &[&str] = &[".config/Code/User/snippets", ".config/VSCodium/User/snippets", ".config/Cursor/User/snippets"];

#[derive(Debug, Default)]
pub struct Report {
    pub themes: Vec<String>,
    pub snippets: usize,
    pub servers: Vec<&'static str>,
    pub plugins: usize,
    pub built_in: Vec<String>,
    pub unmatched: Vec<String>,
    /// The plugin file was the user's own, so nothing was written to it.
    pub kept_plugin_file: bool,
}

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&strip_jsonc(text.trim_start_matches('\u{feff}'))).ok()
}

/// `#rgb`, `#rrggbb` or `#rrggbbaa` → `#rrggbb`.
fn hex(v: &Value) -> Option<String> {
    let h = v.as_str()?.strip_prefix('#').filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()))?;
    let full = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h[..6].to_string(),
        _ => return None,
    };
    full.chars().all(|c| c.is_ascii_hexdigit()).then(|| format!("#{}", full.to_lowercase()))
}

/// A token colour whose scope mentions `scope` (`"string"`, `"keyword"`…).
fn token(theme: &Value, scope: &str) -> Option<String> {
    theme.get("tokenColors")?.as_array()?.iter().find_map(|t| {
        let scopes = match t.get("scope")? {
            Value::String(s) => s.split(',').map(str::trim).map(String::from).collect::<Vec<_>>(),
            Value::Array(a) => a.iter().filter_map(Value::as_str).map(String::from).collect(),
            _ => return None,
        };
        scopes.iter().any(|s| s == scope || s.starts_with(&format!("{scope}."))).then(|| hex(t.get("settings")?.get("foreground")?)).flatten()
    })
}

/// A VS Code colour theme as a VVIM palette (`name = "#rrggbb"` lines, the ANSI names
/// `themes::roles` reads), or `None` without a background, foreground and accents.
// shortcut: the palette drives VVIM's own scheme; tokenColors aren't mapped to highlight groups one by one, upgrade when users ask for exact syntax colours.
pub fn palette(theme: &Value) -> Option<String> {
    let colors = theme.get("colors");
    let color = |key: &str| colors.and_then(|c| c.get(key)).and_then(hex);
    let roles = [
        ("background", color("editor.background")?),
        ("foreground", color("editor.foreground").or_else(|| color("foreground"))?),
        ("red", color("terminal.ansiRed").or_else(|| token(theme, "invalid")).or_else(|| color("errorForeground"))?),
        ("green", color("terminal.ansiGreen").or_else(|| token(theme, "string"))?),
        ("yellow", color("terminal.ansiYellow").or_else(|| token(theme, "entity.name.function"))?),
        ("cyan", color("terminal.ansiCyan").or_else(|| token(theme, "constant"))?),
        ("magenta", color("terminal.ansiMagenta").or_else(|| token(theme, "keyword"))?),
    ];
    Some(roles.iter().map(|(k, v)| format!("{k} = \"{v}\"\n")).collect())
}

fn slug(text: &str) -> String {
    let s: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// Imports every extension under `dirs` and the user snippets under `user_snippets` into
/// `config` (`~/.config/vvim`).
pub fn import(dirs: &[PathBuf], user_snippets: &[PathBuf], config: &Path) -> Result<Report, String> {
    let mut report = Report::default();
    let mut specs: Vec<&'static str> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut extensions: Vec<PathBuf> = dirs.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.join("package.json").is_file()).collect();
    extensions.sort();
    let err = |e: std::io::Error| format!("VS Code import: {e}");
    for ext in extensions {
        let Some(manifest) = read_json(&ext.join("package.json")) else { continue };
        let field = |k: &str| manifest.get(k).and_then(Value::as_str).unwrap_or_default().to_lowercase();
        let id = format!("{}.{}", field("publisher"), field("name"));
        if !seen.insert(id.clone()) {
            continue;
        }
        let contributes = manifest.get("contributes");
        let list = |k: &str| contributes.and_then(|c| c.get(k)).and_then(Value::as_array).cloned().unwrap_or_default();
        let mut used = false;
        for t in list("themes") {
            let (Some(label), Some(path)) = (t.get("label").and_then(Value::as_str), t.get("path").and_then(Value::as_str)) else { continue };
            if let Some(text) = read_json(&ext.join(path)).as_ref().and_then(palette) {
                let name = format!("vscode-{}", slug(label));
                std::fs::create_dir_all(config.join("themes")).and_then(|_| std::fs::write(config.join("themes").join(format!("{name}.txt")), text)).map_err(err)?;
                report.themes.push(name);
                used = true;
            }
        }
        for s in list("snippets") {
            let (Some(lang), Some(path)) = (s.get("language").and_then(Value::as_str), s.get("path").and_then(Value::as_str)) else { continue };
            let dir = config.join("snippets").join(slug(lang));
            if std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(ext.join(path), dir.join(format!("{id}.json")))).is_ok() {
                report.snippets += 1;
                used = true;
            }
        }
        match MAP.iter().find(|(known, _)| *known == id).map(|(_, m)| m) {
            Some(Match::Server(name)) => {
                if !report.servers.contains(name) {
                    report.servers.push(name);
                }
            }
            Some(Match::Plugin(spec)) => {
                if !specs.contains(spec) {
                    specs.push(spec);
                }
            }
            Some(Match::BuiltIn(what)) => report.built_in.push(format!("{id} ({what})")),
            None if !used => report.unmatched.push(id),
            None => {}
        }
    }
    // shortcut: global `.code-snippets` files (several languages each) are skipped, upgrade when someone has them.
    for file in user_snippets.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let dir = config.join("snippets").join(file.file_stem().map(|s| slug(&s.to_string_lossy())).unwrap_or_default());
        if std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&file, dir.join("vscode-user.json"))).is_ok() {
            report.snippets += 1;
        }
    }
    report.plugins = specs.len();
    if !specs.is_empty() || !report.servers.is_empty() {
        let target = config.join("lua/plugins/vscode.lua");
        let ours = std::fs::read_to_string(&target).map_or(true, |t| t.starts_with(HEADER));
        if ours {
            let mut out = format!("{HEADER}\nreturn {{\n");
            if !report.servers.is_empty() {
                let names: Vec<String> = report.servers.iter().map(|s| format!("{s:?}")).collect();
                out.push_str(&format!("  {{ \"mason-org/mason-lspconfig.nvim\", opts = {{ ensure_installed = {{ {} }} }} }},\n", names.join(", ")));
            }
            for spec in &specs {
                out.push_str(&format!("  {spec},\n"));
            }
            out.push_str("}\n");
            std::fs::create_dir_all(config.join("lua/plugins")).and_then(|_| std::fs::write(&target, out)).map_err(err)?;
        } else {
            report.kept_plugin_file = true;
        }
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    #[test]
    fn colours_that_are_not_hex_are_skipped() {
        assert_eq!(super::hex(&serde_json::json!("#aaaaa€")), None);
        assert_eq!(super::hex(&serde_json::json!("#AbC")), Some("#aabbcc".into()));
    }

    use super::*;

    #[test]
    fn a_vscode_theme_becomes_a_palette_vvim_reads() {
        let theme: Value = serde_json::from_str(&strip_jsonc(
            r##"{ // comments and trailing commas, as VS Code allows
                "colors": { "editor.background": "#1e1e2e", "editor.foreground": "#cdd6f4", "terminal.ansiRed": "#f38ba8ff", "terminal.ansiGreen": "#a6e3a1" },
                "tokenColors": [
                    { "scope": "entity.name.function, support.function", "settings": { "foreground": "#89b4fa" } },
                    { "scope": ["constant.numeric"], "settings": { "foreground": "#fab387" } },
                    { "scope": "keyword.control", "settings": { "foreground": "#cba6f7" } },
                ],
            }"##,
        ))
        .unwrap();
        let text = palette(&theme).unwrap();
        assert!(text.contains("red = \"#f38ba8\"") && text.contains("yellow = \"#89b4fa\"") && text.contains("magenta = \"#cba6f7\""), "{text}");
        assert!(crate::themes::valid(&text));
        assert!(palette(&serde_json::json!({ "colors": { "editor.background": "#000" } })).is_none(), "too few colours");
    }

    #[test]
    fn extensions_map_to_servers_plugins_and_built_ins() {
        let root = std::env::temp_dir().join(format!("vvim-vscode-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (exts, config) = (root.join("extensions"), root.join("config"));
        let ext = |dir: &str, manifest: &str| {
            std::fs::create_dir_all(exts.join(dir)).unwrap();
            std::fs::write(exts.join(dir).join("package.json"), manifest).unwrap();
        };
        ext("charliermarsh.ruff-1.0", r#"{ "publisher": "charliermarsh", "name": "ruff" }"#);
        ext("esbenp.prettier-vscode-12", r#"{ "publisher": "esbenp", "name": "prettier-vscode" }"#);
        ext("vscodevim.vim-1", r#"{ "publisher": "vscodevim", "name": "vim" }"#);
        ext("someone.unknown-1", r#"{ "publisher": "someone", "name": "unknown" }"#);
        ext("x.snips-1", r#"{ "publisher": "x", "name": "snips", "contributes": { "snippets": [{ "language": "python", "path": "./py.json" }] } }"#);
        std::fs::write(exts.join("x.snips-1/py.json"), "{}").unwrap();
        let report = import(std::slice::from_ref(&exts), &[], &config).unwrap();
        assert_eq!(report.servers, vec!["ruff"]);
        assert_eq!((report.plugins, report.snippets), (1, 1));
        assert_eq!(report.unmatched, vec!["someone.unknown"]);
        assert!(config.join("snippets/python/x.snips.json").is_file());
        let lua = std::fs::read_to_string(config.join("lua/plugins/vscode.lua")).unwrap();
        assert!(lua.starts_with(HEADER) && lua.contains("\"ruff\"") && lua.contains("conform.nvim"), "{lua}");
        // The user's own vscode.lua is never replaced.
        std::fs::write(config.join("lua/plugins/vscode.lua"), "-- mine").unwrap();
        assert!(import(&[exts], &[], &config).unwrap().kept_plugin_file);
        assert_eq!(std::fs::read_to_string(config.join("lua/plugins/vscode.lua")).unwrap(), "-- mine");
    }
}
