
use crate::script_text::{KeyText, ScriptText};
use std::borrow::Cow;
use std::collections::BTreeSet;
#[path = "blur_layers.rs"]
mod blur_layers;
#[path = "site.rs"]
pub mod site;
#[path = "wiring.rs"]
pub mod wiring;
#[path = "token_bindings.rs"]
pub mod token_bindings;
#[path = "visual_behavior.rs"]
pub mod visual_behavior;
#[path = "cursor.rs"]
pub mod cursor;
#[path = "design_tokens.rs"]
pub mod design_tokens;
#[path = "runtime_length.rs"]
pub mod runtime_length;
#[path = "delivery_quality.rs"]
mod delivery_quality;
#[path = "static_consts.rs"]
mod static_consts;
#[path = "motion_quality.rs"]
pub mod motion_quality;
#[cfg(test)]
#[path = "cursor_tests.rs"]
mod cursor_tests;
#[cfg(test)]
#[path = "design_tokens_tests.rs"]
mod design_tokens_tests;
#[cfg(test)]
#[path = "runtime_length_tests.rs"]
mod runtime_length_tests;
#[cfg(test)]
#[path = "static_consts_tests.rs"]
mod static_consts_tests;
#[cfg(test)]
#[path = "visual_behavior_tests.rs"]
mod visual_behavior_tests;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, BinaryOperator, CallExpression, Expression, JSXAttribute, JSXAttributeItem,
    JSXAttributeName, JSXAttributeValue, JSXElementName, JSXOpeningElement, ObjectExpression,
    ObjectPropertyKind, PropertyKey, UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use serde::Serialize;

use crate::style_props::{
    DEVUP_PRIMITIVE_ELEMENTS, is_color_like_prop, is_known_non_style_prop, is_known_style_prop,
    is_length_like_prop,
};
use crate::theme::{ProjectTheme, TokenCategory, closest_tokens};

/// Devup-ui `css`/`globalCss`/`keyframes` utility call names whose object
/// argument must be statically analyzable (devup-ui's own
/// `css-utils-literal-only` ESLint rule constraint).
const LITERAL_ONLY_CALLS: &[&str] = &["css", "globalCss", "keyframes"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Violation {
    pub rule: &'static str,
    pub severity: Severity,
    pub byte_range: [usize; 2],
    #[serde(flatten)]
    pub context: serde_json::Map<String, serde_json::Value>,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

/// The result of one validation, and what each field does and does not
/// claim. The MCP tool publishes these four under the same names
/// (`ok`, `violations`, `checkedTokens`, `availableTokenCount`), and a
/// caller who reads them as anything other than the below will draw the
/// wrong conclusion — `ok: true` beside a non-empty `violations` is
/// correct output, not a contradiction.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiValidation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_action: Option<serde_json::Value>,
    /// Whether this TSX may be used as it stands.
    ///
    /// `false` when any violation is [`Severity::Error`] — a syntax
    /// failure, a `$token` the theme does not define, a prop the
    /// primitive does not take, or a runtime value where devup-ui
    /// extracts at build time. Each of those breaks the build or the
    /// screen.
    ///
    /// `true` is therefore compatible with a non-empty `violations`:
    /// warnings are values that would be better written as a token, and
    /// code that ignores every one of them still compiles and renders.
    /// Pass `strict` to fail on warnings too. Info alone never fails `ok`.
    pub ok: bool,
    /// Every finding, in source order per rule. `severity` is what
    /// decides `ok`; the count alone does not.
    pub violations: Vec<Violation>,
    /// One note per empty token category encountered by the hardcoded rules.
    /// An unavailable theme is handled by the caller's guardrail instead.
    pub theme_notes: Vec<String>,
    /// How many `$token` references this TSX makes — i.e. how many string
    /// attribute values began with `$` and were looked up. It counts the
    /// *code's* references, not the theme's tokens, and it counts them
    /// whether or not a theme was available to check them against: with
    /// no theme, `checked_tokens` is still the number of references while
    /// `unknown-token` is skipped entirely (a skipped check must not read
    /// as a passed one).
    pub checked_tokens: usize,
    /// How many distinct tokens the project's `devup.json` defines across
    /// all four axes, merged by name — the size of the vocabulary the
    /// TSX had to choose from. `0` when no theme was available.
    ///
    /// Not comparable with `checked_tokens`: one counts references in the
    /// code, the other definitions in the theme.
    pub available_token_count: usize,
}

/// Validates `tsx` against `theme` (a project's real `devup.json`, or
/// `None` if unavailable — in which case `unknown-token` is skipped rather
/// than guessed at; callers should surface `theme` unavailability to the
/// user separately, since silently skipping token checks is different from
/// confirming a token exists). `strict` additionally fails `ok` on
/// `warning`-severity violations.
pub fn validate_devup_ui_tsx(
    tsx: &str,
    theme: Option<&ProjectTheme>,
    strict: bool,
) -> UiValidation {
    validate_source(tsx, theme, strict, SourceType::tsx())
}

fn validate_source(
    tsx: &str,
    theme: Option<&ProjectTheme>,
    strict: bool,
    source_type: SourceType,
) -> UiValidation {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, tsx, source_type).parse();

    let mut violations = Vec::new();
    for diagnostic in &parsed.diagnostics {
        let (start, end) = diagnostic
            .labels
            .first()
            .map(|label| {
                let start = (label.offset() as usize).min(tsx.len());
                let end = start.saturating_add(label.len() as usize).min(tsx.len());
                (start, end)
            })
            .unwrap_or((0, 0));
        violations.push(Violation {
            rule: "invalid-syntax",
            severity: Severity::Error,
            context: Default::default(),
            byte_range: [start, end],
            message: format!("TSX failed TypeScript+JSX syntax validation: {diagnostic}"),
            suggestion: None,
        });
    }

    let available_token_count = theme.map(ProjectTheme::token_count).unwrap_or(0);
    let mut visitor = TsxVisitor {
        fixable: 0,
        theme,
        checked_tokens: 0,
        violations: Vec::new(),
        element_stack: Vec::new(),
        render_element_stack: Vec::new(),
        static_consts: static_consts::static_const_names(&parsed.program),
    };
    visitor.visit_program(&parsed.program);
    violations.extend(visitor.violations);
    violations.extend(wiring::findings(tsx));
    violations.extend(visual_behavior::findings(tsx));
    violations.extend(cursor::findings(tsx));
    violations.extend(runtime_length::findings(tsx));
    violations.extend(delivery_quality::findings(tsx));
    violations.extend(motion_quality::findings(tsx));
    let checked_tokens = visitor.checked_tokens;
    let attributes = crate::provenance::attributes::generated_attributes(tsx);
    violations.extend(blur_layers::check(tsx, &attributes));
    for risk in crate::ui_layout::layout_risks(tsx, None)["risks"].as_array().into_iter().flatten() {
        let rule = match risk["rule"].as_str() {
            Some("narrow-fixed-columns") => "narrow-fixed-columns",
            Some("column-reading-order") => "column-reading-order",
            Some("navigation-fit") => "navigation-fit",
            _ => continue,
        };
        let start = risk["byteStart"].as_u64().and_then(|value| usize::try_from(value).ok()).unwrap_or(0);
        violations.push(Violation { rule, severity: Severity::Warning, byte_range: [start, start],
            context: risk.as_object().cloned().unwrap_or_default(),
            message: risk["message"].as_str().unwrap_or_default().to_owned(),
            suggestion: Some("Use reading-order DOM and explicit narrow layout props, then run the runtime audit at every required width.".into()) });
    }

    let elements = crate::provenance::attributes::opening_elements(tsx);
    for violation in &mut violations {
        let [start, end] = violation.byte_range;
        if let Some(attribute) = attributes
            .iter()
            .find(|attribute| attribute.start <= start && end <= attribute.end)
        {
            violation
                .context
                .insert("elementIndex".into(), serde_json::json!(attribute.element));
            violation
                .context
                .insert("element".into(), serde_json::json!(attribute.tag));
            violation
                .context
                .insert("attribute".into(), serde_json::json!(attribute.name));
        } else if let Some(element) = elements
            .iter()
            .filter(|element| element.start <= start && end <= element.end)
            .min_by_key(|element| element.end - element.start)
        {
            violation
                .context
                .insert("elementIndex".into(), serde_json::json!(element.ordinal));
        }
        let prefix = tsx.get(..start).unwrap_or("");
        violation.context.insert(
            "line".into(),
            serde_json::json!(prefix.bytes().filter(|b| *b == b'\n').count() + 1),
        );
        violation.context.insert(
            "column".into(),
            serde_json::json!(prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1),
        );
        violation.context.insert(
            "positionEncoding".into(),
            serde_json::json!("1-based Unicode scalar columns; byteRange uses UTF-8 bytes"),
        );
        violation.context.insert(
            "snippet".into(),
            serde_json::json!(
                tsx.get(start..end)
                    .unwrap_or("")
                    .chars()
                    .take(120)
                    .collect::<String>()
            ),
        );
    }

    let ok = violations.iter().all(|violation| {
        violation.severity != Severity::Error
            && !(strict && violation.severity == Severity::Warning)
    });
    let theme_notes = theme
        .map(|theme| {
            [
                ("hardcoded-color", "color", &theme.colors),
                ("hardcoded-length", "length", &theme.length),
            ]
            .into_iter()
            .filter(|(rule, _, modes)| {
                modes.values().all(|tokens| tokens.is_empty())
                    && violations.iter().any(|finding| finding.rule == *rule)
            })
            .map(|(_, kind, _)| format!("The theme defines no {kind} tokens."))
            .collect()
        })
        .unwrap_or_default();

    UiValidation {
        next_action: lint_fix_action(visitor.fixable),
        ok,
        violations,
        theme_notes,
        checked_tokens,
        available_token_count,
    }
}

struct TsxVisitor<'t> {
    fixable: usize,
    theme: Option<&'t ProjectTheme>,
    checked_tokens: usize,
    violations: Vec<Violation>,
    element_stack: Vec<Option<String>>,
    render_element_stack: Vec<Option<String>>,
    /// Module-level `const`s of this file that hold a build-time value.
    static_consts: BTreeSet<String>,
}

impl<'t> TsxVisitor<'t> {
    fn current_is_primitive(&self) -> bool {
        self.element_stack
            .last()
            .and_then(|name| name.as_deref())
            .is_some_and(|name| DEVUP_PRIMITIVE_ELEMENTS.contains(&name))
    }

    fn check_attribute_value(&mut self, prop_name: &str, text: &str, span: Span) {
        if let Some(token) = text.strip_prefix('$') {
            self.checked_tokens += 1;
            if let Some(theme) = self.theme
                && !theme.contains_token(token)
            {
                let catalog = theme.token_catalog();
                let expected = token_category_for_prop(prop_name);
                let names = catalog
                    .iter()
                    .filter(|(_, entry)| expected.is_none_or(|category| entry.category == category))
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>();
                let suggestions = closest_tokens(token, names.into_iter(), 3);
                self.violations.push(Violation {
                    rule: "unknown-token",
                    severity: Severity::Error,
                    context: Default::default(),
                    byte_range: [span.start as usize, span.end as usize],
                    message: format!("${token} is not defined in devup.json."),
                    suggestion: if suggestions.is_empty() {
                        None
                    } else {
                        Some(format!(
                            "closest existing tokens: {}",
                            suggestions
                                .iter()
                                .map(|name| format!("${name}"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ))
                    },
                });
            }
            return;
        }
        // devup-ui's `typography` prop names a theme token without a `$`, so
        // the check above never sees one. A generated Braillify Studio screen
        // carried `typography="mainSubText"`, `"titleSmMed"` and `"bodyMed"`,
        // none of them in that project's devup.json, and validation reported
        // six unknown tokens — every one a color — while these three passed.
        // An unknown typography token is a style that silently does not apply.
        if prop_name == "typography" {
            let Some(theme) = self.theme else {
                return;
            };
            // Nothing to check against, and a check that cannot be made is
            // skipped rather than guessed, as it is for an absent theme.
            if theme.typography.is_empty() {
                return;
            }
            self.checked_tokens += 1;
            if theme.typography.contains_key(text) {
                return;
            }
            let suggestions = closest_tokens(text, theme.typography.keys(), 3);
            self.violations.push(Violation {
                rule: "unknown-token",
                severity: Severity::Error,
                context: Default::default(),
                byte_range: [span.start as usize, span.end as usize],
                message: format!("{text} is not a typography token in devup.json."),
                suggestion: if suggestions.is_empty() {
                    None
                } else {
                    Some(format!(
                        "closest existing typography tokens: {}",
                        suggestions.join(", ")
                    ))
                },
            });
            return;
        }
        if is_color_like_prop(prop_name) && is_hex_color(text) {
            let tokens = self
                .theme
                .map(|theme| theme.color_tokens_matching_hex(text))
                .unwrap_or_default();
            self.report_hardcoded_value("hardcoded-color", "color", prop_name, text, &tokens, span);
            return;
        }
        if is_length_like_prop(prop_name) && is_px_length(text) {
            if is_zero_length(text) {
                return;
            }
            let tokens = self
                .theme
                .map(|theme| theme.length_tokens_matching_px(text))
                .unwrap_or_default();
            let prop_kind = LengthKind::of_prop(prop_name);
            let (fitting, other): (Vec<_>, Vec<_>) = tokens
                .into_iter()
                .partition(|name| prop_kind.accepts(LengthKind::of_token(name)));
            if fitting.is_empty() && !other.is_empty() {
                self.report_other_purpose_length(prop_name, prop_kind, text, &other, span);
                return;
            }
            self.report_hardcoded_value(
                "hardcoded-length",
                "length",
                prop_name,
                text,
                &fitting,
                span,
            );
        }
    }

    /// The value equals a token, but every such token is named for another
    /// purpose (`$spacing24` for a radius, a stroke width for a height).
    /// Replacing would couple unrelated design decisions, so this is info
    /// with no replacement advice.
    fn report_other_purpose_length(
        &mut self,
        prop_name: &str,
        prop_kind: LengthKind,
        text: &str,
        tokens: &[String],
        span: Span,
    ) {
        let named = tokens.iter().map(|name| format!("${name}")).collect::<Vec<_>>().join(", ");
        self.violations.push(Violation {
            rule: "hardcoded-length",
            severity: Severity::Info,
            context: serde_json::Map::from_iter([
                ("value".into(), serde_json::json!(text)),
                ("prop".into(), serde_json::json!(prop_name)),
                ("lengthKind".into(), serde_json::json!(prop_kind.name())),
                ("otherPurposeTokens".into(), serde_json::json!(tokens.iter().map(|name| format!("${name}")).collect::<Vec<_>>())),
            ]),
            byte_range: [span.start as usize, span.end as usize],
            message: format!(
                "{prop_name} uses hardcoded length {text}; only {named} has this value, and it is named for a different purpose than {}.",
                prop_kind.label()
            ),
            suggestion: None,
        });
    }

    /// Every literal remains visible. Only exact matches justify a warning
    /// and token advice; unmatched values carry factual info with no suggestion.
    fn report_hardcoded_value(
        &mut self,
        rule: &'static str,
        kind: &str,
        prop_name: &str,
        text: &str,
        tokens: &[String],
        span: Span,
    ) {
        if tokens.is_empty() {
            let context = if self.theme.is_some() {
                "the theme has no matching token"
            } else {
                "no theme is available to check for a matching token"
            };
            self.violations.push(Violation {
                rule,
                severity: Severity::Info,
                context: serde_json::Map::from_iter([
                    ("value".into(), serde_json::json!(text)),
                    ("prop".into(), serde_json::json!(prop_name)),
                ]),
                byte_range: [span.start as usize, span.end as usize],
                message: format!("{prop_name} uses hardcoded {kind} {text}; {context}."),
                suggestion: None,
            });
            self.tag_length_kind(rule, prop_name);
            return;
        }
        let named = tokens
            .iter()
            .map(|name| format!("${name}"))
            .collect::<Vec<_>>()
            .join(", ");
        let token_matches: Vec<_> = tokens.iter().map(|name| {
            let map = if rule == "hardcoded-color" { &self.theme.unwrap().colors } else { &self.theme.unwrap().length };
            let matching_modes: Vec<_> = map.iter().filter(|(_, values)| values.get(name).and_then(|v| v.as_str()).is_some_and(|v| if rule == "hardcoded-color" { v.trim().eq_ignore_ascii_case(text.trim()) } else { v == text })).map(|(mode,_)|mode.clone()).collect();
            serde_json::json!({"token":format!("${name}"),"matchingModes":matching_modes,"allModesMatch":!map.is_empty() && matching_modes.len() == map.len()})
        }).collect();
        self.violations.push(Violation {
            rule,
            severity: Severity::Warning,
            context: serde_json::Map::from_iter([
                ("tokenMatches".into(), serde_json::json!(token_matches)),
                ("value".into(), serde_json::json!(text)),
                ("prop".into(), serde_json::json!(prop_name)),
            ]),
            byte_range: [span.start as usize, span.end as usize],
            message: format!(
                include_str!("../text/ui_validate-report_hardcoded_value_Violation-63c589c5.md")
            , kind = kind, named = named, prop_name = prop_name, text = text),
            suggestion: Some(format!("Use {named} where tokenMatches[].allModesMatch is true; otherwise the {kind} changes in the modes it does not match.")),
        });
        self.tag_length_kind(rule, prop_name);
    }

    fn tag_length_kind(&mut self, rule: &str, prop_name: &str) {
        if rule != "hardcoded-length" {
            return;
        }
        if let Some(last) = self.violations.last_mut() {
            last.context.insert(
                "lengthKind".into(),
                serde_json::json!(LengthKind::of_prop(prop_name).name()),
            );
        }
    }

    fn check_unknown_prop(&mut self, prop_name: &str, span: Span) {
        if !self.current_is_primitive() {
            return;
        }
        if is_known_style_prop(prop_name) || is_known_non_style_prop(prop_name) {
            return;
        }
        if self
            .render_element_stack
            .last()
            .and_then(|tag| tag.as_deref())
            .is_some_and(|tag| crate::html_props::is_html_prop(tag, prop_name))
        {
            return;
        }
        self.violations.push(Violation {
            rule: "unknown-prop",
            severity: Severity::Error,
            context: Default::default(),
            byte_range: [span.start as usize, span.end as usize],
            message: format!(
                "{prop_name} is not a prop recognized by {}.",
                self.element_stack
                    .last()
                    .and_then(|name| name.as_deref())
                    .unwrap_or("devup-ui primitive")
            ),
            suggestion: None,
        });
    }

    fn check_literal_only_call(&mut self, call: &CallExpression) {
        let Some(callee) = call.callee.get_identifier_reference() else {
            return;
        };
        if !LITERAL_ONLY_CALLS.contains(&callee.name.as_str()) {
            return;
        }
        let Some(Argument::ObjectExpression(object)) = call.arguments.first() else {
            return;
        };
        self.check_static_object(object, callee.name.as_str());
        self.check_object_tokens(object);
    }

    /// `$token` references inside `css()`/`globalCss()`/`keyframes()` object
    /// literals.
    ///
    /// The token check used to read JSX attributes only, so
    /// `globalCss({ body: { background: "$bg" } })` reported
    /// `checkedTokens: 0`: a token that did not exist was accepted in
    /// silence, and the response said `clean` about code referencing a token
    /// nobody had verified. Only `$`-prefixed strings are inspected here —
    /// the hardcoded-value advice stays on JSX props, so no call gains a new
    /// warning severity from this walk.
    fn check_object_tokens(&mut self, object: &ObjectExpression) {
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                continue;
            };
            let key = property_key_name(&property.key).unwrap_or_else(|| "?".to_owned());
            self.check_value_tokens(&key, &property.value);
        }
    }

    /// Nested objects carry the selector/breakpoint nesting devup-ui allows,
    /// and arrays carry responsive values; the key that decides a token's
    /// expected category is the innermost one, which is the CSS property.
    fn check_value_tokens(&mut self, key: &str, value: &Expression) {
        match value {
            Expression::StringLiteral(text) if text.value.starts_with('$') => {
                self.check_attribute_value(key, &text.value.text(), text.span);
            }
            Expression::ObjectExpression(nested) => self.check_object_tokens(nested),
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    if let Some(expression) = element.as_expression() {
                        self.check_value_tokens(key, expression);
                    }
                }
            }
            _ => {}
        }
    }

    fn check_static_object(&mut self, object: &ObjectExpression, call_name: &str) {
        for property in &object.properties {
            let (key, is_static, span) = match property {
                ObjectPropertyKind::ObjectProperty(property) => (
                    &property.key,
                    is_static_expression(&property.value, call_name == "css", &self.static_consts),
                    property.value.span(),
                ),
                ObjectPropertyKind::MethodProperty(method) => (&method.key, false, method.value.span),
                ObjectPropertyKind::SpreadProperty(_) => continue,
            };
            let key = property_key_name(key).unwrap_or_else(|| "?".to_owned());
            if !is_static {
                self.violations.push(Violation {
                    rule: "runtime-value",
                    severity: Severity::Error,
                    context: Default::default(),
                    byte_range: [span.start as usize, span.end as usize],
                    message: format!(
                        include_str!("../text/ui_validate-check_static_object_Violation-a031fb84.md"),
                        call_name = call_name,
                        key = key
                    ),
                    suggestion: None,
                });
            }
        }
    }
}

impl<'a, 't> Visit<'a> for TsxVisitor<'t> {
    fn visit_jsx_opening_element(&mut self, element: &JSXOpeningElement<'a>) {
        let mut previous = None;
        for attribute in &element.attributes {
            let JSXAttributeItem::Attribute(attribute) = attribute else {
                previous = None;
                continue;
            };
            let JSXAttributeName::Identifier(name) = &attribute.name else {
                previous = None;
                continue;
            };
            let name = name.name.as_str();
            let current = (!matches!(name, "key" | "ref"), name);
            if previous.is_some_and(|previous| previous > current) {
                self.fixable += 1;
            }
            previous = Some(current);
        }
        let tag_name = jsx_element_name(&element.name);
        // Resolve before visiting attributes so maxLength before as works too.
        // A later spread/dynamic as can override a literal; do not assume its tag.
        let mut rendered = match tag_name.as_deref() {
            Some("Text") => Some("span".to_owned()),
            Some("Image") => Some("img".to_owned()),
            Some("Box" | "Flex" | "Center" | "Grid") => Some("div".to_owned()),
            _ => None,
        };
        for attribute in &element.attributes {
            match attribute {
                JSXAttributeItem::SpreadAttribute(_) => rendered = None,
                JSXAttributeItem::Attribute(attribute) => {
                    if matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "as")
                    {
                        rendered = match &attribute.value {
                            Some(JSXAttributeValue::StringLiteral(value)) => {
                                Some(value.value.text().into_owned())
                            }
                            Some(JSXAttributeValue::ExpressionContainer(container)) => container
                                .expression
                                .as_expression()
                                .and_then(|expression| match expression.get_inner_expression() {
                                    Expression::StringLiteral(value) => {
                                        Some(value.value.text().into_owned())
                                    }
                                    _ => None,
                                }),
                            _ => None,
                        };
                    }
                }
            }
        }
        self.element_stack.push(tag_name);
        self.render_element_stack.push(rendered);
        walk::walk_jsx_opening_element(self, element);
        self.render_element_stack.pop();
        self.element_stack.pop();
    }

    fn visit_jsx_attribute(&mut self, attribute: &JSXAttribute<'a>) {
        if let JSXAttributeName::Identifier(name) = &attribute.name {
            let prop_name = name.name.as_str();
            self.check_unknown_prop(prop_name, name.span);
            if let Some(JSXAttributeValue::StringLiteral(literal)) = &attribute.value {
                self.check_attribute_value(prop_name, &literal.value.text(), literal.span);
            }
        }
        walk::walk_jsx_attribute(self, attribute);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.check_literal_only_call(call);
        walk::walk_call_expression(self, call);
    }
}

fn jsx_element_name(name: &JSXElementName) -> Option<String> {
    match name {
        JSXElementName::Identifier(identifier) => Some(identifier.name.as_str().to_owned()),
        JSXElementName::IdentifierReference(reference) => Some(reference.name.as_str().to_owned()),
        _ => None,
    }
}

fn property_key_name(key: &PropertyKey) -> Option<String> {
    key.key_text().map(Cow::into_owned)
}

/// Static-analysis check mirroring devup-ui's `css-utils-literal-only` rule and
/// its documented build-time constants: string/number/boolean/null literals,
/// unary-negated numeric literals, arrays/objects composed entirely of such,
/// and a module-level `const` of the same file holding one of those or a
/// `keyframes()`/`css()` name (`consts`, see `static_consts`), including in a
/// template or arithmetic over them. Imports, parameters, member/call
/// expressions and other runtime value leaves are not. css() alone can select
/// among recursively static conditional branches; the condition is kept in
/// generated class selection (devup-ui extractor::extract_style_from_expression).
fn is_static_expression(
    expression: &Expression,
    conditional_classes: bool,
    consts: &BTreeSet<String>,
) -> bool {
    match expression.get_inner_expression() {
        Expression::Identifier(id) => {
            (conditional_classes && id.name == "undefined") || consts.contains(id.name.as_str())
        }
        Expression::ConditionalExpression(conditional) => {
            conditional_classes
                && is_static_expression(&conditional.consequent, true, consts)
                && is_static_expression(&conditional.alternate, true, consts)
        }
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::TemplateLiteral(template) => template
            .expressions
            .iter()
            .all(|part| is_static_expression(part, false, consts)),
        Expression::BinaryExpression(binary) => {
            matches!(
                binary.operator,
                BinaryOperator::Addition
                    | BinaryOperator::Subtraction
                    | BinaryOperator::Multiplication
                    | BinaryOperator::Division
            ) && is_static_expression(&binary.left, false, consts)
                && is_static_expression(&binary.right, false, consts)
        }
        Expression::UnaryExpression(unary) => {
            matches!(
                unary.operator,
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus
            ) && is_static_expression(&unary.argument, conditional_classes, consts)
        }
        Expression::ArrayExpression(array) => array.elements.iter().all(|element| {
            element
                .as_expression()
                .is_some_and(|e| is_static_expression(e, conditional_classes, consts))
                || element.is_elision()
        }),
        Expression::ObjectExpression(object) => {
            object.properties.iter().all(|property| match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    is_static_expression(&property.value, conditional_classes, consts)
                }
                ObjectPropertyKind::MethodProperty(_) => false,
                ObjectPropertyKind::SpreadProperty(spread) => {
                    is_static_expression(&spread.argument, false, consts)
                }
            })
        }
        _ => false,
    }
}

/// Which category a `$token` written in this prop could belong to.
///
/// A prop admits one kind of token, so only that kind can replace a name
/// the theme does not have. Ranking the whole catalog by edit distance
/// ignores that and answers a color prop with whatever is spelled closest:
/// `bg="$background"` came back as `$bodyStrong, $button, $caption`, three
/// typography tokens, while `$bg` — the color the project defines for
/// exactly this — was never offered.
///
/// `None` for a prop this validator does not model. The whole catalog is
/// ranked then, as before: a worse suggestion is still better than none,
/// and narrowing on a guess would be the same mistake in reverse.
fn token_category_for_prop(prop_name: &str) -> Option<TokenCategory> {
    if is_color_like_prop(prop_name) {
        Some(TokenCategory::Colors)
    } else if is_length_like_prop(prop_name) {
        Some(TokenCategory::Length)
    } else if matches!(prop_name, "boxShadow" | "textShadow") {
        Some(TokenCategory::Shadow)
    } else {
        None
    }
}

fn is_hex_color(text: &str) -> bool {
    let Some(hex) = text.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|character| character.is_ascii_hexdigit())
}

fn is_zero_length(text: &str) -> bool {
    text.strip_suffix("px")
        .map(|number| number.strip_prefix('-').unwrap_or(number))
        .and_then(|number| number.parse::<f64>().ok())
        .is_some_and(|number| number == 0.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LengthKind {
    Radius,
    Stroke,
    Space,
    Size,
    Text,
    Unknown,
}

impl LengthKind {
    fn of_prop(prop: &str) -> Self {
        if prop.contains("Radius") {
            return Self::Radius;
        }
        if prop.starts_with("border") && prop.ends_with("Width")
            || matches!(prop, "outlineWidth" | "strokeWidth")
        {
            return Self::Stroke;
        }
        if matches!(prop, "fontSize" | "lineHeight" | "letterSpacing" | "wordSpacing") {
            return Self::Text;
        }
        if matches!(
            prop,
            "gap" | "columnGap" | "rowGap" | "gridGap" | "gridColumnGap" | "gridRowGap"
                | "borderSpacing" | "top" | "right" | "bottom" | "left" | "outlineOffset"
        ) || prop.starts_with("padding")
            || prop.starts_with("margin")
            || matches!(
                prop,
                "p" | "px" | "py" | "pt" | "pr" | "pb" | "pl" | "m" | "mx" | "my" | "mt" | "mr" | "mb" | "ml"
            )
        {
            return Self::Space;
        }
        if matches!(prop, "w" | "h" | "boxSize" | "width" | "height" | "flexBasis" | "bgSize")
            || prop.starts_with("min")
            || prop.starts_with("max")
        {
            return Self::Size;
        }
        Self::Unknown
    }

    fn of_token(name: &str) -> Self {
        let name = name.to_ascii_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if has(&["radius", "rounded", "corner"]) {
            Self::Radius
        } else if has(&["stroke", "border", "outline"]) {
            Self::Stroke
        } else if has(&["space", "spacing", "gap", "gutter", "padding", "margin", "inset"]) {
            Self::Space
        } else if has(&["font", "leading", "tracking", "lineheight"]) {
            Self::Text
        } else if has(&["size", "width", "height", "icon", "avatar"]) {
            Self::Size
        } else {
            Self::Unknown
        }
    }

    fn accepts(self, token: Self) -> bool {
        self == Self::Unknown || token == Self::Unknown || self == token
    }

    fn name(self) -> &'static str {
        match self {
            Self::Radius => "radius",
            Self::Stroke => "stroke",
            Self::Space => "space",
            Self::Size => "size",
            Self::Text => "text",
            Self::Unknown => "other",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Radius => "a corner radius",
            Self::Stroke => "a stroke width",
            Self::Space => "spacing",
            Self::Size => "a size",
            Self::Text => "a text metric",
            Self::Unknown => "this prop",
        }
    }
}

fn is_px_length(text: &str) -> bool {
    let Some(number) = text.strip_suffix("px") else {
        return false;
    };
    let number = number.strip_prefix('-').unwrap_or(number);
    !number.is_empty()
        && number
            .chars()
            .all(|character| character.is_ascii_digit() || character == '.')
        && number.matches('.').count() <= 1
}

/// All prop-name-independent identifiers this validator can flag, exposed
/// for tests that want to assert coverage without duplicating the rule
/// list.
pub fn rule_names() -> BTreeSet<&'static str> {
    [
        "invalid-syntax",
        "unknown-token",
        "hardcoded-color",
        "hardcoded-length",
        "unknown-prop",
        "runtime-value",
    ]
    .into_iter()
    .collect()
}

pub fn lint_fix_action(fixable: usize) -> Option<serde_json::Value> {
    (fixable > 0).then(|| serde_json::json!({
        "command": "bun run lint:fix",
        "fixable": fixable,
        "label": format!("bun run lint:fix (fixable {fixable})"),
        "then": "bunx oxlint --deny-warnings",
        "reason": "Detected adjacent JSX prop-order inversions under eslint-plugin-devup defaults. Run the project's fixer, never sort or format by hand. Custom lint configuration and other formatting rules are not checked here; fix only non-fixable leftovers after oxlint."
    }))
}
