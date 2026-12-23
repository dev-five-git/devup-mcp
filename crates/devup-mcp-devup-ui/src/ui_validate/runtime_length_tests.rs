use super::runtime_length::{Installed, describe, findings};
use super::{Severity, validate_devup_ui_tsx};

const PROBE: &str = r#"import { Box } from "@devup-ui/react";
export function Probe({ minWidth, width }: { minWidth?: number | string; width?: string }) {
  return <Box minW={minWidth ?? width} pos="fixed" />;
}"#;

/// Severities found for one attribute, in a component taking typed props.
fn found(attribute: &str) -> Vec<Severity> {
    let source = format!(
        r#"import {{ Box }} from "@devup-ui/react";
import {{ size, gapOf }} from "./tokens";
type Size = number | string;
interface Base {{ inherited?: number }}
interface Props extends Base {{ v?: number | string; n: number; s?: string; alias: Size; nested: {{ w: number }}; css: React.CSSProperties["width"]; any: any }}
const FIXED = 60;
const BOX = {{ w: 60, h: "10px" }} as const;
const px = (value: number) => `${{value}}px`;
export function Probe({{ v, n, s, alias, inherited, css, any, ...rest }}: Props) {{
  const doubled = n * 2;
  const label = n + "px";
  const [open, setOpen] = useState(0);
  const [text, setText] = useState("10px");
  const [spot, setSpot] = useState<{{ x: number; y?: string }} | null>(null);
  return <Box {attribute} />;
}}"#
    );
    let report = findings(&source);
    report.iter().map(|finding| finding.severity).collect()
}

#[test]
fn the_reported_example_is_one_warning() {
    let report = validate_devup_ui_tsx(PROBE, None, false);
    let rows = report
        .violations
        .iter()
        .filter(|finding| finding.rule == "runtime-length-number")
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].severity, Severity::Warning);
    assert!(rows[0].message.contains("units of 4px"), "{}", rows[0].message);
    assert!(rows[0].suggestion.as_deref().unwrap().contains("`${value}px`"));
    assert_eq!(rows[0].context["line"], 3);
}

#[test]
fn values_that_can_be_numbers_warn() {
    for attribute in [
        "w={v}",
        "h={n}",
        "p={alias}",
        "gap={inherited}",
        "top={css}",
        "w={doubled}",
        "w={open}",
        "w={-n}",
        "w={v || s}",
        "w={[s, n]}",
        "w={Math.max(n, 3)}",
        "w={v as number}",
        "_hover={{ w: n }}",
        "w={typeof v === 'number' ? v : s}",
        "w={{ a: '10px', b: n }[s]}",
        "w={spot?.x}",
    ] {
        assert_eq!(found(attribute), [Severity::Warning], "{attribute}");
    }
}

#[test]
fn values_with_a_unit_or_a_string_type_pass() {
    for attribute in [
        "minW={typeof v === 'number' ? `${v}px` : v}",
        "minW={typeof v !== 'number' ? v : `${v}px`}",
        "minW={typeof v === 'string' ? v : `${v}px`}",
        "minW={typeof v === 'string' ? v : undefined}",
        r#"minW="240px""#,
        "minW={s}",
        "minW={s ?? '10px'}",
        "minW={label}",
        "minW={text}",
        "minW={px(n)}",
        "minW={String(n)}",
        "minW={n.toFixed(1) + 'px'}",
        "minW={any as string}",
        // Literals and constants are converted where the author sees them.
        "w={60}",
        "w={FIXED}",
        "w={BOX.w}",
        "h={BOX.h}",
        "w={s ? 60 : '100%'}",
        "w={[60, null, 80]}",
        // One of the values written there, whichever the key picks.
        "w={{ sm: '32px', md: ['36px', null, '40px'], lg: 12 }[s]}",
        "w={(s ? ['10px', null, '20px'] : label) ?? { a: 'none' }[s]}",
        "w={BOX[s]}",
        "w={spot?.y}",
    ] {
        assert!(found(attribute).is_empty(), "{attribute}: {:?}", found(attribute));
    }
}

#[test]
fn props_that_are_not_lengths_keep_their_numbers() {
    for prop in ["zIndex", "opacity", "flex", "lineHeight", "order", "strokeWidth", "tabSize", "fontWeight", "color"] {
        let attribute = format!("{prop}={{n}}");
        assert!(found(&attribute).is_empty(), "{attribute}");
    }
}

#[test]
fn a_type_written_elsewhere_is_an_info() {
    for attribute in ["w={size}", "gap={gapOf(1)}", "w={any}", "w={size.lg}", "w={rest.other}"] {
        assert_eq!(found(attribute), [Severity::Info], "{attribute}");
    }
    // A string test settles even a value of unknown type.
    assert!(found("w={typeof size === 'number' ? `${size}px` : size}").is_empty());
}

#[test]
fn only_devup_ui_elements_are_judged() {
    let other = PROBE.replace("@devup-ui/react", "@/components");
    assert!(findings(&other).is_empty());
    let stack = PROBE.replace("Box", "VStack");
    assert_eq!(findings(&stack).len(), 1);
}

#[test]
fn a_reassigned_parameter_is_not_called_a_number() {
    let source = r#"export function A({}: {}) { return null; }
export function B(w: number | string) { if (typeof w === "number") w = `${w}px`; return <Box w={w} />; }"#;
    let found = findings(source);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severity, Severity::Info);
}

#[test]
fn the_message_follows_the_installed_version() {
    let told = |version: &str, scales: bool| {
        let mut finding = findings(PROBE).remove(0);
        let installed = Installed {
            version: version.into(),
            scales,
        };
        describe(&mut finding, Some(&installed));
        assert_eq!(finding.context["devupUiVersion"], version);
        finding.message
    };
    assert!(told("1.1.2", true).contains("@devup-ui/react 1.1.2 reads a runtime number as units of 4px"));
    let old = told("1.0.44", false);
    assert!(old.contains("1.0.44 writes a runtime number without a unit") && old.contains("1.1.1"));
}
