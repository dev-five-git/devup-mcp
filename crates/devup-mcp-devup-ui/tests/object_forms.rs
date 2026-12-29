//! An object can be written several ways and mean the same thing.
//!
//! oxc keeps moving these forms into node types of their own: a method left
//! `ObjectProperty`, and a quoted key left `PropertyKey::StringLiteral`. A
//! `match` that ends in `_ =>` still compiles after such a move and simply
//! stops seeing the form, so a finding disappears without a failing build.
//! Each test here writes one screen two ways and expects the same findings.

use devup_mcp_devup_ui::theme::{ProjectTheme, parse_project_theme};
use devup_mcp_devup_ui::ui_validate::{
    Severity, SourceFile, validate_bundle, validate_devup_ui_tsx,
};

fn theme() -> ProjectTheme {
    parse_project_theme(
        r##"{ "theme": { "colors": { "default": { "primary": "#752D2D" } }, "typography": {} } }"##,
    )
    .expect("fixture devup.json parses")
}

/// The rules reported for `tsx`, with how serious each one is.
fn rules(tsx: &str) -> Vec<(&'static str, Severity)> {
    validate_devup_ui_tsx(tsx, Some(&theme()), false)
        .violations
        .into_iter()
        .map(|violation| (violation.rule, violation.severity))
        .collect()
}

fn assert_same(rule: &str, one: &str, other: &str) {
    let (one_rules, other_rules) = (rules(one), rules(other));
    assert!(
        one_rules.iter().any(|(found, _)| *found == rule),
        "{rule} is not reported at all: {one_rules:?}\n{one}"
    );
    assert_eq!(one_rules, other_rules, "{one}\n{other}");
}

#[test]
fn quoted_keys_name_the_same_style() {
    assert_same(
        "unknown-token",
        r#"const card = css({ bg: "$missing" });"#,
        r#"const card = css({ "bg": "$missing" });"#,
    );
}

#[test]
fn quoted_keys_keep_their_name_in_the_message() {
    let found = validate_devup_ui_tsx(
        r#"const card = css({ "bg": color });"#,
        Some(&theme()),
        false,
    );
    let runtime = found.violations.iter().find(|v| v.rule == "runtime-value");
    let message = &runtime.expect("runtime-value").message;
    assert!(message.contains("bg"), "{message}");
}

#[test]
fn a_method_in_css_is_a_runtime_value() {
    assert_same(
        "runtime-value",
        "const card = css({ color: function () { return 1 } });",
        "const card = css({ color() { return 1 } });",
    );
    assert_same(
        "runtime-value",
        "const card = css({ _hover: { color: function () { return 1 } } });",
        "const card = css({ _hover: { color() { return 1 } } });",
    );
}

/// The rules reported for one component file in a bundle.
fn component_rules(content: &str) -> Vec<(&'static str, Severity)> {
    let file = SourceFile {
        path: "src/components/Card.tsx".into(),
        content: content.into(),
    };
    validate_bundle(&[file], None, false)
        .expect("one source file is a bundle")
        .violations
        .into_iter()
        .map(|violation| (violation.rule, violation.severity))
        .collect()
}

/// `queryFn() {}` is `queryFn: function () {}`, so it hides nothing about the
/// other options and the missing states stay an error.
#[test]
fn a_query_function_written_as_a_method_is_the_same_query() {
    for query in [
        "queryFn:async function(){return load()}",
        "async queryFn(){return load()}",
    ] {
        let found = component_rules(&format!(
            "import {{useQuery}} from '@tanstack/react-query'; export function Card() {{ const {{data}} = useQuery({{queryKey:['x'],{query}}}); return <div>{{data.name}}</div> }}"
        ));
        assert!(
            found.contains(&("react-query-states", Severity::Error)),
            "{query}: {found:?}"
        );
    }
}

#[test]
fn a_spread_handler_written_as_a_method_is_still_a_click_target() {
    for props in ["onClick:function(){go()}", "onClick(){go()}"] {
        let found = component_rules(&format!(
            "'use client'; import {{Box}} from '@devup-ui/react'; export function Card() {{ return <Box {{...{{{props}}}}}>x</Box> }}"
        ));
        assert!(
            found.iter().any(|(rule, _)| *rule == "missing-cursor"),
            "{props}: {found:?}"
        );
    }
}
