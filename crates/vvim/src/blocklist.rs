// SPDX-License-Identifier: GPL-3.0-or-later
//! The browser's ad and tracker blocking: uBlock / EasyList filter lists, turned by Brave's
//! engine (adblock-rust) into WebKit content-blocker rules, which WebKit compiles and keeps.
//! Network rules block requests; cosmetic rules hide elements.
// shortcut: uBlock's scriptlets, `removeparam`, `csp` and procedural cosmetics don't convert
// to WebKit's format and are skipped; run Brave's engine on requests if pages need them.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::time::Duration;

/// EasyList's own "Expires: 4 days".
const FRESH: Duration = Duration::from_secs(4 * 24 * 3600);

/// The lists' texts: https:// ones downloaded (curl) when their copy in `dir` is older than
/// `FRESH`, paths read as they are. A failed download, or an HTML page (a captive portal's
/// login answers any URL with one), keeps the old copy.
pub fn lists(sources: &str, dir: &Path) -> Vec<String> {
    let _ = std::fs::create_dir_all(dir);
    sources
        .split([',', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|source| {
            if !source.starts_with("https://") {
                return std::fs::read_to_string(crate::rice::expand(source)).ok();
            }
            let name: String = source.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).collect();
            let file = dir.join(name);
            let stale = std::fs::metadata(&file).and_then(|m| m.modified()).map_or(true, |t| t.elapsed().map_or(true, |age| age > FRESH));
            if stale {
                let part = file.with_extension("part");
                let got = std::process::Command::new("curl").args(["-sfL", "--max-time", "60", "-o"]).arg(&part).arg(source).status().is_ok_and(|s| s.success());
                if got && std::fs::read_to_string(&part).is_ok_and(|t| is_list(&t)) {
                    let _ = std::fs::rename(&part, &file);
                } else {
                    let _ = std::fs::remove_file(&part);
                }
            }
            std::fs::read_to_string(&file).ok()
        })
        .collect()
}

/// Filter lists are plain text; anything starting with a tag is a web page.
fn is_list(text: &str) -> bool {
    !text.trim_start().starts_with('<')
}

/// Names the lists' compiled form in WebKit's store: unchanged lists aren't converted again.
pub fn key(texts: &[String]) -> String {
    let mut h = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut h);
    texts.hash(&mut h);
    format!("vvim-{:016x}", h.finish())
}

/// WebKit's content-blocker JSON for the lists.
pub fn rules(texts: Vec<String>) -> Option<String> {
    let mut set = adblock::lists::FilterSet::new(true);
    for text in texts {
        set.add_filter_list(text, adblock::lists::ParseOptions::default());
    }
    let (rules, _) = set.into_content_blocking().ok()?;
    serde_json::to_string(&rules).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_pages_are_not_lists() {
        assert!(is_list("[Adblock Plus 2.0]\n||ads.example^"));
        assert!(is_list("! Title: EasyList\n"));
        assert!(!is_list("\n  <!DOCTYPE html><html><body>Log in to the Wi-Fi</body></html>"));
    }

    #[test]
    fn lists_become_webkit_rules() {
        let json = rules(vec!["||ads.example.com^\nexample.org##.banner\n".into()]).unwrap();
        assert!(json.contains("ads\\\\.example\\\\.com") || json.contains("ads.example.com"), "{json}");
        assert!(json.contains("css-display-none") && json.contains(".banner"), "{json}");
        assert_ne!(key(&["a".into()]), key(&["b".into()]));
    }

    #[test]
    #[ignore = "downloads the default lists"]
    fn the_default_lists_download_and_convert() {
        let dir = std::env::temp_dir().join(format!("vvim-lists-{}", std::process::id()));
        let sources = crate::settings::Settings::default().text("browser.blocklists").to_string();
        let texts = lists(&sources, &dir);
        assert_eq!(texts.len(), sources.split(',').count());
        let start = std::time::Instant::now();
        let json = rules(texts).unwrap();
        let count = serde_json::from_str::<Vec<serde_json::Value>>(&json).unwrap().len();
        eprintln!("{count} WebKit rules, {} KB, converted in {:?}", json.len() / 1024, start.elapsed());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
