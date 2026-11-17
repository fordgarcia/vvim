// SPDX-License-Identifier: GPL-3.0-or-later
//! Rices: a folder (or git repo) with `settings.lua` (state.lua's form), `themes/*.txt`
//! and `plugins/*.lua` (lazy.nvim specs). Import copies them into the user's config without
//! replacing the user's own files; export writes the user's into a folder.

use std::path::{Path, PathBuf};

/// `~/x` → `$HOME/x`.
pub fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(path),
    }
}

fn is_url(source: &str) -> bool {
    ["https://", "http://", "git@", "ssh://"].iter().any(|p| source.starts_with(p))
}

/// The rice's folder: `source` itself, or a fresh shallow clone of a git URL in `cache`.
/// Blocks on git; call it off the main thread.
pub fn fetch(source: &str, cache: &Path) -> Result<PathBuf, String> {
    if !is_url(source) {
        let dir = expand(source);
        return if dir.is_dir() { Ok(dir) } else { Err(format!("rice: no folder {}", dir.display())) };
    }
    let name: String = source.trim_end_matches('/').trim_end_matches(".git").rsplit(['/', ':']).next().unwrap_or("rice").chars().filter(|c| c.is_alphanumeric() || "-_.".contains(*c)).collect();
    let dir = cache.join(if name.is_empty() || name.starts_with('.') { "rice".into() } else { name });
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("rice: cannot clear {}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(cache).map_err(|e| format!("rice: {e}"))?;
    let out = std::process::Command::new("git").args(["clone", "--depth=1", "--", source]).arg(&dir).output().map_err(|e| format!("rice: git: {e}"))?;
    if !out.status.success() {
        return Err(format!("rice: git clone failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(dir)
}

/// What an import did: the settings to apply and the files copied or kept.
#[derive(Debug, Default)]
pub struct Imported {
    pub settings: Vec<(String, String)>,
    pub copied: usize,
    /// The user's files with the same name and other contents, left as they were.
    pub kept: Vec<String>,
}

/// `<dir>/*.<ext>`, sorted; none when `dir` doesn't exist.
fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == ext)).collect();
    out.sort();
    out
}

/// Copies `<from>/*.<ext>` into `to`; a different file already there is kept.
fn copy_files(from: &Path, ext: &str, to: &Path, done: &mut Imported) -> Result<(), String> {
    for file in files(from, ext) {
        let target = to.join(file.file_name().unwrap_or_default());
        let text = std::fs::read(&file).map_err(|e| format!("rice: {}: {e}", file.display()))?;
        match std::fs::read(&target) {
            Ok(old) if old == text => {}
            Ok(_) => done.kept.push(target.display().to_string()),
            Err(_) => {
                std::fs::create_dir_all(to).and_then(|_| std::fs::write(&target, text)).map_err(|e| format!("rice: {}: {e}", target.display()))?;
                done.copied += 1;
            }
        }
    }
    Ok(())
}

/// Copies a rice's themes and plugins into `config` (`~/.config/vvim`) and reads its settings.
pub fn install(rice: &Path, config: &Path) -> Result<Imported, String> {
    let mut done = Imported::default();
    if let Ok(text) = std::fs::read_to_string(rice.join("settings.lua")) {
        done.settings = crate::settings::read_lua_table(&text);
    }
    copy_files(&rice.join("themes"), "txt", &config.join("themes"), &mut done)?;
    copy_files(&rice.join("plugins"), "lua", &config.join("lua/plugins"), &mut done)?;
    if done.settings.is_empty() && done.copied == 0 && done.kept.is_empty() {
        return Err(format!("rice: {} has no settings.lua, themes/ or plugins/", rice.display()));
    }
    Ok(done)
}

/// Writes `settings` (a `settings.lua`) and the user's themes and plugin specs into `to`.
pub fn export(settings: &str, config: &Path, to: &Path) -> Result<usize, String> {
    let err = |e: std::io::Error| format!("export: {}: {e}", to.display());
    std::fs::create_dir_all(to).map_err(err)?;
    crate::save_file(&to.join("settings.lua"), settings).map_err(err)?;
    let mut written = 1;
    for (from, sub, ext) in [(config.join("themes"), "themes", "txt"), (config.join("lua/plugins"), "plugins", "lua")] {
        for file in files(&from, ext) {
            let dir = to.join(sub);
            std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&file, dir.join(file.file_name().unwrap_or_default()))).map_err(err)?;
            written += 1;
        }
    }
    Ok(written)
}

/// Copies a palette (`.txt`, an Omarchy `colors.toml`, or a folder holding one) into
/// `themes_dir` as `<name>.txt` and returns the name. Refuses files with no theme in them.
pub fn import_theme(source: &str, themes_dir: &Path) -> Result<String, String> {
    let mut path = expand(source.trim());
    if path.is_dir() {
        path = path.join("colors.toml");
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("theme: {}: {e}", path.display()))?;
    if !crate::themes::valid(&text) {
        return Err(format!("theme: {} has no Everforest or ANSI colour names", path.display()));
    }
    // colors.toml is named after its theme's folder.
    let named = if path.file_name().is_some_and(|n| n == "colors.toml") { path.parent() } else { Some(path.as_path()) };
    let name = named.and_then(Path::file_stem).map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty() && n != "bbs").ok_or_else(|| format!("theme: no name for {}", path.display()))?;
    std::fs::create_dir_all(themes_dir).and_then(|_| std::fs::write(themes_dir.join(format!("{name}.txt")), text)).map_err(|e| format!("theme: {e}"))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vvim-rice-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn export_then_import_keeps_the_users_own_files() {
        let (mine, theirs, rice) = (scratch("mine"), scratch("theirs"), scratch("rice"));
        std::fs::create_dir_all(mine.join("themes")).unwrap();
        std::fs::create_dir_all(mine.join("lua/plugins")).unwrap();
        std::fs::write(mine.join("themes/dusk.txt"), "bg0 - #101010").unwrap();
        std::fs::write(mine.join("lua/plugins/oil.lua"), "return { 'stevearc/oil.nvim' }").unwrap();
        let mut s = crate::settings::Settings::default();
        s.set_state("layout", crate::settings::Val::Text("niri".into())).unwrap();
        s.set_state("code.font", crate::settings::Val::Text("Iosevka \"Term\"".into())).unwrap();
        assert_eq!(export(&s.rice_settings(), &mine, &rice).unwrap(), 3);

        std::fs::create_dir_all(theirs.join("lua/plugins")).unwrap();
        std::fs::write(theirs.join("lua/plugins/oil.lua"), "-- their own").unwrap();
        let got = install(&rice, &theirs).unwrap();
        assert_eq!(got.settings, vec![("code.font".to_string(), "Iosevka \"Term\"".to_string()), ("layout".to_string(), "niri".to_string())]);
        assert_eq!((got.copied, got.kept.len()), (1, 1));
        assert_eq!(std::fs::read_to_string(theirs.join("lua/plugins/oil.lua")).unwrap(), "-- their own");
        assert!(theirs.join("themes/dusk.txt").is_file());
        assert!(install(&scratch("empty"), &theirs).is_err());
    }

    #[test]
    fn a_theme_imports_under_its_name_and_junk_is_refused() {
        let (src, themes) = (scratch("src"), scratch("themes"));
        std::fs::create_dir_all(src.join("rosy")).unwrap();
        let toml = "background = \"#1f1f28\"\nforeground = \"#dcd7ba\"\nred = \"#c34043\"\nyellow = \"#c0a36e\"\ngreen = \"#76946a\"\ncyan = \"#6a9589\"\nmagenta = \"#957fb8\"\n";
        std::fs::write(src.join("rosy/colors.toml"), toml).unwrap();
        std::fs::write(src.join("junk.txt"), "nothing here").unwrap();
        assert_eq!(import_theme(&src.join("rosy").display().to_string(), &themes).unwrap(), "rosy");
        assert!(themes.join("rosy.txt").is_file());
        assert!(import_theme(&src.join("junk.txt").display().to_string(), &themes).is_err());
    }
}
