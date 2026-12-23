use super::cursor::{findings, has_global_button_cursor};
use super::{Severity, validate_devup_ui_tsx};

fn count(body: &str) -> usize {
    findings(&format!(
        "import {{ Box, Flex, css }} from '@devup-ui/react';\nexport function A() {{ return <>{body}</>; }}"
    ))
    .len()
}

#[test]
fn a_button_without_a_cursor_is_one_warning() {
    let source = r#"import { Box } from "@devup-ui/react";
export function Open({ onOpen }) { return <Box as="button" onClick={onOpen}>Open</Box>; }"#;
    let found = findings(source);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].rule, "missing-cursor");
    assert_eq!(found[0].severity, Severity::Warning);
    assert!(found[0].suggestion.as_deref().unwrap().contains("not-allowed"));
    let report = validate_devup_ui_tsx(source, None, false);
    assert_eq!(
        report
            .violations
            .iter()
            .filter(|finding| finding.rule == "missing-cursor")
            .count(),
        1
    );
    assert!(!validate_devup_ui_tsx(source, None, true).ok);
}

#[test]
fn a_cursor_set_directly_or_through_css_passes() {
    for body in [
        r#"<Box as="button" cursor="pointer" onClick={open} />"#,
        r#"<Box as="button" className={css({ cursor: 'pointer' })} onClick={open} />"#,
        r#"<Box as="button" cursor={busy ? 'not-allowed' : 'pointer'} />"#,
        r#"<Box as="button" _hover={{ cursor: 'pointer' }} />"#,
        r#"<Box as="button" className={busy ? css({ cursor: 'wait' }) : css({ cursor: 'pointer' })} />"#,
        r#"<Box as="button" {...{ cursor: 'pointer' }} />"#,
    ] {
        assert_eq!(count(body), 0, "{body}");
    }
    assert!(
        findings(
            "import { Box, css } from '@devup-ui/react';\nconst button = css({ cursor: 'pointer' });\nexport function A() { return <Box as=\"button\" className={button} />; }"
        )
        .is_empty()
    );
}

#[test]
fn styles_that_leave_the_resting_cursor_alone_do_not_count() {
    for body in [
        r#"<Box as="button" className={css({ color: '$text' })} />"#,
        r#"<Box as="button" disabled={busy} _disabled={{ cursor: 'not-allowed' }} />"#,
        r#"<Flex onClick={open}>Row</Flex>"#,
        r#"<Box as="button" aria-controls={open ? id : undefined} />"#,
    ] {
        assert_eq!(count(body), 1, "{body}");
    }
}

#[test]
fn what_decides_its_own_cursor_or_cannot_be_read_is_not_reported() {
    for body in [
        r#"<Button onClick={open}>Shared</Button>"#,
        r#"<Box as={IconButton} onClick={open} />"#,
        r#"<Box as="a" href="/x" onClick={track} />"#,
        r#"<Box as="input" onClick={open} />"#,
        r#"<Box as="button" {...rest} />"#,
        r#"<Box as="button" className={styles.button} />"#,
        r#"<Box as="button" className="shared-button" />"#,
        r#"<Box onClick={(event) => event.stopPropagation()}>Panel</Box>"#,
        r#"<Box onClick={(e) => { e.stopPropagation(); }}>Panel</Box>"#,
        r#"<Box cursor="pointer"><Flex onClick={open}>Inherits</Flex></Box>"#,
        r#"<Box>Plain</Box>"#,
        r#"<Box as="dialog" onClick={closeOutside}>Dialog</Box>"#,
        r#"<Box aria-hidden onClick={close} pos="fixed" />"#,
        // resetCss() gives this one the hand cursor.
        r#"<Box as="button" aria-controls={id} />"#,
    ] {
        assert_eq!(count(body), 0, "{body}");
    }
    // A button does not inherit: the browser gives it its own arrow.
    assert_eq!(count(r#"<Box cursor="pointer"><Box as="button">X</Box></Box>"#), 1);
}

#[test]
fn every_devup_ui_primitive_is_judged_and_a_shared_component_is_not() {
    let page = |from: &str| {
        findings(&format!(
            "import {{ Button, VStack }} from '{from}';\nexport function A() {{ return <><Button>X</Button><VStack onClick={{open}}>Y</VStack></>; }}"
        ))
        .len()
    };
    assert_eq!(page("@devup-ui/react"), 2);
    assert_eq!(page("@/components/common"), 0);
}

#[test]
fn a_global_button_rule_answers_for_buttons_only() {
    let global = "globalCss({ 'button:not(:disabled), a': { cursor: 'pointer' } });";
    assert!(has_global_button_cursor(global));
    assert!(!has_global_button_cursor(
        "globalCss({ 'button:disabled': { cursor: 'not-allowed' } });"
    ));
    assert!(!has_global_button_cursor("globalCss({ button: { color: 'red' } });"));
    let source = format!(
        "{global}\nexport function A() {{ return <><Box as=\"button\">X</Box><Box onClick={{open}}>Y</Box></>; }}"
    );
    assert_eq!(findings(&source).len(), 1);
}
