//! `devup_site_check`: what is wrong with a served page, and where a project
//! decides it.
//!
//! devup-access-checker fetches the page and says which of several hundred
//! things it has. This module says which of those are problems, orders them,
//! ties them to sources when the project is given, and keeps what could not be
//! judged apart from what passed.
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use devup_access_checker::{Checker, Options, Presence, Report, normalize_url};
use devup_mcp_figma::{DevupError, ErrorCode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[path = "site_check/rules.rs"]
mod rules;
#[path = "site_check/sources.rs"]
mod sources;

use rules::{BROWSER_ONLY, MISSING, PRESENT, Severity, severity};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(extend("additionalProperties" = serde_json::json!({"not": {}})))]
pub struct SiteCheckInput {
    /// The page to check, public or a local server. https is assumed without a scheme.
    pub url: String,
    /// The app that serves it (the directory with src/app). Adds sources to each problem.
    #[serde(default)]
    pub project_root: Option<String>,
    /// Other pages of the site to sample, default 10; 0 checks only this URL.
    #[serde(default)]
    #[schemars(range(min = 0, max = 30))]
    pub pages: Option<usize>,
    /// Only these areas, e.g. accessibility, security, performance. All when omitted.
    #[serde(default)]
    #[schemars(length(max = 20))]
    pub areas: Vec<String>,
    /// Problems returned, default 60. Counts always cover all of them.
    #[serde(default)]
    #[schemars(range(min = 1, max = 400))]
    pub limit: Option<usize>,
}

fn invalid(message: impl Into<String>) -> DevupError {
    DevupError::new(ErrorCode::DevupInvalidInput, message.into(), false)
}

/// A URL this server may fetch for its caller. Local servers are what a
/// developer checks; link-local addresses hold cloud credentials instead.
fn target(input: &str) -> Result<url::Url, DevupError> {
    let url = normalize_url(input).map_err(|error| invalid(format!("url: {error}")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("url must be http or https."));
    }
    let blocked = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_link_local(),
        Some(url::Host::Ipv6(ip)) => {
            ip.is_unicast_link_local()
                || ip.to_ipv4_mapped().is_some_and(|ip| ip.is_link_local())
        }
        Some(url::Host::Domain(name)) => name.eq_ignore_ascii_case("metadata.google.internal"),
        None => true,
    };
    if blocked {
        return Err(invalid("url must name a site or a local server, not a link-local address."));
    }
    Ok(url)
}

pub(super) async fn run(input: SiteCheckInput) -> Result<Value, DevupError> {
    let url = target(&input.url)?;
    let root = match &input.project_root {
        Some(root) => Some(
            std::fs::canonicalize(root)
                .ok()
                .filter(|root| root.is_dir())
                .ok_or_else(|| invalid("projectRoot is not a directory."))?,
        ),
        None => None,
    };
    let mut options = Options::default();
    options.page_samples = input.pages.unwrap_or(10).min(30);
    options.page_timeout = Duration::from_secs(20);
    options.probe_timeout = Duration::from_secs(8);
    // The checker's future is not Send, so it is driven on a blocking thread
    // rather than by the task that answers this call.
    let handle = tokio::runtime::Handle::current();
    let page = url.to_string();
    let report = tokio::task::spawn_blocking(move || {
        handle.block_on(Checker::new(options).check(&page))
    })
    .await
    .map_err(|error| {
        DevupError::new(
            ErrorCode::DevupInvalidInput,
            format!("The check stopped before it finished: {error}"),
            true,
        )
    })?
        .map_err(|error| {
            DevupError::new(
                ErrorCode::DevupInvalidInput,
                format!("The page could not be fetched: {error}"),
                true,
            )
        })?;
    Ok(assess(&report, root.as_deref(), &input))
}

fn area(id: &str) -> &str {
    id.split('.').next().unwrap_or(id)
}

fn problem(id: &str, presence: Presence) -> Option<Severity> {
    match presence {
        Presence::Present => severity(&PRESENT, id),
        Presence::Missing => severity(&MISSING, id),
        _ => None,
    }
}

/// Evidence short enough to read, with what was cut said.
fn evidence(value: Option<&Value>) -> Value {
    match value {
        Some(Value::Array(items)) if items.len() > 8 => {
            json!({"first":items[..8],"total":items.len()})
        }
        Some(value) if value.to_string().len() > 1_500 => {
            json!({"excerpt":value.to_string().chars().take(1_500).collect::<String>(),"truncated":true})
        }
        Some(value) => value.clone(),
        None => Value::Null,
    }
}

fn fix(id: &str) -> &'static str {
    match id {
        "site.missing_h1" | "content.h1" => "Give the page one h1 that names it: render its title as the h1 (as=\"h1\") and keep its typography.",
        "meta.canonical_host_mismatch" | "transport.host_variant_duplicate" | "open_graph.url_host_mismatch" => "Choose one host: redirect the other to it permanently, and write that host in canonical, og:url and the sitemap.",
        "meta.favicon_ico_file" => "Serve a real icon at /favicon.ico; search engines and old clients request that path directly.",
        "accessibility.broken_id_refs" => "Point aria-controls and similar at an element that is in the document, or set the attribute only while that element is rendered.",
        "accessibility.focusable_aria_hidden" => "Hidden content must not take focus: use inert or hidden, or unmount it, instead of aria-hidden alone.",
        "accessibility.nested_interactive" => "A link or button cannot hold another control; place them side by side.",
        "accessibility.phrasing_content_violation" => "Use span-level elements (as=\"span\") inside button, label, span and headings.",
        "accessibility.aria_name_prohibited" => "Put aria-label on an element with a role (section, nav, button), or use visible text.",
        "accessibility.identical_link_text" => "Links with one text should share one destination; name what differs.",
        "performance.large_images" => "Serve a smaller WebP or AVIF at the drawn size, with srcset for other widths.",
        "performance.img_dimensions_missing" => "Give images width and height or an aspect ratio so the layout does not move while they load.",
        "security.clickjacking_unprotected" => "Send Content-Security-Policy: frame-ancestors 'self', or X-Frame-Options: SAMEORIGIN.",
        "security.csp" => "Send a Content-Security-Policy; start with Report-Only and enforce it once the reports are clean.",
        "security.x_content_type_options" => "Send X-Content-Type-Options: nosniff.",
        "security.referrer_policy" => "Send Referrer-Policy: strict-origin-when-cross-origin.",
        "transport.hsts" => "Send Strict-Transport-Security: max-age=31536000 once every host serves https.",
        "not_found_page.redirects" => "Answer an unknown path with 404 at that path instead of redirecting first.",
        "security.insecure_cookies" | "security.session_cookie_flags" => "Set Secure, HttpOnly and SameSite on cookies that scripts do not read.",
        _ => match area(id) {
            "meta" | "open_graph" | "twitter" | "indexing" => "Set it in the metadata of the page or its layout.",
            "structured_data" => "Correct the JSON-LD this page renders and check it with a rich results test.",
            "security" => "Set it where response headers are configured: the app, the server or the CDN.",
            "crawling" => "Correct the robots, sitemap or feed output.",
            "accessibility" => "Correct the element named in the evidence and check it with a keyboard and a screen reader.",
            "performance" => "Reduce or defer what the evidence names, and measure again.",
            _ => "Correct what the evidence names and run this check again.",
        },
    }
}

fn assess(report: &Report, root: Option<&Path>, input: &SiteCheckInput) -> Value {
    let project = root.map(sources::Project::read);
    let wanted = |id: &str| input.areas.is_empty() || input.areas.iter().any(|name| name == area(id));
    let mut problems = Vec::new();
    let mut unverified = Vec::new();
    let (mut facts, mut not_applicable) = (0, 0);
    for check in report.checks.iter().filter(|check| wanted(&check.id)) {
        let mut verdict = problem(&check.id, check.presence);
        // Removing the outline is only harmful where nothing replaces it.
        if check.id == "accessibility.outline_removed"
            && check
                .value
                .as_ref()
                .is_some_and(|value| value["hasFocusVisible"] == true)
        {
            verdict = Some(Severity::Low);
        }
        match (verdict, check.presence) {
            (Some(severity), _) => problems.push((severity, check)),
            (None, Presence::Unknown) => {
                unverified.push(json!({"id":check.id,"title":check.label,"reason":check.note}));
            }
            (None, Presence::NotApplicable) => not_applicable += 1,
            (None, _) => facts += 1,
        }
    }
    problems.sort_by_key(|(severity, _)| *severity);
    let mut by_severity = BTreeMap::from([("high", 0), ("medium", 0), ("low", 0)]);
    let mut by_area = BTreeMap::<&str, usize>::new();
    for (severity, check) in &problems {
        *by_severity.entry(severity.as_str()).or_default() += 1;
        *by_area.entry(area(&check.id)).or_default() += 1;
    }
    let total = problems.len();
    let limit = input.limit.unwrap_or(60).clamp(1, 400);
    let mut located = 0;
    let rows = problems
        .iter()
        .take(limit)
        .map(|(severity, check)| {
            let value = check.value.clone().unwrap_or(Value::Null);
            let mut row = json!({"id":check.id,"area":area(&check.id),"severity":severity.as_str(),
                "title":check.label,"found":match check.presence {
                    Presence::Missing => "missing",
                    _ => "present",
                },"evidence":evidence(check.value.as_ref()),"fix":fix(&check.id)});
            if let Some(note) = &check.note {
                row["note"] = json!(note);
            }
            if let Some(project) = &project {
                let sources = project.causes(&check.id, &value, &report.final_url);
                located += usize::from(!sources.is_empty());
                row["sourceState"] = json!(if sources.is_empty() { "not-found" } else { "located" });
                row["sources"] = json!(sources);
            }
            row
        })
        .collect::<Vec<_>>();
    let status = if report.blocked.is_some() {
        "blocked"
    } else if total > 0 {
        "problems"
    } else if unverified.is_empty() {
        "no-problems-found"
    } else {
        "unverified"
    };
    let mut result = json!({
        "status":status,"url":report.url,"finalUrl":report.final_url,"statusCode":report.status_code,
        "blocked":report.blocked,"durationMs":report.duration_ms,
        "counts":{"problems":total,"bySeverity":by_severity,"byArea":by_area,"unverified":unverified.len(),
            "facts":facts,"notApplicable":not_applicable},
        "problems":rows,"problemsTruncated":total > limit,"unverified":unverified,
        "browserRequired":BROWSER_ONLY,
        "scope":"Served HTML, headers and site files of this URL, with a sample of other pages. A fact is something the page has or lacks that is no problem by itself. Nothing here is a certification.",
        "checker":{"name":"devup-access-checker","version":"0.1.1","checks":report.checks.len()},
    });
    match &project {
        Some(project) => {
            result["sources"] = json!({"located":located,"of":rows_len(&result),"truncated":project.truncated,
                "basis":{"decides":"this file alone decides the fact","value":"the reported value is written here","candidate":"where such a thing is written; confirm before editing"},
                "note":"The served page may be built from another commit than this checkout. not-found usually means content from a CMS or API, or a server or CDN outside the project."});
        }
        None => {
            result["nextAction"] = json!("Pass projectRoot (the app that serves this page) to get the files and lines behind each problem.");
        }
    }
    result
}

fn rows_len(result: &Value) -> usize {
    result["problems"].as_array().map_or(0, Vec::len)
}

#[cfg(test)]
#[path = "site_check_tests.rs"]
mod tests;
