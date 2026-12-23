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
    let named = TokenScope {
        component: Some("Sort"),
        ..Default::default()
    };
    let found = compare(&SORT.replace("bg=\"$textSub\"", "bg=\"$text\""), &named);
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
            component: Some("Sort"),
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
    let other = TokenScope {
        component: Some("Other"),
        ..Default::default()
    };
    let found = compare(&code, &other);
    assert!(found.differences.iter().any(|item| item.implementation.as_deref() == Some("$error")));
    assert_eq!(compare(&code, &TokenScope::default()).unverified.len(), 1);
}

/// Braillify Studio's toolbar: one button inside a larger component, using
/// that editor's own names for the design's values.
const TOOLBAR: &str = r#"export function Toolbar({ open, align }) { return (
  <Flex bg="$editorInnerBg" gap="12px">
    <Box bg="$editorError" maskImage="url(/pencil.svg)" />
    <Button
      _active={{ bg: '$editorGray200' }}
      color={open ? '$editorText' : '$editorTextSub'}
      gap="4px"
      typography="editorCaptionMed"
    >
      {align}
      <Box bg="$editorCaption" boxSize="16px" maskImage="url(/editor-tools/triangle.svg)" />
    </Button>
  </Flex>
); }"#;

const ALIGN: &str = r#"export function Align() { return (
  <Center gap="4px">
    <Text color="$textSub" typography="captionMed">Left</Text>
    <Box bg="$caption" boxSize="16px" maskImage="url(/icons/triangle.svg)" />
  </Center>
); }"#;

fn theme(family: &str) -> crate::theme::ProjectTheme {
    crate::theme::parse_project_theme(&format!(
        r##"{{"theme":{{"colors":{{
            "light":{{"textSub":"#555A68","editorTextSub":"#555a68","caption":"#6E717C","editorCaption":"#6e717c","text":"#23262C","editorText":"#23262c"}},
            "dark":{{"textSub":"#AEB3BC","editorTextSub":"#aeb3bc","caption":"#9A9DA8","editorCaption":"#9a9da8","text":"#FFF","editorText":"#ffffff"}}}},
            "typography":{{"captionMed":{{"fontFamily":"Spoqa","fontWeight":500,"fontSize":"14px","lineHeight":1.5,"letterSpacing":"-0.01em"}},
            "editorCaptionMed":{{"fontFamily":"{family}","fontWeight":500,"fontSize":"14px","lineHeight":"21px","letterSpacing":"-0.01em"}}}}}}}}"##
    ))
    .unwrap()
}

fn toolbar(code: &str, theme: &crate::theme::ProjectTheme, line: Option<usize>) -> TokenComparison {
    let scope = TokenScope {
        line,
        conditions: [("open".to_owned(), false)].into(),
        theme: Some(theme),
        ..Default::default()
    };
    compare_tokens(ALIGN, &TokenScope::default(), code, &scope)
}

#[test]
fn another_name_for_the_same_value_is_not_a_difference() {
    let theme = theme("Spoqa, sans-serif");
    let found = toolbar(TOOLBAR, &theme, Some(4));
    assert!(found.differences.is_empty() && found.unverified.is_empty(), "{found:?}");
    // Any line of the opening tag names the same button.
    assert!(toolbar(TOOLBAR, &theme, Some(7)).differences.is_empty());

    let wrong = TOOLBAR
        .replace("open ? '$editorText' : '$editorTextSub'", "'$editorText'")
        .replace("/editor-tools/triangle.svg", "/editor-header/caretsm.svg");
    let found = toolbar(&wrong, &theme, Some(4));
    assert_eq!(kinds(&found), [TokenKind::Icon, TokenKind::Color], "{found:?}");
    assert_eq!(found.differences[1].design.as_deref(), Some("$textSub"));
    assert_eq!(found.differences[1].implementation.as_deref(), Some("$editorText"));
}

#[test]
fn names_that_agree_in_one_mode_only_stay_different() {
    let source = r##"{"theme":{"colors":{"light":{"textSub":"#555","editorTextSub":"#555555"},"dark":{"textSub":"#AAA","editorTextSub":"#BBB"}}}}"##;
    let theme = crate::theme::parse_project_theme(source).unwrap();
    let found = toolbar(TOOLBAR, &theme, Some(4));
    assert!(found.differences.iter().any(|item| item.design.as_deref() == Some("$textSub")));
}

#[test]
fn a_font_family_from_a_css_variable_is_unverified() {
    let found = toolbar(TOOLBAR, &theme("var(--editor-font), sans-serif"), Some(4));
    assert!(found.differences.is_empty(), "{found:?}");
    assert_eq!(found.unverified.len(), 1);
    assert_eq!(found.unverified[0].kind, Some(TokenKind::Typography));
    let other = toolbar(TOOLBAR, &theme("Inter"), Some(4));
    assert_eq!(kinds(&other), [TokenKind::Typography]);
}

#[test]
fn a_whole_file_reports_only_what_the_node_is_missing() {
    let theme = theme("Spoqa");
    let right = toolbar(TOOLBAR, &theme, None);
    assert!(right.differences.is_empty());
    // Another element could own the right value, so this is not a match.
    assert!(right.unverified[0].reason.contains("set line or component"));
    let wrong = TOOLBAR.replace("/editor-tools/triangle.svg", "/caretsm.svg");
    let found = toolbar(&wrong, &theme, None);
    assert_eq!(kinds(&found), [TokenKind::Icon]);
    // Two leftover icons: naming one of them would be a guess.
    assert_eq!(found.differences[0].implementation, None);
}

#[test]
fn an_export_without_values_or_a_line_without_an_element_is_unverified() {
    let empty = compare_tokens("export const A = () => <Align />;", &TokenScope::default(), TOOLBAR, &TokenScope::default());
    assert_eq!((empty.compared, empty.differences.len(), empty.unverified.len()), (0, 0, 1));
    assert_eq!(toolbar(TOOLBAR, &theme("Spoqa"), Some(99)).unverified.len(), 1);
}
