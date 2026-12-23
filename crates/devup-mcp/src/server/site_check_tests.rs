use super::*;
use devup_access_checker::CATALOG;

struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A homepage app: a page whose title is an h2, an empty favicon and a site
/// address written once.
fn app() -> Dir {
    let root = std::env::temp_dir().join(format!("site-check-{}", rand::random::<u64>()));
    for (path, text) in [
        ("next.config.ts", "export default { trailingSlash: true }"),
        ("public/favicon.ico", ""),
        ("src/utils/seo.ts", "// https://example.com is the site\nexport const SITE_ORIGIN = 'https://example.com'"),
        ("src/app/[lang]/layout.tsx", "\nexport async function generateMetadata() { return {} }\nexport default function L() { return null }"),
        ("src/app/[lang]/page.tsx", "export default function P() { return <Text as=\"h1\">Home</Text> }"),
        ("src/app/[lang]/(site)/solutions/page.tsx", "import { Hero } from '@/components/Hero'\nexport default function P() { return <Hero /> }"),
        ("src/app/[lang]/news/[id]/page.tsx", "export default function P() { return null }"),
        // Imports sort alphabetically; the page draws its title before the banner.
        ("src/app/[lang]/request/page.tsx", "import { Banner } from '@/components/Banner'\nimport { Title } from '@/components/Title'\nexport default function P() { return <><Title /><Banner /></> }"),
        ("src/components/Banner.tsx", "export const Banner = () => <Text as=\"h2\">Ask us</Text>"),
        ("src/components/Title.tsx", "export const Title = () => <Box>\n  <Text typography=\"titleSm\">Small</Text>\n  <Text typography=\"display\">Request</Text>\n</Box>"),
        ("src/mail.ts", "export const a = 'https://example.com/a'\nexport const b = 'https://example.com/b'\nexport const c = 'https://example.com/c'"),
        ("src/proxy.ts", "response.headers.set('location', url.toString())"),
        ("src/components/Hero.tsx", "export function Hero() {\n  return <Text as=\"h2\">Solutions</Text>\n}"),
        ("src/components/Menu.tsx", "export const Menu = () => <Box as=\"button\" aria-controls=\"floating-button-menu\" />"),
        ("node_modules/x/index.ts", "'https://example.com' SITE_ORIGIN"),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    Dir(root)
}

fn report(checks: Value) -> Report {
    serde_json::from_value(json!({"url":"https://www.example.com/","final_url":"https://www.example.com/ko/",
        "status_code":200,"duration_ms":1,"checks":checks}))
    .unwrap()
}

fn check(id: &str, presence: &str, value: Value) -> Value {
    let category = area(id);
    json!({"id":id,"category":category,"label":id,"presence":presence,"value":value})
}

fn input(value: Value) -> SiteCheckInput {
    let mut input = value;
    input["url"] = json!("https://www.example.com");
    serde_json::from_value(input).unwrap()
}

#[test]
fn every_rule_names_a_check_and_no_check_has_two_verdicts() {
    let known = CATALOG.iter().map(|entry| serde_json::to_value(entry).unwrap().to_string()).collect::<Vec<_>>();
    for lists in [&PRESENT, &MISSING] {
        let mut seen = std::collections::BTreeSet::new();
        for id in lists.iter().flat_map(|(_, ids)| ids.split_whitespace()) {
            assert!(seen.insert(id), "{id} is listed twice");
            assert!(known.iter().any(|entry| entry.contains(&format!("\"{id}\""))), "{id} is not a check");
        }
    }
    let present = PRESENT.iter().flat_map(|(_, ids)| ids.split_whitespace()).collect::<std::collections::BTreeSet<_>>();
    for id in MISSING.iter().flat_map(|(_, ids)| ids.split_whitespace()) {
        assert!(!present.contains(id), "{id} cannot be wrong both ways");
    }
}

#[test]
fn problems_are_judged_ordered_and_kept_apart_from_the_unknown() {
    let report = report(json!([
        check("meta.canonical", "present", json!({"href":"https://example.com/"})),
        check("security.csp", "missing", Value::Null),
        check("transport.mixed_content", "present", json!(["http://a/x.js"])),
        check("accessibility.long_alt", "present", json!(3)),
        check("performance.compression", "unknown", Value::Null),
        check("analytics.google", "missing", Value::Null),
        check("content.form_method_missing", "not_applicable", Value::Null),
    ]));
    let out = assess(&report, None, &input(json!({})));
    let ids = out["problems"].as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap()).collect::<Vec<_>>();
    assert_eq!(ids, ["transport.mixed_content", "security.csp", "accessibility.long_alt"]);
    assert_eq!(out["status"], "problems");
    assert_eq!(out["counts"]["unverified"], 1);
    assert_eq!(out["counts"]["facts"], 2);
    assert_eq!(out["unverified"][0]["id"], "performance.compression");
    assert!(out["nextAction"].as_str().unwrap().contains("projectRoot"));
    let only = assess(&report, None, &input(json!({"areas":["accessibility"]})));
    assert_eq!(only["counts"]["problems"], 1);
}

#[test]
fn nothing_judged_is_not_a_clean_site() {
    let report = report(json!([check("meta.title", "unknown", Value::Null)]));
    assert_eq!(assess(&report, None, &input(json!({})))["status"], "unverified");
}

#[test]
fn problems_lead_to_the_file_and_line_that_cause_them() {
    let app = app();
    let report = report(json!([
        check("site.missing_h1", "present", json!({"checked":2,"urls":["https://www.example.com/ko/solutions/","https://www.example.com/ko/news/7/","https://www.example.com/ko/request/"]})),
        check("meta.canonical_host_mismatch", "present", json!({"finalHost":"www.example.com","host":"example.com"})),
        check("meta.favicon_ico_file", "missing", Value::Null),
        check("accessibility.broken_id_refs", "present", json!(["aria-controls=_R_1d_-listbox", "aria-controls=floating-button-menu"])),
        check("security.csp", "missing", Value::Null),
        check("meta.description", "missing", Value::Null),
        check("performance.large_images", "present", json!([{"bytes":1946277,"url":"https://file.example.com/2026/178.png"}])),
    ]));
    let out = assess(&report, Some(&app.0), &input(json!({})));
    let sources = |id: &str| {
        let row = out["problems"].as_array().unwrap().iter().find(|row| row["id"] == id).unwrap();
        row["sources"].as_array().unwrap().iter()
            .map(|row| format!("{}:{} {}", row["path"].as_str().unwrap(), row["line"], row["basis"].as_str().unwrap()))
            .collect::<Vec<_>>()
    };
    assert_eq!(sources("site.missing_h1"), ["src/components/Hero.tsx:2 candidate", "src/app/[lang]/news/[id]/page.tsx:1 candidate", "src/components/Title.tsx:3 candidate"]);
    // The comment naming the address is not where it is set.
    assert_eq!(sources("meta.canonical_host_mismatch"), ["src/utils/seo.ts:2 value"]);
    assert_eq!(sources("meta.favicon_ico_file"), ["public/favicon.ico:1 decides"]);
    assert_eq!(sources("accessibility.broken_id_refs"), ["src/components/Menu.tsx:1 value"]);
    assert_eq!(sources("security.csp"), ["next.config.ts:1 candidate"]);
    assert_eq!(sources("meta.description"), ["src/app/[lang]/layout.tsx:2 candidate"]);
    // An image uploaded through a CMS is in no source, and that is said.
    assert!(sources("performance.large_images").is_empty());
    let favicon = out["problems"].as_array().unwrap().iter().find(|row| row["id"] == "meta.favicon_ico_file").unwrap();
    assert!(favicon["sources"][0]["detail"].as_str().unwrap().contains("0 bytes"));
}

#[tokio::test]
async fn addresses_that_hold_credentials_are_refused_before_any_request() {
    for url in ["http://169.254.169.254/latest/meta-data", "http://[fe80::1]/", "http://metadata.google.internal/", "file:///etc/passwd", ""] {
        let input = SiteCheckInput { url: url.into(), project_root: None, pages: None, areas: vec![], limit: None };
        assert!(run(input).await.is_err(), "{url}");
    }
    assert!(target("localhost:3000").is_ok() && target("devfive.kr").is_ok());
}
