//! Fills the HTML templates: the docs page with its tree and "on this page"
//! list, the cover page (and the 404 built from it), and the sitemap.

use std::collections::HashSet;

use crate::render::{Heading, Rendered};
use crate::{Kind, Opts, Site};

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

const SEP: &str = "<span class=\"sep\" aria-hidden=\"true\">/</span>";

fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut s = template.to_string();
    for (k, v) in vars {
        s = s.replace(&format!("{{{{{k}}}}}"), v);
    }
    s
}

fn docs_brand(o: &Opts) -> String {
    format!(
        r#"<a class="brand" href="{}/"><span>ultra sound <span data-product="{}">{}</span></span></a>"#,
        esc(&o.base), esc(&o.site), esc(&o.site)
    )
}

pub fn page(template: &str, o: &Opts, site: &Site, id: usize, body: &Rendered) -> String {
    let node = &site.nodes[id];
    let path = site.path_to(id);
    let title = if id == 0 {
        format!("{} docs · Ultra Sound", o.site)
    } else {
        format!("{} · {} docs · Ultra Sound", node.title, o.site)
    };

    // Phone summary: where you are, below the docs root.
    let trail: Vec<String> = path[1..].iter().map(|&n| esc(&site.nodes[n].name)).collect();
    let mnav = if trail.is_empty() { "docs".to_string() } else { trail.join(&format!(" {SEP} ")) };

    let tree = tree(site, id, &path);
    fill(
        template,
        &[
            ("title", &esc(&title)),
            ("base", &esc(&o.base)),
            ("home", &esc(&o.home)),
            ("brand", &docs_brand(o)),
            ("site", &esc(&o.site)),
            ("mnav", &mnav),
            ("tree", &tree),
            ("toc", &toc(&body.headings)),
            ("hero", &body.hero),
            ("content", &body.html),
        ],
    )
}

/// The docs tree. Folders on the path to the current page are open; every
/// other folder stays closed. Classes drive the CSS lines:
/// `p` = above the turn (line bright the whole way), `pt` = where the path
/// turns in (bright down to its tick), `last` = line stops at the tick.
fn tree(site: &Site, current: usize, path: &[usize]) -> String {
    let on_path: HashSet<usize> = path.iter().copied().collect();
    let root = &site.nodes[0];
    let mut s = String::new();
    let cur = if current == 0 { " cur\" aria-current=\"page" } else { "" };
    s.push_str(&format!("<a class=\"root anc{cur}\" href=\"{}\">docs/</a>", esc(&root.url)));
    ul(site, 0, current, &on_path, &mut s);
    s
}

fn ul(site: &Site, folder: usize, current: usize, on_path: &HashSet<usize>, s: &mut String) {
    let Kind::Folder { children, .. } = &site.nodes[folder].kind else { return };
    if children.is_empty() {
        return;
    }
    let turn = children.iter().position(|c| on_path.contains(c));
    s.push_str("<ul>");
    for (i, &c) in children.iter().enumerate() {
        let node = &site.nodes[c];
        let mut li = Vec::new();
        match turn {
            Some(k) if i < k => li.push("p"),
            Some(k) if i == k => li.push("pt"),
            _ => {}
        }
        if i + 1 == children.len() {
            li.push("last");
        }
        let label = if node.is_folder() { format!("{}/", node.name) } else { node.name.clone() };
        let a = if c == current {
            " class=\"cur\" aria-current=\"page\""
        } else if on_path.contains(&c) {
            " class=\"anc\""
        } else {
            ""
        };
        let class = if li.is_empty() { String::new() } else { format!(" class=\"{}\"", li.join(" ")) };
        s.push_str(&format!("<li{class}><a href=\"{}\"{a}>{}</a>", esc(&node.url), esc(&label)));
        if node.is_folder() && on_path.contains(&c) {
            ul(site, c, current, on_path, s);
        }
        s.push_str("</li>");
    }
    s.push_str("</ul>");
}

/// "On this page": the `##` headings with their `###` headings nested under them.
fn toc(headings: &[Heading]) -> String {
    let mut groups: Vec<(&Heading, Vec<&Heading>)> = Vec::new();
    for h in headings {
        match h.level {
            2 => groups.push((h, Vec::new())),
            3 => match groups.last_mut() {
                Some((_, subs)) => subs.push(h),
                None => groups.push((h, Vec::new())),
            },
            _ => {}
        }
    }
    if groups.is_empty() {
        return String::new();
    }
    let item = |h: &Heading, last: bool| {
        format!(
            "<li{}><a href=\"#{}\">{}</a>",
            if last { " class=\"last\"" } else { "" },
            esc(&h.id),
            esc(&h.text)
        )
    };
    let mut s = String::from("<nav class=\"tree toc\" aria-label=\"on this page\"><span class=\"root\">on this page</span><ul>");
    for (i, (h, subs)) in groups.iter().enumerate() {
        s.push_str(&item(h, i + 1 == groups.len()));
        if !subs.is_empty() {
            s.push_str("<ul>");
            for (j, sub) in subs.iter().enumerate() {
                s.push_str(&item(sub, j + 1 == subs.len()));
                s.push_str("</li>");
            }
            s.push_str("</ul>");
        }
        s.push_str("</li>");
    }
    s.push_str("</ul></nav>");
    s
}

/// The cover page, or the 404 page built from it.
pub fn cover(template: &str, o: &Opts, not_found: bool) -> String {
    let (title, header, heading, lead) = if not_found {
        (
            "nothing here · Ultra Sound",
            if o.site.is_empty() {
                format!("<a class=\"brand\" href=\"{}\">ultra sound</a>", esc(&o.home))
            } else {
                docs_brand(o)
            },
            "nothing here",
            String::new(),
        )
    } else {
        (
            "Ultra Sound",
            "<span class=\"brand\">ultra sound</span>".to_string(),
            "ultra sound",
            "<p class=\"lead\">the ultra sound relay, the ultra sound builder, and the money.</p>".to_string(),
        )
    };
    fill(
        template,
        &[("title", title), ("base", &esc(&o.base)), ("header", &header), ("heading", heading), ("lead", &lead)],
    )
}

pub fn sitemap(origin: &str, urls: &[String]) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    for u in urls {
        s.push_str(&format!("  <url><loc>{}{}</loc></url>\n", esc(origin), esc(u)));
    }
    s.push_str("</urlset>\n");
    s
}
