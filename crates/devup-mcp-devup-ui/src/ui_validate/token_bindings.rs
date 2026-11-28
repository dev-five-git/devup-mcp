//! `token-binding-mismatch`: a `$token` in the code that is not the token of
//! the Figma variable the attribute was generated from.
//!
//! `unknown-token` proves a token exists; it cannot prove it is the right
//! one. A theme in which `gold200`, `line200` and `red200` all exist accepts
//! every one of them on a card border that Figma binds to `line/200`, and a
//! script or a person who swaps one for another — the failure that turned a
//! grey border yellow — passes every other check. The export's source map
//! knows, for each element and attribute, which variable the node bound and
//! which token that variable was written as; this check holds the code to it.
use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use super::{Severity, Violation};
use crate::provenance::attributes::generated_attributes;

pub const RULE: &str = "token-binding-mismatch";

/// One source-map fact: the element and attribute an export generated from
/// a Figma node whose `property` was bound to `variable_id`.
#[derive(Debug, Clone, Default)]
pub struct TokenBinding {
    pub element_index: usize,
    pub node_id: Option<String>,
    pub property: Option<String>,
    /// The generated attribute as the export wrote it, e.g. `bg="$line200"`.
    pub generated_property: String,
    pub variable_id: String,
}

/// The `$token`s named in an attribute value.
fn tokens_in(text: &str) -> BTreeSet<String> {
    text.split('$')
        .skip(1)
        .map(|tail| {
            tail.chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
                .collect::<String>()
        })
        .filter(|token| !token.is_empty())
        .collect()
}

fn attribute_name(generated: &str) -> Option<&str> {
    let name = generated.split('=').next()?.trim();
    (!name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ':')))
        .then_some(name)
}

/// Every attribute in `tsx` whose `$token` differs from the token the export
/// wrote there for the variable the Figma node binds. An attribute the code
/// no longer has, or one that carries no token, is not judged: the first is
/// a restructured element, the second a `hardcoded-*` finding.
pub fn token_binding_findings(tsx: &str, bindings: &[TokenBinding]) -> Vec<Violation> {
    // (element, attribute) -> expected tokens, with the evidence for each.
    let mut expected = BTreeMap::<(usize, String), Vec<(&TokenBinding, BTreeSet<String>)>>::new();
    for binding in bindings {
        let Some(name) = attribute_name(&binding.generated_property) else {
            continue;
        };
        let tokens = tokens_in(&binding.generated_property);
        if tokens.is_empty() {
            continue;
        }
        expected
            .entry((binding.element_index, name.to_owned()))
            .or_default()
            .push((binding, tokens));
    }
    if expected.is_empty() {
        return Vec::new();
    }
    let mut findings = Vec::new();
    for attribute in generated_attributes(tsx) {
        let Some(bound) = expected.get(&(attribute.element, attribute.name.clone())) else {
            continue;
        };
        let value = attribute
            .source
            .split_once('=')
            .map_or("", |(_, value)| value);
        let written = tokens_in(value);
        if written.is_empty() {
            continue;
        }
        let allowed = bound
            .iter()
            .flat_map(|(_, tokens)| tokens.iter().cloned())
            .collect::<BTreeSet<_>>();
        let wrong = written.difference(&allowed).cloned().collect::<Vec<_>>();
        if wrong.is_empty() {
            continue;
        }
        let mut context = serde_json::Map::new();
        context.insert("elementIndex".into(), json!(attribute.element));
        context.insert("attribute".into(), json!(attribute.name));
        context.insert("tag".into(), json!(attribute.tag));
        context.insert("writtenTokens".into(), json!(written));
        context.insert("expectedTokens".into(), json!(allowed));
        context.insert(
            "figmaBindings".into(),
            json!(
                bound
                    .iter()
                    .map(|(binding, tokens)| json!({
                        "nodeId": binding.node_id,
                        "property": binding.property,
                        "variableId": binding.variable_id,
                        "tokens": tokens,
                    }))
                    .collect::<Vec<_>>()
            ),
        );
        findings.push(Violation {
            rule: RULE,
            severity: Severity::Error,
            byte_range: [attribute.start, attribute.end],
            context,
            message: format!(
                "`{}` uses ${} but the Figma node binds {} here, which the export wrote as ${}.",
                attribute.name,
                wrong.join(", $"),
                bound
                    .iter()
                    .map(|(binding, _)| binding.variable_id.as_str())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect::<Vec<_>>()
                    .join(", "),
                allowed.iter().cloned().collect::<Vec<_>>().join(", $"),
            ),
            suggestion: Some(format!(
                "Use ${} as exported, or bind a different variable in Figma and export again.",
                allowed.iter().cloned().collect::<Vec<_>>().join(", $")
            )),
        });
    }
    findings
}

#[cfg(test)]
mod token_binding_tests {
    use super::*;

    fn binding(element: usize, generated: &str, variable: &str) -> TokenBinding {
        TokenBinding {
            element_index: element,
            node_id: Some(format!("1:{element}")),
            property: Some("strokes".into()),
            generated_property: generated.into(),
            variable_id: variable.into(),
        }
    }

    const TSX: &str = r#"export function Card() {
  return (
    <Box border="1px solid $line200">
      <Box bg="$green700" />
      <Box bg="$ink700" />
    </Box>
  );
}"#;

    #[test]
    fn a_swapped_token_is_an_error_naming_the_binding() {
        let findings = token_binding_findings(
            &TSX.replace("$line200", "$gold200"),
            &[
                binding(0, r#"border="1px solid $line200""#, "VariableID:15:22"),
                binding(1, r#"bg="$green700""#, "VariableID:15:30"),
                binding(2, r#"bg="$ink700""#, "VariableID:15:31"),
            ],
        );
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].severity, Severity::Error);
        assert_eq!(findings[0].context["elementIndex"], 0);
        assert_eq!(findings[0].context["writtenTokens"], json!(["gold200"]));
        assert_eq!(findings[0].context["expectedTokens"], json!(["line200"]));
        assert_eq!(
            findings[0].context["figmaBindings"][0]["variableId"],
            "VariableID:15:22"
        );
    }

    #[test]
    fn the_exported_tokens_and_unmapped_attributes_pass() {
        let bindings = [
            binding(0, r#"border="1px solid $line200""#, "VariableID:15:22"),
            binding(1, r#"bg="$green700""#, "VariableID:15:30"),
        ];
        assert!(token_binding_findings(TSX, &bindings).is_empty());
        // Element 2 has no binding in the map: not judged.
        assert!(token_binding_findings(&TSX.replace("$ink700", "$red200"), &bindings).is_empty());
        // A hardcoded value is another rule's finding.
        assert!(token_binding_findings(&TSX.replace("$green700", "#00ff00"), &bindings).is_empty());
    }

    #[test]
    fn a_child_binding_swapped_into_its_parent_is_caught() {
        // The button binds green/700; its label child binds ink/700. Code
        // that gives the button the child's colour is wrong.
        let findings = token_binding_findings(
            &TSX.replace(r#"<Box bg="$green700" />"#, r#"<Box bg="$ink700" />"#),
            &[
                binding(1, r#"bg="$green700""#, "VariableID:15:30"),
                binding(2, r#"bg="$ink700""#, "VariableID:15:31"),
            ],
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].context["elementIndex"], 1);
    }
}
