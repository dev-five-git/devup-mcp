//! Request-shaped motion rules: each failing shape, and the correct form
//! that must stay silent.
use super::super::{findings, reduced_motion_finding};

const RISE: &str = "const rise = keyframes({ from: { opacity: 0, transform: 'translateY(16px)' }, to: { opacity: 1, transform: 'translateY(0)' } });";

fn rules(body: &str) -> Vec<&'static str> {
    findings(&format!("{RISE}\n{body}")).into_iter().map(|finding| finding.rule).filter(|rule| *rule != "entrance-uses-motion-library").collect()
}

#[test]
fn a_sequential_group_starts_each_item_after_the_previous_one_finished() {
    for body in [
        // Each card waits 60ms while it animates for 400ms: they overlap.
        r#"const C = () => <Box data-reveal="timed" data-reveal-sequence="sequential">{cards.map((card, i) => <Box key={card.id} style={{ '--reveal-index': i }} selectors={{ '[data-reveal-state="in"] &': { animationName: rise, animationDuration: '400ms', animationFillMode: 'both', animationDelay: 'calc(var(--reveal-index) * 60ms)' } }} />)}</Box>"#,
        // The group component form.
        r#"const C = () => <RevealGroup sequence="sequential">{cards.map((card, i) => <Box key={card.id} animation={`${rise} 400ms ease-out both`} animationDelay={`calc(${i} * 100ms)`} />)}</RevealGroup>"#,
        // A selector keyed on the marker.
        r#"const item = css({ selectors: { '[data-reveal-sequence="sequential"][data-reveal-state="in"] &': { animationName: rise, animationDuration: '0.4s', animationDelay: 'calc(var(--i) * 0.2s)' } } })"#,
        // A motion library: delay per index shorter than the duration.
        r#"const C = () => <ol data-reveal-sequence="sequential">{steps.map((step, i) => <motion.li key={step.id} animate={{ y: 0 }} transition={{ delay: i * 0.1, duration: 0.4 }} />)}</ol>"#,
    ] {
        assert_eq!(rules(body), ["sequence-overlaps"], "{body}");
    }
    for body in [
        // A step as long as the item: the next starts when this one ends,
        // and the short-stagger bound does not apply inside the group.
        r#"const C = () => <Box data-reveal="timed" data-reveal-sequence="sequential">{cards.map((card, i) => <Box key={card.id} selectors={{ '[data-reveal-state="in"] &': { animationName: rise, animationDuration: '400ms', animationFillMode: 'both', animationDelay: 'calc(var(--reveal-index) * 400ms)' } }} />)}</Box>"#,
        r#"const C = () => <ol data-reveal-sequence="sequential">{steps.map((step, i) => <motion.li key={step.id} animate={{ y: 0 }} transition={{ delay: i * 0.5, duration: 0.4 }} />)}</ol>"#,
        // Not marked sequential: an overlapping short stagger is the default.
        r#"const C = () => <Box data-reveal="timed">{cards.map((card, i) => <Box key={card.id} selectors={{ '[data-reveal-state="in"] &': { animationName: rise, animationDuration: '400ms', animationDelay: 'calc(var(--reveal-index) * 60ms)' } }} />)}</Box>"#,
        // Duration not readable here: unknown, not reported.
        r#"const C = () => <Box data-reveal-sequence="sequential">{cards.map((card, i) => <Box key={card.id} animationName={rise} animationDuration={duration} animationDelay="calc(var(--i) * 60ms)" />)}</Box>"#,
    ] {
        assert_eq!(rules(body), Vec::<&str>::new(), "{body}");
    }
    // Outside a sequential group a long step is still too long.
    let unmarked = r#"const C = () => <Box>{cards.map((card, i) => <Box key={card.id} animationName={rise} animationDuration="400ms" animationDelay="calc(var(--i) * 400ms)" />)}</Box>"#;
    assert_eq!(rules(unmarked), ["stagger-too-long"]);
}

#[test]
fn a_sequential_group_does_not_animate_as_one_container() {
    for body in [
        r#"const C = () => <Box data-reveal-sequence="sequential" animationName={rise} animationDuration="400ms"><Card /><Card /></Box>"#,
        r#"const C = () => <motion.ol data-reveal-sequence="sequential" initial={{ y: 16 }} whileInView={{ y: 0 }} viewport={{ once: true }}><li /></motion.ol>"#,
    ] {
        assert!(rules(body).contains(&"sequence-animates-container"), "{body}");
    }
    let still = r#"const C = () => <Box data-reveal-sequence="sequential"><Card /></Box>"#;
    assert_eq!(rules(still), Vec::<&str>::new());
}

#[test]
fn a_collapsed_panel_leaves_no_focus_and_opens_to_its_content_height() {
    for body in [
        r#"const C = () => <Box overflow="hidden" h={open ? 'auto' : 0} transition="height .3s"><a href="/terms">Terms</a></Box>"#,
        r#"const C = () => <Box display="grid" gridTemplateRows={open ? '1fr' : '0fr'} transition="grid-template-rows .3s"><Box overflow="hidden"><Button>Apply</Button></Box></Box>"#,
    ] {
        assert_eq!(rules(body), ["disclosure-collapsed-focusable"], "{body}");
    }
    let fixed = r#"const C = () => <Box overflow="hidden" maxH={open ? '1000px' : 0} inert={!open}><p>Answer</p></Box>"#;
    assert_eq!(rules(fixed), ["disclosure-fixed-max-height"]);
    for body in [
        // inert on the panel or on its only child.
        r#"const C = () => <Box display="grid" gridTemplateRows={open ? '1fr' : '0fr'} transition="grid-template-rows .3s"><Box overflow="hidden" inert={!open}><input name="q" /></Box></Box>"#,
        r#"const C = () => <Box overflow="hidden" h={open ? 'auto' : 0} visibility={open ? 'visible' : 'hidden'}><a href="/terms">Terms</a></Box>"#,
        // Nothing focusable inside.
        r#"const C = () => <Box overflow="hidden" h={open ? 'auto' : 0}><p>Answer</p></Box>"#,
        // Not a collapse.
        r#"const C = () => <Box h={wide ? 400 : 200}><a href="/x">X</a></Box>"#,
    ] {
        assert_eq!(rules(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn a_panel_that_holds_a_form_stays_mounted_while_closed() {
    let found = findings(r#"const C = () => <Box>{isOpen && <Box><input name="email" /><Select /></Box>}</Box>"#);
    assert_eq!(
        found.iter().map(|finding| (finding.rule, finding.severity)).collect::<Vec<_>>(),
        [("disclosure-unmounts-form", crate::ui_validate::Severity::Info)]
    );
    for source in [
        // No field: a reset loses nothing.
        r#"const C = () => <Box>{open && <Box><p>Answer</p></Box>}</Box>"#,
        // A dialog is a separate surface with its own lifecycle.
        r#"const C = () => <Box>{open && <Dialog><input name="email" /></Dialog>}</Box>"#,
        // Not a disclosure state.
        r#"const C = () => <Box>{user && <Box><input name="email" /></Box>}</Box>"#,
    ] {
        assert!(findings(source).is_empty(), "{source}");
    }
}

#[test]
fn a_repeating_emphasis_needs_reduced_motion_handling_too() {
    let pulse = "const pulse = keyframes({ '50%': { transform: 'scale(1.06)' } });";
    for source in [
        format!("{pulse}\nconst C = () => <Box animationName={{pulse}} animationDuration=\"1.2s\" animationIterationCount=\"infinite\" />"),
        format!("{pulse}\nconst C = () => <Box animation={{`${{pulse}} 1.2s ease-in-out infinite`}} />"),
        "const C = () => <motion.span animate={{ scale: [1, 1.06, 1] }} transition={{ repeat: Infinity, duration: 1.2 }} />".to_owned(),
    ] {
        let finding = reduced_motion_finding(&source).unwrap_or_else(|| panic!("{source}"));
        assert_eq!(finding.rule, "motion-without-reduced-motion");
        assert!(finding.message.contains("repeating emphasis"), "{source}");
    }
    let handled = format!("{pulse}\nconst C = () => <Box animationName={{pulse}} animationIterationCount=\"infinite\" _motionReduce={{{{ animation: 'none' }}}} />");
    assert!(reduced_motion_finding(&handled).is_none());
}
