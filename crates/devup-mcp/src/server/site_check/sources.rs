//! Where in a project a finding on the served page comes from.
//!
//! A checker sees HTML and headers; the person fixing them needs a file and a
//! line. Each kind of finding is looked up where a project decides it: the
//! route's page for a missing heading, the metadata export for a tag, the
//! config that sets headers, the literal a wrong value was copied from. A
//! candidate says how it was found, and nothing found is said as such.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

const MAX_FILES: usize = 6_000;
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 48 * 1024 * 1024;
const MAX_ROWS: usize = 5;

pub(super) struct Project {
    /// Text sources by project-relative path.
    files: BTreeMap<String, String>,
    /// Bytes of each file under a `public` directory.
    public: BTreeMap<String, u64>,
    /// Route pattern segments and the page that renders them.
    routes: Vec<(Vec<String>, String)>,
    pub truncated: bool,
}

/// How a source was tied to the finding.
#[derive(Clone, Copy)]
enum Basis {
    /// This file alone decides the reported fact.
    Decides,
    /// The reported value is written here.
    Value,
    /// The place such a thing is written; the finding does not name it.
    Candidate,
}

fn row(path: &str, line: usize, basis: Basis, detail: impl Into<String>) -> Value {
    json!({"path":path,"line":line,"basis":match basis {
        Basis::Decides => "decides",
        Basis::Value => "value",
        Basis::Candidate => "candidate",
    },"detail":detail.into()})
}

fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

fn is_text(name: &str) -> bool {
    [
        ".tsx", ".ts", ".jsx", ".js", ".mjs", ".html", ".css", ".conf", ".toml",
    ]
    .iter()
    .any(|extension| name.ends_with(extension))
        || matches!(name, "_headers" | "vercel.json" | "netlify.toml" | "Caddyfile")
}

fn is_test(path: &str) -> bool {
    path.contains("__tests__")
        || path.contains(".test.")
        || path.contains(".spec.")
        || path.contains(".stories.")
        || path.contains("/e2e/")
}

impl Project {
    pub(super) fn read(root: &Path) -> Self {
        let mut project = Self {
            files: BTreeMap::new(),
            public: BTreeMap::new(),
            routes: Vec::new(),
            truncated: false,
        };
        let mut total = 0;
        let mut pending = vec![root.to_path_buf()];
        while let Some(directory) = pending.pop() {
            for entry in std::fs::read_dir(&directory).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                // A link may lead out of the project or back into it.
                if kind.is_symlink() {
                    continue;
                }
                if kind.is_dir() {
                    if !name.starts_with('.')
                        && !["node_modules", "dist", "build", "target", "df", "coverage"]
                            .contains(&name.as_str())
                    {
                        pending.push(path);
                    }
                    continue;
                }
                let relative = relative(root, &path);
                let Ok(size) = entry.metadata().map(|file| file.len()) else {
                    continue;
                };
                if relative.split('/').any(|part| part == "public") {
                    project.public.insert(relative.clone(), size);
                }
                if !is_text(&name) || is_test(&relative) || size > MAX_FILE_BYTES {
                    continue;
                }
                if project.files.len() == MAX_FILES || total > MAX_TOTAL_BYTES {
                    project.truncated = true;
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    total += text.len();
                    project.files.insert(relative, text);
                }
            }
        }
        project.routes = project
            .files
            .keys()
            .filter_map(|path| Some((route(path)?, path.clone())))
            .collect();
        project
    }

    /// The page rendering a URL path: literal segments win over parameters.
    fn page(&self, url: &str) -> Option<&str> {
        let path = url::Url::parse(url)
            .map(|url| url.path().to_owned())
            .unwrap_or_else(|_| url.to_owned());
        let wanted = path.split('/').filter(|part| !part.is_empty()).collect::<Vec<_>>();
        self.routes
            .iter()
            .filter(|(pattern, _)| matches(pattern, &wanted))
            .max_by_key(|(pattern, _)| {
                pattern.iter().filter(|part| !part.starts_with('[')).count()
            })
            .map(|(_, page)| page.as_str())
    }

    /// Files a page is made of, nearest first.
    fn tree(&self, page: &str) -> Vec<String> {
        let mut seen = BTreeSet::from([page.to_owned()]);
        let mut order = vec![page.to_owned()];
        let mut at = 0;
        while at < order.len() && order.len() < 80 {
            let from = order[at].clone();
            at += 1;
            for import in imports(&self.files[&from]) {
                if let Some(path) = self.resolve(&from, &import)
                    && seen.insert(path.clone())
                {
                    order.push(path);
                }
            }
        }
        order
    }

    fn resolve(&self, from: &str, import: &str) -> Option<String> {
        let base = if let Some(rest) = import.strip_prefix("@/") {
            // `@/` is the src of the package the importing file is in.
            let package = from.split_once("src/").map_or("", |(package, _)| package);
            format!("{package}src/{rest}")
        } else if import.starts_with('.') {
            let directory = from.rsplit_once('/').map_or("", |(directory, _)| directory);
            let mut parts = directory.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>();
            for part in import.split('/') {
                match part {
                    "." | "" => {}
                    ".." => {
                        parts.pop()?;
                    }
                    part => parts.push(part),
                }
            }
            parts.join("/")
        } else {
            return None;
        };
        ["", ".tsx", ".ts", ".jsx", ".js", "/index.tsx", "/index.ts"]
            .iter()
            .map(|suffix| format!("{base}{suffix}"))
            .find(|path| self.files.contains_key(path))
    }

    /// Lines holding any of the needles.
    fn search(&self, needles: &[&str], basis: Basis, detail: &str) -> Vec<Value> {
        self.search_where(needles, basis, detail, |_| true)
    }

    fn search_where(
        &self,
        needles: &[&str],
        basis: Basis,
        detail: &str,
        keep: impl Fn(&str) -> bool,
    ) -> Vec<Value> {
        let mut found = Vec::new();
        for (path, text) in &self.files {
            for needle in needles.iter().filter(|needle| !needle.is_empty()) {
                for (at, _) in text.match_indices(needle).take(20) {
                    let line = line_of(text, at);
                    let written = text.lines().nth(line - 1).unwrap_or("").trim_start();
                    // Prose about a value is not where it is set.
                    if ["//", "*", "/*", "{/*"].iter().any(|mark| written.starts_with(mark)) {
                        continue;
                    }
                    if !keep(written) {
                        continue;
                    }
                    let shown = written.chars().take(100).collect::<String>();
                    found.push((path, line, format!("{detail}: {shown}")));
                }
            }
        }
        found.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        // Two places in one file say enough; the rest is other files' turn.
        let mut per_file = BTreeMap::<String, usize>::new();
        found.retain(|(path, _, _)| {
            let count = per_file.entry((*path).clone()).or_default();
            *count += 1;
            *count <= 2
        });
        found
            .into_iter()
            .take(MAX_ROWS)
            .map(|(path, line, detail)| row(path, line, basis, detail))
            .collect()
    }

    /// The metadata exports a URL is built from: its page, then its layouts.
    fn metadata(&self, url: &str) -> Vec<Value> {
        let mut paths = Vec::new();
        if let Some(page) = self.page(url) {
            paths.push(page.to_owned());
            let mut directory = page.rsplit_once('/').map_or("", |(directory, _)| directory);
            loop {
                for name in ["layout.tsx", "layout.jsx", "layout.js"] {
                    paths.push(format!("{directory}/{name}"));
                }
                match directory.rsplit_once('/') {
                    Some((parent, "app")) if !parent.is_empty() || directory == "app" => break,
                    Some((parent, _)) => directory = parent,
                    None => break,
                }
            }
        }
        let mut rows = paths
            .iter()
            .filter_map(|path| {
                let text = self.files.get(path)?;
                let at = ["function generateMetadata", "const metadata"]
                    .iter()
                    .find_map(|export| text.find(export))?;
                Some(row(path, line_of(text, at), Basis::Candidate, "metadata of this URL"))
            })
            .take(3)
            .collect::<Vec<_>>();
        if rows.is_empty() {
            rows = self
                .files
                .iter()
                .filter(|(path, _)| path.ends_with("index.html"))
                .filter_map(|(path, text)| {
                    let at = text.find("<head")?;
                    Some(row(path, line_of(text, at), Basis::Candidate, "document head"))
                })
                .take(2)
                .collect();
        }
        rows
    }

    /// Pages without a top heading, with the first lower one they render.
    fn headings(&self, urls: &[String]) -> Vec<Value> {
        let mut rows = Vec::new();
        for url in urls {
            let Some(page) = self.page(url) else {
                continue;
            };
            let tree = self.tree(page);
            let top = tree
                .iter()
                .find_map(|path| Some((path, find_heading(&self.files[path], &["h1"])?)));
            let title = self.title(page, &mut BTreeSet::new());
            rows.push(match (top, title) {
                (Some((path, line)), _) => row(path, line, Basis::Candidate, format!("{url}: an h1 is written here but was not in the served HTML; it may render under a condition or only in the browser")),
                (None, Some((path, line, true))) => row(&path, line, Basis::Candidate, format!("{url}: the first heading this page renders; make the page's title the h1")),
                (None, Some((path, line, false))) => row(&path, line, Basis::Candidate, format!("{url}: the first text styled as a title, but it is not a heading; add as=\"h1\"")),
                (None, None) => row(page, 1, Basis::Candidate, format!("{url}: no heading or title-styled text was found in this page or what it imports")),
            });
        }
        rows.truncate(12);
        rows
    }

    /// Where a page's title is written: the first heading or title-styled text
    /// in the order the page renders its components, not the order it imports
    /// them.
    fn title(&self, path: &str, seen: &mut BTreeSet<String>) -> Option<(String, usize, bool)> {
        enum Event {
            Title(bool),
            Child(String),
        }
        if seen.len() > 80 || !seen.insert(path.to_owned()) {
            return None;
        }
        let text = self.files.get(path)?;
        let mut events = Vec::new();
        for level in ["h1", "h2", "h3"] {
            for mark in [
                format!("as=\"{level}\""),
                format!("<{level}>"),
                format!("<{level} "),
            ] {
                events.extend(
                    text.match_indices(&mark)
                        .map(|(at, _)| (at, Event::Title(true))),
                );
            }
        }
        for (at, mark) in text.match_indices("typography=\"") {
            let style = text[at + mark.len()..].split('"').next().unwrap_or("");
            if style == "title"
                || ["display", "headline", "h1", "h2", "h3"]
                    .iter()
                    .any(|name| style.starts_with(name))
            {
                events.push((at, Event::Title(false)));
            }
        }
        for (names, import) in imported(text) {
            let Some(child) = self.resolve(path, &import) else {
                continue;
            };
            let used = names
                .iter()
                .filter_map(|name| {
                    text.match_indices(&format!("<{name}"))
                        .find(|(at, mark)| {
                            !text[at + mark.len()..].starts_with(|c: char| c.is_alphanumeric())
                        })
                        .map(|(at, _)| at)
                })
                .min();
            if let Some(at) = used {
                events.push((at, Event::Child(child)));
            }
        }
        events.sort_by_key(|(at, _)| *at);
        for (at, event) in events {
            match event {
                Event::Title(heading) => {
                    return Some((path.to_owned(), line_of(text, at), heading));
                }
                Event::Child(child) => {
                    if let Some(found) = self.title(&child, seen) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }

    /// Where a response header is written, or could be.
    fn header(&self, name: &str) -> Vec<Value> {
        let lower = name.to_ascii_lowercase();
        let rows = self.search(&[name, &lower], Basis::Value, "written here");
        if !rows.is_empty() {
            return rows;
        }
        self.files
            .keys()
            .filter(|path| {
                let file = path.rsplit('/').next().unwrap_or(path);
                file.starts_with("next.config") || file.ends_with(".conf") || file == "_headers"
            })
            .take(2)
            .map(|path| row(path, 1, Basis::Candidate, format!("nothing in this project sets {name}; add it here, or on the server or CDN in front of it")))
            .collect()
    }

    /// A file served from `public`, or the route that generates it.
    fn served(&self, name: &str) -> Vec<Value> {
        let mut rows = self
            .public
            .iter()
            .filter(|(path, _)| path.ends_with(&format!("public/{name}")))
            .map(|(path, bytes)| {
                let detail = if *bytes == 0 {
                    "this file is empty (0 bytes)".to_owned()
                } else {
                    format!("served as /{name} ({bytes} bytes)")
                };
                row(path, 1, Basis::Decides, detail)
            })
            .collect::<Vec<_>>();
        let stem = name.split('.').next().unwrap_or(name);
        rows.extend(
            self.files
                .keys()
                .filter(|path| {
                    [".ts", ".tsx", ".js"].iter().any(|extension| {
                        path.ends_with(&format!("app/{stem}{extension}"))
                            || path.ends_with(&format!("app/{name}/route{extension}"))
                    })
                })
                .map(|path| row(path, 1, Basis::Decides, format!("generates /{name}"))),
        );
        rows.truncate(MAX_ROWS);
        rows
    }

    /// The sources behind one finding on `url`.
    pub(super) fn causes(&self, id: &str, value: &Value, url: &str) -> Vec<Value> {
        let host = |field: &str| value[field].as_str().unwrap_or("").to_owned();
        match id {
            "content.h1" => self.headings(&[url.to_owned()]),
            "site.missing_h1" | "site.multiple_h1" => self.headings(&strings(&value["urls"])),
            "meta.canonical_host_mismatch"
            | "open_graph.url_host_mismatch"
            | "transport.host_variant_duplicate" => {
                let mut host = host("host");
                if host.is_empty() {
                    host = url::Url::parse(url)
                        .ok()
                        .and_then(|url| url.host_str().map(str::to_owned))
                        .unwrap_or_default();
                    host = host.trim_start_matches("www.").to_owned();
                }
                let (bare, www) = (format!("://{host}"), format!("://www.{host}"));
                self.search_where(&[&bare, &www], Basis::Value, "site address", |line| {
                    ["ORIGIN", "metadataBase", "canonical", "SITE", "BASE", "HOST"]
                        .iter()
                        .any(|word| line.contains(word))
                })
            }
            "meta.favicon_ico_file" => self.served("favicon.ico"),
            "meta.apple_touch_icon_file" => self.served("apple-touch-icon.png"),
            "geo.llms_txt" | "geo.llms_txt_link_format" => self.served("llms.txt"),
            _ if id.starts_with("meta.manifest") || id == "links.manifest" => {
                let mut rows = self.served("manifest.webmanifest");
                rows.extend(self.served("manifest.json"));
                rows
            }
            _ if id.starts_with("crawling.sitemap") => self.served("sitemap.xml"),
            _ if id.starts_with("crawling.robots") => self.served("robots.txt"),
            "accessibility.canvas_fallback_missing" => {
                self.search(&["<canvas"], Basis::Candidate, "canvas")
            }
            "accessibility.positive_tabindex" | "accessibility.tabbable_non_interactive" => {
                self.search(&["tabIndex={0}", "tabIndex={1}"], Basis::Candidate, "tabIndex")
            }
            "accessibility.justified_text" => self.search(
                &["textAlign=\"justify\"", "textAlign: 'justify'", "text-align: justify"],
                Basis::Candidate,
                "justified text",
            ),
            "accessibility.outline_removed" => self.search(
                &["outline=\"none\"", "outline: 'none'", "outline: none", "outline:none", "outline={0}"],
                Basis::Candidate,
                "removes the outline",
            ),
            "accessibility.zoom_disabled" => self.search(
                &["userScalable", "user-scalable", "maximumScale", "maximum-scale"],
                Basis::Value,
                "limits zoom",
            ),
            "security.target_blank_noopener" => {
                self.search(&["target=\"_blank\""], Basis::Candidate, "opens a new window")
            }
            "security.csp" | "security.csp_report_only_only" => {
                self.header("Content-Security-Policy")
            }
            "security.clickjacking_unprotected" | "security.x_frame_options_invalid" => {
                self.header("X-Frame-Options")
            }
            "security.x_content_type_options" | "security.x_content_type_options_invalid" => {
                self.header("X-Content-Type-Options")
            }
            "security.referrer_policy" | "security.referrer_policy_unsafe" => {
                self.header("Referrer-Policy")
            }
            "security.permissions_policy" => self.header("Permissions-Policy"),
            "transport.hsts" | "transport.hsts_invalid" | "transport.hsts_max_age_short" => {
                self.header("Strict-Transport-Security")
            }
            _ => {
                let named = self.literals(value);
                let tag = ["open_graph.", "twitter.", "structured_data."]
                    .iter()
                    .any(|area| id.starts_with(area))
                    || matches!(
                        id,
                        "meta.title"
                            | "meta.description"
                            | "meta.canonical"
                            | "meta.viewport"
                            | "meta.favicon"
                            | "meta.favicon_google_eligible"
                            | "meta.apple_touch_icon"
                            | "meta.theme_color"
                            | "meta.duplicate_tags"
                            | "meta.lang_locale_mismatch"
                            | "meta.description_same_as_title"
                            | "meta.title_half_empty"
                            | "indexing.meta_noindex"
                            | "indexing.robots_conflicting_directives"
                    );
                if named.is_empty() && tag {
                    self.metadata(url)
                } else {
                    named
                }
            }
        }
    }

    /// Values the finding quotes that the project writes itself.
    fn literals(&self, value: &Value) -> Vec<Value> {
        let mut words = Vec::new();
        quoted(value, &mut words);
        let mut rows = Vec::new();
        for word in words.iter().take(12) {
            // `aria-controls=menu` names an id, a URL the file it loads.
            let word = word.rsplit_once('=').map_or(word.as_str(), |(_, id)| id);
            let word = word.split(['?', '#']).next().unwrap_or(word);
            let word = if word.contains("://") || word.starts_with('/') {
                word.trim_end_matches('/').rsplit('/').next().unwrap_or(word)
            } else {
                word
            };
            // Short or generated words (React's useId) match by accident.
            if word.chars().count() < 6 || word.starts_with("_R_") || word.starts_with(':') {
                continue;
            }
            rows.extend(self.search(&[word], Basis::Value, "written here"));
            if rows.len() >= MAX_ROWS {
                break;
            }
        }
        rows.truncate(MAX_ROWS);
        rows
    }
}

fn quoted(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| quoted(item, out)),
        Value::Object(fields) => {
            for name in ["url", "urls", "src", "href", "id", "name", "text", "value"] {
                if let Some(value) = fields.get(name) {
                    quoted(value, out);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(PathBuf::from)
        .unwrap_or_default()
        .to_string_lossy()
        .replace('\\', "/")
}

/// `src/app/[lang]/(site)/news/page.tsx` -> `[lang]`, `news`.
fn route(path: &str) -> Option<Vec<String>> {
    let (directory, file) = path.rsplit_once('/')?;
    if !matches!(file, "page.tsx" | "page.jsx" | "page.js" | "page.ts") {
        return None;
    }
    let parts = directory.split('/').collect::<Vec<_>>();
    let app = parts.iter().position(|part| *part == "app")?;
    Some(
        parts[app + 1..]
            .iter()
            .filter(|part| !part.starts_with('(') && !part.starts_with('@'))
            .map(|part| (*part).to_owned())
            .collect(),
    )
}

fn matches(pattern: &[String], wanted: &[&str]) -> bool {
    match (pattern.first(), wanted.first()) {
        (None, None) => true,
        (Some(part), _) if part.starts_with("[[...") => true,
        (Some(part), Some(_)) if part.starts_with("[...") => true,
        (Some(part), Some(word)) if part.starts_with('[') || part == word => {
            matches(&pattern[1..], &wanted[1..])
        }
        _ => false,
    }
}

fn imports(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for mark in ["from '", "from \"", "import('", "import(\""] {
        for (at, _) in text.match_indices(mark) {
            let rest = &text[at + mark.len()..];
            if let Some(end) = rest.find(['\'', '"']) {
                found.push((at, rest[..end].to_owned()));
            }
        }
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, import)| import).collect()
}

/// The components each import names, and what they are imported from.
fn imported(text: &str) -> Vec<(Vec<String>, String)> {
    text.match_indices("import ")
        .filter_map(|(at, mark)| {
            let rest = &text[at + mark.len()..];
            let from = rest.find(" from ").filter(|end| *end < 2_000)?;
            let clause = &rest[..from];
            // Another statement in between means this one had no `from`.
            if clause.contains([';', '(']) {
                return None;
            }
            let source = rest[from + " from ".len()..].trim_start();
            let quote = source.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
            let source = source[1..].split(quote).next()?.to_owned();
            let names = clause
                .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                .filter(|name| name.starts_with(|c: char| c.is_ascii_uppercase()))
                .map(str::to_owned)
                .collect();
            Some((names, source))
        })
        .collect()
}

fn find_heading(text: &str, levels: &[&str]) -> Option<usize> {
    levels
        .iter()
        .flat_map(|level| {
            [
                format!("as=\"{level}\""),
                format!("as='{level}'"),
                format!("<{level}>"),
                format!("<{level} "),
            ]
        })
        .filter_map(|mark| text.find(&mark))
        .min()
        .map(|at| line_of(text, at))
}
