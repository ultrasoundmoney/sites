//! `gen` turns a folder of markdown docs into a static site.
//!
//! ```text
//! gen docs  --content content/relay --out dist/relay --site relay --origin https://relay-docs.ultrasound.money
//! gen cover --out dist/index --origin https://index.ultrasound.money
//! ```
//!
//! The docs repos stay plain GitHub markdown: no front matter, no config. Page
//! titles come from the first `# heading`, the tree from the folder layout, and
//! a folder's order from the order its README links to its children.

mod html;
mod render;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

const DEFAULT_HOME: &str = "https://index.ultrasound.money/";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("docs") => Opts::parse(&args[1..]).and_then(|o| build_docs(&o)),
        Some("cover") => Opts::parse(&args[1..]).and_then(|o| build_cover(&o)),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gen: {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "usage:
  gen docs  --content DIR --out DIR [--base /docs] --site NAME --origin URL [--theme DIR] [--cover FILE] [--home URL]
  gen cover --out DIR --origin URL [--theme DIR] [--cover FILE]";

/// Command-line options shared by both subcommands.
pub struct Opts {
    content: PathBuf,
    out: PathBuf,
    /// URL prefix the site is served under, `""` or `/docs`. No trailing slash.
    base: String,
    site: String,
    origin: String,
    theme: PathBuf,
    cover: PathBuf,
    home: String,
}

impl Opts {
    fn parse(args: &[String]) -> Result<Opts, String> {
        let mut map: HashMap<&str, &str> = HashMap::new();
        let mut it = args.iter();
        while let Some(flag) = it.next() {
            let key = flag
                .strip_prefix("--")
                .ok_or_else(|| format!("unexpected argument {flag:?}\n{USAGE}"))?;
            let value = it.next().ok_or_else(|| format!("--{key} needs a value"))?;
            map.insert(key, value);
        }
        let get = |k: &str, default: Option<&str>| -> Result<String, String> {
            map.get(k)
                .copied()
                .or(default)
                .map(str::to_string)
                .ok_or_else(|| format!("missing --{k}\n{USAGE}"))
        };
        let base = get("base", Some(""))?.trim_end_matches('/').to_string();
        if !base.is_empty() && !base.starts_with('/') {
            return Err("--base must start with / (e.g. /docs)".into());
        }
        Ok(Opts {
            content: PathBuf::from(get("content", Some("."))?),
            out: PathBuf::from(get("out", None)?),
            base,
            site: get("site", Some(""))?,
            origin: get("origin", None)?.trim_end_matches('/').to_string(),
            theme: PathBuf::from(get("theme", Some("theme"))?),
            cover: PathBuf::from(get("cover", Some("index/cover.html"))?),
            home: get("home", Some(DEFAULT_HOME))?,
        })
    }

    /// Folder on disk that maps to `base`.
    fn site_dir(&self) -> PathBuf {
        self.out.join(self.base.trim_start_matches('/'))
    }
}

// ---------------------------------------------------------------------------
// The site tree

pub enum Kind {
    /// A folder. `readme` is its README.md, if it has one; without one the
    /// generator writes a plain listing page for it.
    Folder { children: Vec<usize>, readme: Option<PathBuf> },
    Page { source: PathBuf },
}

pub struct Node {
    /// File stem or folder name, as shown in the tree.
    pub name: String,
    /// Path relative to the content root: `builders/bid-adjustment.md`, `builders`, `` for the root.
    pub rel: PathBuf,
    /// Site URL path, always ending in `/`.
    pub url: String,
    pub parent: Option<usize>,
    pub kind: Kind,
    pub title: String,
}

impl Node {
    pub fn is_folder(&self) -> bool {
        matches!(self.kind, Kind::Folder { .. })
    }
    pub fn source(&self) -> Option<&Path> {
        match &self.kind {
            Kind::Folder { readme, .. } => readme.as_deref(),
            Kind::Page { source } => Some(source),
        }
    }
}

pub struct Site {
    pub nodes: Vec<Node>,
    /// Content-relative markdown path → node, for link rewriting.
    pub by_md: HashMap<PathBuf, usize>,
    /// Content-relative folder path → node.
    pub by_dir: HashMap<PathBuf, usize>,
}

impl Site {
    /// The chain of nodes from the root down to `id`, both included.
    pub fn path_to(&self, id: usize) -> Vec<usize> {
        let mut chain = vec![id];
        let mut cur = id;
        while let Some(p) = self.nodes[cur].parent {
            chain.push(p);
            cur = p;
        }
        chain.reverse();
        chain
    }
}

fn is_markdown(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

fn is_readme(p: &Path) -> bool {
    p.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("readme.md"))
}

fn skip_entry(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

fn scan(content: &Path, base: &str) -> Result<Site, String> {
    let mut site = Site { nodes: Vec::new(), by_md: HashMap::new(), by_dir: HashMap::new() };
    let root = scan_dir(content, Path::new(""), None, base, &mut site)?
        .ok_or_else(|| format!("no markdown files under {}", content.display()))?;
    debug_assert_eq!(root, 0);
    // Titles need every file read once; the full render happens later.
    for node in &mut site.nodes {
        // `epbs/` has no README to take a title from.
        let fallback = match node.name.as_str() {
            _ if node.rel.as_os_str().is_empty() => "docs".to_string(),
            "epbs" => "ePBS".to_string(),
            name => name.to_string(),
        };
        node.title = match node.source() {
            Some(src) => {
                let text = fs::read_to_string(content.join(src))
                    .map_err(|e| format!("{}: {e}", src.display()))?;
                render::first_h1(&text).unwrap_or(fallback)
            }
            None => fallback,
        };
    }
    Ok(site)
}

/// Adds the folder at `rel` and everything under it. Returns `None` when the
/// folder holds no markdown at any depth, so it stays out of the tree.
fn scan_dir(
    content: &Path,
    rel: &Path,
    parent: Option<usize>,
    base: &str,
    site: &mut Site,
) -> Result<Option<usize>, String> {
    let dir = content.join(rel);
    let mut entries: Vec<(String, PathBuf, bool)> = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if skip_entry(&name) {
            continue;
        }
        let is_dir = entry.file_type().map_err(|e| e.to_string())?.is_dir();
        entries.push((name.clone(), rel.join(&name), is_dir));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let readme = entries.iter().find(|(_, p, d)| !d && is_readme(p)).map(|(_, p, _)| p.clone());
    let has_md = entries.iter().any(|(_, p, d)| !d && is_markdown(p));

    let id = site.nodes.len();
    site.nodes.push(Node {
        name: rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        rel: rel.to_path_buf(),
        url: url_for(base, rel),
        parent,
        kind: Kind::Folder { children: Vec::new(), readme: readme.clone() },
        title: String::new(),
    });

    let mut children = Vec::new();
    for (name, path, is_dir) in &entries {
        if *is_dir {
            if let Some(child) = scan_dir(content, path, Some(id), base, site)? {
                children.push(child);
            }
        } else if is_markdown(path) && !is_readme(path) {
            let stem = name[..name.len() - 3].to_string();
            let child = site.nodes.len();
            site.nodes.push(Node {
                name: stem.clone(),
                rel: path.clone(),
                url: url_for(base, &rel.join(&stem)),
                parent: Some(id),
                kind: Kind::Page { source: path.clone() },
                title: String::new(),
            });
            site.by_md.insert(path.clone(), child);
            children.push(child);
        }
    }

    if children.is_empty() && !has_md {
        site.nodes.truncate(id);
        return Ok(None);
    }

    if let Some(readme) = &readme {
        let text = fs::read_to_string(content.join(readme)).map_err(|e| format!("{}: {e}", readme.display()))?;
        order_by_readme(&mut children, &text, rel, site);
        site.by_md.insert(readme.clone(), id);
    }
    site.by_dir.insert(rel.to_path_buf(), id);
    if let Kind::Folder { children: c, .. } = &mut site.nodes[id].kind {
        *c = children;
    }
    Ok(Some(id))
}

/// Children follow the order their folder's README first links to them; the
/// rest keep alphabetical order after those.
fn order_by_readme(children: &mut [usize], readme: &str, dir: &Path, site: &Site) {
    let mut rank: HashMap<usize, usize> = HashMap::new();
    for target in render::link_targets(readme) {
        let Some(path) = target.split('#').next().filter(|p| !p.is_empty()) else { continue };
        if has_scheme(path) || path.starts_with('/') {
            continue;
        }
        let Some(resolved) = normalize(&dir.join(percent_decode(path))) else { continue };
        let hit = children.iter().copied().find(|&c| {
            let node = &site.nodes[c];
            node.rel == resolved
                || (node.is_folder() && resolved.parent() == Some(node.rel.as_path()) && is_readme(&resolved))
        });
        if let Some(c) = hit {
            let next = rank.len();
            rank.entry(c).or_insert(next);
        }
    }
    // Stable sort: unranked children keep their alphabetical order.
    children.sort_by_key(|c| rank.get(c).copied().unwrap_or(usize::MAX));
}

fn url_for(base: &str, rel: &Path) -> String {
    let mut url = format!("{base}/");
    for part in rel.components() {
        url.push_str(&part.as_os_str().to_string_lossy());
        url.push('/');
    }
    url
}

// ---------------------------------------------------------------------------
// Paths and links

pub fn has_scheme(s: &str) -> bool {
    if s.starts_with("//") {
        return true;
    }
    match s.find(':') {
        Some(i) => i > 0 && s[..i].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)),
        None => false,
    }
}

/// Resolves `.` and `..` without touching the filesystem. `None` when the path
/// climbs out of the content root.
pub fn normalize(p: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(x) => out.push(x),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(out)
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
            if let Ok(b) = u8::from_str_radix(hex, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Resolves links found in one markdown file, collecting files to copy and errors.
pub struct Linker<'a> {
    pub site: &'a Site,
    pub content: &'a Path,
    pub base: &'a str,
    /// Content-relative paths of non-markdown files to copy into the site.
    pub copies: &'a mut BTreeMap<PathBuf, ()>,
    pub errors: &'a mut Vec<String>,
    /// The markdown file being rendered, content-relative.
    pub from: &'a Path,
    /// URL of the page being rendered.
    pub page_url: &'a str,
    /// `(source file, page url, fragment)` for every `#anchor` into a page,
    /// checked once all pages are rendered.
    pub anchors: &'a mut Vec<(PathBuf, String, String)>,
}

impl Linker<'_> {
    /// Rewrites a link destination. Absolute URLs, `/paths` and `#anchors`
    /// pass through; relative paths must resolve inside the repo.
    pub fn rewrite(&mut self, dest: &str) -> String {
        if let Some(frag) = dest.strip_prefix('#') {
            self.anchor(self.page_url.to_string(), frag);
            return dest.to_string();
        }
        if dest.is_empty() || dest.starts_with('/') || has_scheme(dest) {
            return dest.to_string();
        }
        let (path, anchor) = match dest.find(['#', '?']) {
            Some(i) => (&dest[..i], &dest[i..]),
            None => (dest, ""),
        };
        let dir = self.from.parent().unwrap_or(Path::new(""));
        let Some(rel) = normalize(&dir.join(percent_decode(path))) else {
            self.errors.push(format!("{}: link {dest:?} leaves the repo", self.from.display()));
            return dest.to_string();
        };
        let page = self.site.by_md.get(&rel).or_else(|| self.site.by_dir.get(&rel));
        if let Some(&id) = page {
            let url = self.site.nodes[id].url.clone();
            if let Some(frag) = anchor.strip_prefix('#') {
                self.anchor(url.clone(), frag);
            }
            return format!("{url}{anchor}");
        }
        let on_disk = self.content.join(&rel);
        if on_disk.is_file() && !is_markdown(&rel) {
            self.copies.insert(rel.clone(), ());
            return format!("{}/{}{anchor}", self.base, rel.to_string_lossy());
        }
        self.errors.push(format!("{}: broken link {dest:?}", self.from.display()));
        dest.to_string()
    }

    fn anchor(&mut self, url: String, frag: &str) {
        if !frag.is_empty() {
            self.anchors.push((self.from.to_path_buf(), url, percent_decode(frag)));
        }
    }
}

// ---------------------------------------------------------------------------
// Build

fn build_docs(o: &Opts) -> Result<(), String> {
    if o.site.is_empty() {
        return Err("gen docs needs --site".into());
    }
    let site = scan(&o.content, &o.base)?;
    let template = read(&o.theme.join("page.html"))?;
    let cover = read(&o.cover)?;
    let out_dir = o.site_dir();
    clean_dir(&o.out)?;

    let mut copies = BTreeMap::new();
    let mut errors = Vec::new();
    let mut anchors = Vec::new();
    let mut ids: HashMap<String, HashSet<String>> = HashMap::new();
    let mut urls = Vec::new();

    for id in 0..site.nodes.len() {
        let node = &site.nodes[id];
        let body = match node.source() {
            Some(src) => {
                let text = read(&o.content.join(src))?;
                let mut linker = Linker {
                    site: &site,
                    content: &o.content,
                    base: &o.base,
                    copies: &mut copies,
                    errors: &mut errors,
                    from: src,
                    page_url: &node.url,
                    anchors: &mut anchors,
                };
                render::markdown(&text, &mut linker)
            }
            None => render::listing(&site, id),
        };
        ids.insert(node.url.clone(), body.headings.iter().map(|h| h.id.clone()).collect());
        let page = html::page(&template, o, &site, id, &body);
        let rel_url = node.url.strip_prefix(o.base.as_str()).unwrap_or(&node.url);
        write(&out_dir.join(rel_url.trim_start_matches('/')).join("index.html"), &page)?;
        urls.push(node.url.clone());
    }

    for (from, url, frag) in &anchors {
        if !ids.get(url).is_some_and(|set| set.contains(frag)) {
            errors.push(format!("{}: no heading #{frag} on {url}", from.display()));
        }
    }
    if !errors.is_empty() {
        errors.sort();
        errors.dedup();
        return Err(format!("{} link error(s):\n  {}", errors.len(), errors.join("\n  ")));
    }

    for rel in copies.keys() {
        let dest = out_dir.join(rel);
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::copy(o.content.join(rel), &dest).map_err(|e| format!("{}: {e}", rel.display()))?;
    }

    copy_theme(o, &out_dir)?;
    // The 404 page sits at the output root so a static host finds it for any path.
    write(&o.out.join("404.html"), &html::cover(&cover, o, true))?;
    write(&out_dir.join("sitemap.xml"), &html::sitemap(&o.origin, &urls))?;
    println!("{}: {} pages, {} files copied → {}", o.site, site.nodes.len(), copies.len(), o.out.display());
    Ok(())
}

fn build_cover(o: &Opts) -> Result<(), String> {
    let cover = read(&o.cover)?;
    let out_dir = o.site_dir();
    clean_dir(&o.out)?;
    write(&out_dir.join("index.html"), &html::cover(&cover, o, false))?;
    write(&o.out.join("404.html"), &html::cover(&cover, o, true))?;
    write(&out_dir.join("sitemap.xml"), &html::sitemap(&o.origin, &[format!("{}/", o.base)]))?;
    copy_theme(o, &out_dir)?;
    println!("cover → {}", o.out.display());
    Ok(())
}

/// Copies the stylesheet, favicon, wave assets and fonts next to the pages, under plain filenames.
fn copy_theme(o: &Opts, out_dir: &Path) -> Result<(), String> {
    for asset in ["site.css", "wave.svg", "wave.js", "favicon.png"] {
        fs::copy(o.theme.join(asset), out_dir.join(asset)).map_err(|e| format!("{asset}: {e}"))?;
    }
    let fonts = out_dir.join("fonts");
    fs::create_dir_all(&fonts).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(o.theme.join("fonts")).map_err(|e| format!("theme/fonts: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.path().extension().is_some_and(|e| e == "woff2") {
            fs::copy(entry.path(), fonts.join(entry.file_name())).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn clean_dir(dir: &Path) -> Result<(), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

fn read(p: &Path) -> Result<String, String> {
    fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn write(p: &Path, s: &str) -> Result<(), String> {
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(p, s).map_err(|e| format!("{}: {e}", p.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_paths() {
        assert_eq!(normalize(Path::new("a/../b/./c.md")), Some(PathBuf::from("b/c.md")));
        assert_eq!(normalize(Path::new("../x")), None);
    }

    #[test]
    fn schemes() {
        assert!(has_scheme("https://x.y"));
        assert!(has_scheme("mailto:a@b"));
        assert!(has_scheme("//cdn"));
        assert!(!has_scheme("foo.md"));
        assert!(!has_scheme("a/b.md#x:y"));
    }

    #[test]
    fn urls() {
        assert_eq!(url_for("/docs", Path::new("")), "/docs/");
        assert_eq!(url_for("/docs", Path::new("builders/bid-adjustment")), "/docs/builders/bid-adjustment/");
        assert_eq!(url_for("", Path::new("x")), "/x/");
    }

    #[test]
    fn decode() {
        assert_eq!(percent_decode("a%20b.md"), "a b.md");
        assert_eq!(percent_decode("100%"), "100%");
    }
}
