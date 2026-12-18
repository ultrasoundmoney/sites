//! Markdown → HTML, close to what GitHub renders for the same file.

use std::collections::HashMap;

use pulldown_cmark::{html, Alignment, CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::html::esc;
use crate::{Kind, Linker, Site};

pub struct Heading {
    pub level: u8,
    pub text: String,
    pub id: String,
}

pub struct Rendered {
    pub hero: String,
    pub html: String,
    pub headings: Vec<Heading>,
}

fn options() -> Options {
    // CommonMark plus the GFM extensions GitHub enables. Heading attributes
    // (`# Title {#id}`) stay off so such text renders as it does on GitHub.
    Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
}

/// Text of the first `# heading`, if any.
pub fn first_h1(md: &str) -> Option<String> {
    let mut inside = false;
    let mut text = String::new();
    for ev in Parser::new_ext(md, options()) {
        match ev {
            Event::Start(Tag::Heading { level: HeadingLevel::H1, .. }) => inside = true,
            Event::End(TagEnd::Heading(HeadingLevel::H1)) => return Some(text.trim().to_string()),
            Event::Text(t) | Event::Code(t) if inside => text.push_str(&t),
            _ => {}
        }
    }
    None
}

/// Link destinations in document order.
pub fn link_targets(md: &str) -> Vec<String> {
    Parser::new_ext(md, options())
        .filter_map(|ev| match ev {
            Event::Start(Tag::Link { dest_url, .. }) => Some(dest_url.to_string()),
            _ => None,
        })
        .collect()
}

pub fn markdown(md: &str, linker: &mut Linker) -> Rendered {
    // Pass 1: rewrite links and images, autolink bare URLs in text.
    let mut link_depth = 0usize;
    let mut in_code = false;
    let mut events: Vec<Event> = Vec::new();
    for ev in Parser::new_ext(md, options()) {
        match ev {
            Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
                link_depth += 1;
                let dest_url = CowStr::from(linker.rewrite(&dest_url));
                events.push(Event::Start(Tag::Link { link_type, dest_url, title, id }));
            }
            Event::End(TagEnd::Link) => {
                link_depth = link_depth.saturating_sub(1);
                events.push(ev);
            }
            Event::Start(Tag::Image { link_type, dest_url, title, id }) => {
                let dest_url = CowStr::from(linker.rewrite(&dest_url));
                events.push(Event::Start(Tag::Image { link_type, dest_url, title, id }));
            }
            Event::Start(Tag::CodeBlock(_)) => {
                in_code = true;
                events.push(ev);
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code = false;
                events.push(ev);
            }
            Event::Text(t) if link_depth == 0 && !in_code => autolink(&t, &mut events),
            other => events.push(other),
        }
    }

    render_events(events, md.len())
}

fn render_events(events: Vec<Event<'_>>, source_len: usize) -> Rendered {
    // Pass 2: heading ids, and tables wrapped in a scroll box with numeric cells marked.
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    let mut hero = String::new();
    let mut headings = Vec::new();
    let mut slugs: HashMap<String, usize> = HashMap::new();
    let mut aligns: Vec<Alignment> = Vec::new();
    let mut in_head = false;
    let mut col = 0usize;
    let mut buf: Option<Vec<Event>> = None;

    for ev in events {
        match ev {
            Event::Start(Tag::Heading { .. }) | Event::Start(Tag::TableCell) => {
                buf = Some(Vec::new());
            }
            Event::End(TagEnd::Heading(level)) => {
                let inner = buf.take().unwrap_or_default();
                let text = plain_text(&inner);
                let id = unique_slug(&text, &mut slugs);
                let n = level as u8;
                let is_title = n == 1 && hero.is_empty() && out.is_empty();
                out.push(Event::Html(format!("<h{n} id=\"{}\">", esc(&id)).into()));
                out.extend(inner);
                out.push(Event::Html(format!("</h{n}>\n").into()));
                // Lift only a leading title, preserving its inline markup and anchor.
                if is_title {
                    html::push_html(&mut hero, out.drain(..));
                }
                headings.push(Heading { level: n, text, id });
            }
            Event::End(TagEnd::TableCell) => {
                let inner = buf.take().unwrap_or_default();
                let tag = if in_head { "th" } else { "td" };
                let mut attrs = String::new();
                if !in_head && is_numeric(&plain_text(&inner)) {
                    attrs.push_str(" class=\"num\"");
                }
                match aligns.get(col) {
                    Some(Alignment::Left) => attrs.push_str(" style=\"text-align:left\""),
                    Some(Alignment::Center) => attrs.push_str(" style=\"text-align:center\""),
                    Some(Alignment::Right) => attrs.push_str(" style=\"text-align:right\""),
                    _ => {}
                }
                out.push(Event::Html(format!("<{tag}{attrs}>").into()));
                out.extend(inner);
                out.push(Event::Html(format!("</{tag}>").into()));
                col += 1;
            }
            Event::Start(Tag::Table(a)) => {
                aligns = a;
                out.push(Event::Html("<div class=\"tbl\"><table>\n".into()));
            }
            Event::End(TagEnd::Table) => out.push(Event::Html("</tbody></table></div>\n".into())),
            Event::Start(Tag::TableHead) => {
                in_head = true;
                col = 0;
                out.push(Event::Html("<thead><tr>".into()));
            }
            Event::End(TagEnd::TableHead) => {
                in_head = false;
                out.push(Event::Html("</tr></thead>\n<tbody>\n".into()));
            }
            Event::Start(Tag::TableRow) => {
                col = 0;
                out.push(Event::Html("<tr>".into()));
            }
            Event::End(TagEnd::TableRow) => out.push(Event::Html("</tr>\n".into())),
            other => match &mut buf {
                Some(b) => b.push(other),
                None => out.push(other),
            },
        }
    }

    let mut html_out = String::with_capacity(source_len * 2);
    html::push_html(&mut html_out, out.into_iter());
    Rendered { hero, html: html_out, headings }
}

/// The page for a folder with no README: its title and its children.
pub fn listing(site: &Site, id: usize) -> Rendered {
    let node = &site.nodes[id];
    let hero = format!("<h1 id=\"top\">{}</h1>", esc(&node.title));
    let mut s = String::from("<ul>\n");
    if let Kind::Folder { children, .. } = &node.kind {
        for &c in children {
            let child = &site.nodes[c];
            s.push_str(&format!("<li><a href=\"{}\">{}</a></li>\n", esc(&child.url), esc(&child.title)));
        }
    }
    s.push_str("</ul>\n");
    Rendered { hero, html: s, headings: Vec::new() }
}

fn plain_text(events: &[Event]) -> String {
    let mut s = String::new();
    for ev in events {
        match ev {
            Event::Text(t) | Event::Code(t) => s.push_str(t),
            Event::SoftBreak | Event::HardBreak => s.push(' '),
            _ => {}
        }
    }
    s.trim().to_string()
}

/// GitHub's heading anchor: lowercase, keep letters, digits, `_`, `-` and
/// spaces, spaces become `-`. Repeats get `-1`, `-2`, …
pub fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-' || *c == ' ')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn unique_slug(text: &str, seen: &mut HashMap<String, usize>) -> String {
    let base = slug(text);
    let count = seen.entry(base.clone()).or_insert(0);
    let id = if *count == 0 { base.clone() } else { format!("{base}-{count}") };
    *count += 1;
    id
}

/// Whether a table cell reads as a figure: digits and number punctuation,
/// optionally with a unit, so it can be set in mono.
fn is_numeric(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return false;
    }
    let units = ["gwei", "wei", "eth", "ms", "kb", "mb", "gb", "%", "s", "x"];
    let mut core = t.as_str();
    for u in units {
        if let Some(rest) = core.strip_suffix(u) {
            core = rest.trim_end();
            break;
        }
    }
    let core = core.strip_prefix('~').unwrap_or(core);
    core.chars().any(|c| c.is_ascii_digit())
        && core.chars().all(|c| c.is_ascii_digit() || " .,_+-−–/:<>≤≥".contains(c))
}

/// Turns bare `http(s)://` URLs in text into links, as GitHub does.
fn autolink<'a>(text: &CowStr<'a>, out: &mut Vec<Event<'a>>) {
    let s: &str = text;
    let mut rest = s;
    let mut found = false;
    while let Some(start) = find_url(rest) {
        let tail = &rest[start..];
        let mut end = tail.find(|c: char| c.is_whitespace() || c == '<').unwrap_or(tail.len());
        // Trailing punctuation belongs to the sentence, as does an unbalanced `)`.
        loop {
            let url = &tail[..end];
            let last = url.chars().last();
            match last {
                Some('.' | ',' | ':' | ';' | '!' | '?' | '"' | '\'' | '*' | '_') => end -= 1,
                Some(')') if url.matches('(').count() < url.matches(')').count() => end -= 1,
                _ => break,
            }
        }
        let url = &tail[..end];
        if url.len() <= "https://".len() {
            break;
        }
        found = true;
        if start > 0 {
            out.push(Event::Text(rest[..start].to_string().into()));
        }
        out.push(Event::InlineHtml(format!("<a href=\"{0}\">{0}</a>", esc(url)).into()));
        rest = &tail[end..];
    }
    if !found {
        out.push(Event::Text(text.clone()));
    } else if !rest.is_empty() {
        out.push(Event::Text(rest.to_string().into()));
    }
}

fn find_url(s: &str) -> Option<usize> {
    let a = s.find("https://");
    let b = s.find("http://");
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_leading_title_moves_to_the_banner() {
        let md = "# `getHeader` timing\n\nBody\n\n# getHeader timing";
        let page = render_events(Parser::new(md).collect(), md.len());
        assert_eq!(page.hero, "<h1 id=\"getheader-timing\"><code>getHeader</code> timing</h1>\n");
        assert_eq!(page.html, "<p>Body</p>\n<h1 id=\"getheader-timing-1\">getHeader timing</h1>\n");
        assert_eq!(page.headings[0].id, "getheader-timing");

        let md = "Intro\n\n# Details";
        let page = render_events(Parser::new(md).collect(), md.len());
        assert!(page.hero.is_empty());
        assert!(page.html.contains("<h1 id=\"details\">Details</h1>"));
    }

    #[test]
    fn github_slugs() {
        assert_eq!(slug("Bid adjustment"), "bid-adjustment");
        assert_eq!(slug("Dehydrated submissions (x-hydrate)"), "dehydrated-submissions-x-hydrate");
        assert_eq!(slug("Direct regional connections (advanced)"), "direct-regional-connections-advanced");
        assert_eq!(slug("`getHeader` timing"), "getheader-timing");
        assert_eq!(slug("A & B"), "a--b");
    }

    #[test]
    fn repeat_slugs() {
        let mut seen = HashMap::new();
        assert_eq!(unique_slug("Example", &mut seen), "example");
        assert_eq!(unique_slug("Example", &mut seen), "example-1");
    }

    #[test]
    fn numeric_cells() {
        assert!(is_numeric("1.00 ETH"));
        assert!(is_numeric("250ms"));
        assert!(is_numeric("12,000"));
        assert!(is_numeric("~5 s"));
        assert!(!is_numeric("US"));
        assert!(!is_numeric("tyo-1"));
        assert!(!is_numeric(""));
    }

    #[test]
    fn autolinks() {
        let mut out = Vec::new();
        autolink(&CowStr::from("see https://x.y/a(b). ok"), &mut out);
        let mut s = String::new();
        html::push_html(&mut s, out.into_iter());
        assert_eq!(s, "see <a href=\"https://x.y/a(b)\">https://x.y/a(b)</a>. ok");
    }
}
