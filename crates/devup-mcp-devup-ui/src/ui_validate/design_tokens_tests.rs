use super::design_tokens::{TokenComparison, TokenKind, TokenScope, compare_tokens};

/// Figma 2056-64201: a sort button with a triangle in the secondary grey.
const SORT: &str = r#"export function Sort() { return (
  <Flex alignItems="center" gap="4px">
    <Text color="$textSub" typography="bodyMed">Newest</Text>
    <Box bg="$textSub" boxSize="16px" maskImage="url(/icons/triangle-down.svg)" />
  </Flex>
); }"#;

fn compare(code: &str, scope: &TokenScope<'_>) -> TokenComparison {
    compare_tokens(SORT, &TokenScope::default(), code, scope)
}

fn kinds(result: &TokenComparison) -> Vec<TokenKind> {
    result.differences.iter().map(|item| item.kind).collect()
}

#[test]
fn a_similar_icon_and_another_colour_are_one_difference_each() {
    let wrong = r#"export function SortButton({ onClick }) { return (
  <Box as="button" onClick={onClick}>
    <Flex gap={1}><Text typography="bodyMed" color="$text">Newest</Text>
    <Box bg="$text" maskImage="url(/icons/chevron-down.svg)" /></Flex>
  </Box>
); }"#;
    let found = compare(wrong, &TokenScope::default());
    assert_eq!(kinds(&found), [TokenKind::Icon, TokenKind::Color], "{found:?}");
    assert_eq!(found.differences[0].design.as_deref(), Some("/icons/triangle-down.svg"));
    assert_eq!(
        found.differences[0].implementation.as_deref(),
        Some("/icons/chevron-down.svg")
    );
    assert_eq!(found.differences[1].design.as_deref(), Some("$textSub"));
    assert_eq!(found.differences[1].implementation.as_deref(), Some("$text"));

    let fixed = wrong.replace("$text\"", "$textSub\"").replace("chevron-down", "triangle-down");
    let found = compare(&fixed, &TokenScope::default());
    assert!(found.differences.is_empty() && found.unverified.is_empty(), "{found:?}");
    assert_eq!(found.compared, 4);
}

#[test]
fn one_wrong_use_beside_a_right_one_is_still_reported() {
    let found = compare(
        &SORT.replace("bg=\"$textSub\"", "bg=\"$text\""),
        &TokenScope::default(),
    );
    assert_eq!(kinds(&found), [TokenKind::Color]);
    assert_eq!(found.differences[0].design, None);
    assert_eq!(found.differences[0].implementation.as_deref(), Some("$text"));
}

#[test]
fn typography_and_spacing_are_compared_by_value() {
    let found = compare(
        &SORT.replace("bodyMed", "bodySm").replace("gap=\"4px\"", "gap={2}"),
        &TokenScope::default(),
    );
    assert_eq!(kinds(&found), [TokenKind::Typography, TokenKind::Spacing]);
    assert_eq!(found.differences[1].implementation.as_deref(), Some("8px"));
}

#[test]
fn open_and_closed_are_different_states() {
    let code = SORT.replace(
        "maskImage=\"url(/icons/triangle-down.svg)\"",
        "maskImage={open ? 'url(/icons/triangle-up.svg)' : 'url(/icons/triangle-down.svg)'}",
    );
    let at = |open: bool| TokenScope {
        conditions: [("open".to_owned(), open)].into(),
        ..Default::default()
    };
    assert!(compare(&code, &at(false)).differences.is_empty());
    let swapped = compare(&code, &at(true));
    assert_eq!(kinds(&swapped), [TokenKind::Icon]);
    // Without the condition's value, either branch could be the drawn one.
    let unknown = compare(&code, &TokenScope::default());
    assert!(unknown.differences.is_empty());
    assert_eq!(unknown.unverified.len(), 1);
}

#[test]
fn a_hover_style_answers_for_hover_and_not_for_rest() {
    let code = SORT.replace(
        "<Text color=\"$textSub\"",
        "<Text color=\"$textSub\" _hover={{ color: '$primary' }}",
    );
    assert!(compare(&code, &TokenScope::default()).differences.is_empty());
    let hover = compare(
        &code,
        &TokenScope {
            state: Some("hover"),
            ..Default::default()
        },
    );
    assert_eq!(hover.differences[0].implementation.as_deref(), Some("$primary"));
}

#[test]
fn what_another_component_may_draw_is_unverified_not_a_match() {
    let code = r#"export function A() { return <Flex gap="4px"><Text color="$textSub" typography="bodyMed" /><Icon name="down" /></Flex>; }"#;
    let found = compare(code, &TokenScope::default());
    assert!(found.differences.is_empty());
    assert_eq!(found.unverified.len(), 1);
    assert!(found.unverified[0].reason.contains("<Icon>"));
    let missing = compare(
        code,
        &TokenScope {
            component: Some("Missing"),
            ..Default::default()
        },
    );
    assert_eq!(missing.unverified.len(), 1);
}

#[test]
fn only_the_named_component_is_read() {
    let code = format!("{SORT}\nexport const Other = () => <Text color=\"$error\" />;");
    let named = TokenScope {
        component: Some("Sort"),
        ..Default::default()
    };
    assert!(compare(&code, &named).differences.is_empty());
    assert_eq!(compare(&code, &TokenScope::default()).differences.len(), 1);
}
