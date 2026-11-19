//! Markdown and HTML previews (Alt+R, a tile's preview button): the file as a web page in
//! a WebKit view over a tile beside it. Markdown becomes HTML here (pulldown-cmark), in the
//! theme's colours, with an anchor per top-level block so the page follows the cursor.

use pulldown_cmark::{Event, Options, Parser};

/// Which preview a file gets, by its name: `markdown`, `html`, or none.
pub fn kind_of(path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" | "mkd" => Some("markdown"),
        "html" | "htm" | "xhtml" => Some("html"),
        _ => None,
    }
}

/// Markdown as HTML, each top-level block after a `<div data-line="N">` (its 1-based first line).
pub fn markdown_body(text: &str) -> String {
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let line_of = |at: usize| starts.partition_point(|&s| s <= at);
    let mut events = Vec::new();
    let mut depth = 0usize;
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_FOOTNOTES;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        let top = depth == 0 && matches!(event, Event::Start(_) | Event::Rule);
        if top {
            events.push(Event::Html(format!("<div data-line=\"{}\"></div>", line_of(range.start)).into()));
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
        events.push(event);
    }
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, events.into_iter());
    html
}

/// A whole page for Markdown's `body`: the theme's colours (`#rrggbb`), scrolled to `line`.
pub fn markdown_page(body: &str, (bg, fg, muted, accent, block): (u32, u32, u32, u32, u32), line: u64) -> String {
    let hex = |c: u32| format!("#{c:06x}");
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>\
         html{{background:{bg};color:{fg};}}\
         body{{font:16px/1.6 -apple-system,'Inter','Segoe UI',sans-serif;max-width:860px;margin:0 auto;padding:24px 32px 50vh;}}\
         a{{color:{accent};}} h1,h2{{border-bottom:1px solid {block};padding-bottom:.3em;}}\
         code{{font-family:monospace;background:{block};padding:.15em .35em;border-radius:4px;}}\
         pre{{background:{block};padding:12px 16px;border-radius:6px;overflow:auto;}} pre code{{padding:0;background:none;}}\
         blockquote{{margin:0;padding:0 1em;color:{muted};border-left:3px solid {block};}}\
         table{{border-collapse:collapse;}} th,td{{border:1px solid {block};padding:4px 10px;}}\
         img{{max-width:100%;}} hr{{border:0;border-top:1px solid {block};}}\
         </style><script>{script}</script></head><body onload=\"vvimLine({line}, true)\">{body}</body></html>",
        bg = hex(bg),
        fg = hex(fg),
        muted = hex(muted),
        accent = hex(accent),
        block = hex(block),
        script = SCROLL,
    )
}

/// `vvimLine(n, always)`: the block holding line `n` scrolled into view (a third down), when
/// it is off screen or `always`.
const SCROLL: &str = "function vvimLine(n, always){let at=null;for(const e of document.querySelectorAll('[data-line]')){if(+e.dataset.line<=n)at=e;else break;}\
if(!at){if(always)scrollTo(0,0);return;}const y=at.getBoundingClientRect().top;\
if(always||y<0||y>innerHeight*0.85)scrollTo(0,y+scrollY-innerHeight/3);}";

/// The script that moves an open Markdown preview to `line`.
pub fn scroll_script(line: u64) -> String {
    format!("typeof vvimLine==='function'&&vvimLine({line}, false)")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_anchored_at_their_lines() {
        let html = markdown_body("# Title\n\ntext *here*\n\n- a\n- b\n");
        assert!(html.contains("<div data-line=\"1\"></div>\n<h1>Title</h1>"), "{html}");
        assert!(html.contains("<div data-line=\"3\"></div>\n<p>text <em>here</em></p>"), "{html}");
        assert!(html.contains("<div data-line=\"5\"></div>\n<ul>"), "{html}");
        // Only top-level blocks: the list's items get none.
        assert_eq!(html.matches("data-line").count(), 3);
    }

    #[test]
    fn previews_go_by_extension() {
        assert_eq!(kind_of("/a/README.md"), Some("markdown"));
        assert_eq!(kind_of("index.HTML"), Some("html"));
        assert_eq!(kind_of("main.rs"), None);
        assert_eq!(kind_of("Makefile"), None);
    }
}
