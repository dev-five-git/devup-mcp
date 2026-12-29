//! `missing-cursor`: a click target that leaves the pointer an arrow.
//!
//! A browser gives a link the hand cursor and a button none, and
//! `resetCss()` adds none either, so `<Box as="button" onClick={open}>` looks
//! inert under the mouse while every other check passes. Only Devup UI
//! primitives are judged: a shared button component decides its own cursor,
//! and its own file is where that is checked. Whatever this source cannot
//! read - a spread, an imported class, a plain class name - is not reported,
//! because the cursor may be set there.
use crate::script_text::{KeyText, ScriptText};
use super::{Severity, Violation, site};
use crate::effective_attributes::AttributeContext;
use crate::style_props::DEVUP_PRIMITIVE_ELEMENTS;
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use std::collections::{BTreeMap, BTreeSet};

pub const RULE: &str = "missing-cursor";

/// Whether some styles set the resting or hovered cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cursor {
    Set,
    Unset,
    Unknown,
}

impl Cursor {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Set, _) | (_, Self::Set) => Self::Set,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::Unset,
        }
    }
}

/// A cursor under `_disabled` or another state does not answer for the resting
/// element, so only the object itself and its hover styles count.
fn object_cursor(object: &ObjectExpression<'_>) -> Cursor {
    object
        .properties
        .iter()
        .fold(Cursor::Unset, |found, property| {
            found.or(match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    match property.key.key_text().as_deref() {
                        Some("cursor") => Cursor::Set,
                        Some(name)
                            if matches!(name, "_hover" | "selectors")
                                || name.contains(":hover") =>
                        {
                            style_cursor(&property.value)
                        }
                        Some(_) => Cursor::Unset,
                        None => Cursor::Unknown,
                    }
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    match method.key.key_text().as_deref() {
                        Some("cursor" | "_hover" | "selectors") | None => Cursor::Unknown,
                        Some(name) if name.contains(":hover") => Cursor::Unknown,
                        Some(_) => Cursor::Unset,
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => style_cursor(&spread.argument),
            })
        })
}

fn style_cursor(expression: &Expression<'_>) -> Cursor {
    match expression.get_inner_expression() {
        Expression::ObjectExpression(object) => object_cursor(object),
        Expression::ConditionalExpression(value) => {
            style_cursor(&value.consequent).or(style_cursor(&value.alternate))
        }
        Expression::LogicalExpression(value) => style_cursor(&value.right),
        _ => Cursor::Unknown,
    }
}

fn class_cursor(expression: &Expression<'_>, classes: &BTreeMap<String, Cursor>) -> Cursor {
    let read = |expression: &Expression<'_>| class_cursor(expression, classes);
    match expression.get_inner_expression() {
        Expression::StringLiteral(value) if value.value.text().trim().is_empty() => Cursor::Unset,
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => Cursor::Unset,
        Expression::Identifier(id) if id.name == "undefined" => Cursor::Unset,
        Expression::Identifier(id) => classes
            .get(id.name.as_str())
            .copied()
            .unwrap_or(Cursor::Unknown),
        Expression::ConditionalExpression(value) => {
            read(&value.consequent).or(read(&value.alternate))
        }
        Expression::LogicalExpression(value) if value.operator.is_and() => read(&value.right),
        Expression::LogicalExpression(value) => read(&value.left).or(read(&value.right)),
        Expression::TemplateLiteral(value) => {
            let text = if value
                .quasis
                .iter()
                .all(|quasi| quasi.value.raw.trim().is_empty())
            {
                Cursor::Unset
            } else {
                Cursor::Unknown
            };
            value
                .expressions
                .iter()
                .fold(text, |found, item| found.or(read(item)))
        }
        Expression::CallExpression(call) => {
            let css = matches!(&call.callee, Expression::Identifier(id) if id.name == "css");
            call.arguments
                .iter()
                .fold(
                    if css { Cursor::Unset } else { Cursor::Unknown },
                    |found, argument| {
                        found.or(match argument.as_expression() {
                            Some(value) if css => style_cursor(value),
                            Some(value) => read(value),
                            None => Cursor::Unknown,
                        })
                    },
                )
        }
        _ => Cursor::Unknown,
    }
}

/// What one source declares outside its elements.
#[derive(Default)]
struct Declarations {
    classes: BTreeMap<String, Cursor>,
    /// Names imported from Devup UI, which include `Button` and `VStack`.
    primitives: BTreeSet<String>,
    /// Names that look like a primitive but come from another module.
    foreign: BTreeSet<String>,
    global_button: bool,
}

/// Whether a global selector reaches an enabled `<button>`.
fn selects_button(selector: &str) -> bool {
    selector.split(',').map(str::trim).any(|part| {
        part == "*"
            || part.strip_prefix("button").is_some_and(|rest| {
                matches!(
                    rest,
                    "" | ":hover" | ":enabled" | ":not(:disabled)" | ":not([disabled])"
                )
            })
    })
}

impl<'a> Visit<'a> for Declarations {
    fn visit_import_declaration(&mut self, node: &ImportDeclaration<'a>) {
        let names = if node.source.value == "@devup-ui/react" {
            &mut self.primitives
        } else {
            &mut self.foreign
        };
        for specifier in node.specifiers.iter().flatten() {
            names.insert(match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(item) => item.local.name.to_string(),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(item) => {
                    item.local.name.to_string()
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(item) => {
                    item.local.name.to_string()
                }
            });
        }
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &node.id
            && let Some(value) = &node.init
        {
            let cursor = class_cursor(value, &self.classes);
            // One name declared twice answers for both.
            self.classes
                .entry(id.name.to_string())
                .and_modify(|known| {
                    if *known != cursor {
                        *known = Cursor::Unknown;
                    }
                })
                .or_insert(cursor);
        }
        walk::walk_variable_declarator(self, node);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if matches!(&call.callee, Expression::Identifier(id) if id.name == "globalCss") {
            for argument in &call.arguments {
                let Some(Expression::ObjectExpression(object)) = argument.as_expression() else {
                    continue;
                };
                self.global_button |= object.properties.iter().any(|property| {
                    matches!(property, ObjectPropertyKind::ObjectProperty(property)
                        if property.key.key_text().is_some_and(|name| selects_button(&name))
                            && style_cursor(&property.value) == Cursor::Set)
                });
            }
        }
        walk::walk_call_expression(self, call);
    }
}

/// `(event) => event.stopPropagation()` guards a panel; it is not an action.
fn only_stops_the_event(handler: &str) -> bool {
    let compact = handler
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
    let Some((_, body)) = compact.split_once("=>") else {
        return false;
    };
    let body = body
        .trim_end_matches('}')
        .trim_start_matches('{')
        .trim_end_matches(';');
    body.split_once('.').is_some_and(|(event, call)| {
        !event.is_empty()
            && event.chars().all(|c| c.is_alphanumeric() || c == '_')
            && matches!(call, "stopPropagation()" | "preventDefault()")
    })
}

struct Collector<'s> {
    source: &'s str,
    attributes: AttributeContext,
    declared: Declarations,
    /// Whether each open ancestor sets a cursor, which a `div` inherits.
    inherited: Vec<bool>,
    findings: Vec<Violation>,
}

impl Collector<'_> {
    fn element_cursor(&self, opening: &JSXOpeningElement<'_>) -> Cursor {
        let mut cursor = Cursor::Unset;
        for item in &opening.attributes {
            let JSXAttributeItem::Attribute(attribute) = item else {
                continue;
            };
            let JSXAttributeName::Identifier(name) = &attribute.name else {
                continue;
            };
            let value = match &attribute.value {
                Some(JSXAttributeValue::ExpressionContainer(container)) => {
                    container.expression.as_expression()
                }
                _ => None,
            };
            cursor = cursor.or(match name.name.as_str() {
                "cursor" => Cursor::Set,
                // resetCss() points at `[aria-controls]`. Written under a
                // condition the attribute, and the hand, come and go.
                "aria-controls" => match value.map(Expression::get_inner_expression) {
                    Some(
                        Expression::ConditionalExpression(_) | Expression::LogicalExpression(_),
                    ) => Cursor::Unset,
                    _ => Cursor::Unknown,
                },
                "className" => match (&attribute.value, value) {
                    (_, Some(value)) => class_cursor(value, &self.declared.classes),
                    (Some(JSXAttributeValue::StringLiteral(text)), _)
                        if text.value.text().trim().is_empty() =>
                    {
                        Cursor::Unset
                    }
                    _ => Cursor::Unknown,
                },
                "_hover" | "selectors" | "style" => {
                    value.map_or(Cursor::Unset, style_cursor)
                }
                _ => Cursor::Unset,
            });
        }
        cursor
    }

    fn check(&mut self, opening: &JSXOpeningElement<'_>, cursor: Cursor) {
        let tag = opening
            .name
            .get_identifier_name()
            .map(|name| name.to_string())
            .unwrap_or_default();
        let primitive = self.declared.primitives.contains(&tag)
            || DEVUP_PRIMITIVE_ELEMENTS.contains(&tag.as_str())
            || tag == "VStack";
        if !primitive || self.declared.foreign.contains(&tag) {
            return;
        }
        let attributes = self.attributes.read(opening);
        if cursor != Cursor::Unset || attributes.contains("cursor") || attributes.unresolved_spread
        {
            return;
        }
        let rendered = attributes.rendered_as();
        if attributes.contains("as") && rendered.is_none() {
            return;
        }
        let button = tag == "Button" || rendered.as_deref() == Some("button");
        // A link has the hand cursor and a field the text one; a component
        // passed to `as` decides for itself.
        let own_cursor = rendered.as_deref().is_some_and(|name| {
            matches!(name, "a" | "input" | "select" | "textarea" | "option")
                || name.starts_with(|c: char| c.is_ascii_uppercase())
        }) || tag == "Input";
        let handler = opening.attributes.iter().find_map(|item| match item {
            JSXAttributeItem::Attribute(attribute)
                if matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "onClick") =>
            {
                attribute.value.as_ref().map(|value| value.span())
            }
            _ => None,
        });
        // A dialog's or backdrop's onClick closes it from outside; neither is a
        // control the pointer should offer.
        let surface = matches!(rendered.as_deref(), Some("dialog"))
            || attributes.boolean("aria-hidden") == Some(true);
        let acts = attributes.contains("onClick")
            && !surface
            && !handler.is_some_and(|span| {
                self.source
                    .get(span.start as usize..span.end as usize)
                    .is_some_and(|text| {
                        only_stops_the_event(
                            text.trim_start_matches('{')
                                .strip_suffix('}')
                                .unwrap_or(text),
                        )
                    })
            });
        if own_cursor
            || !(button || acts)
            || (button && self.declared.global_button)
            || (!button && self.inherited.contains(&true))
        {
            return;
        }
        let disabled = ["disabled", "aria-disabled", "_disabled"]
            .into_iter()
            .any(|name| attributes.contains(name));
        let what = if button { "a button" } else { "a click target" };
        let mut finding = site::violation(
            self.source,
            opening.span,
            RULE,
            Severity::Warning,
            format!(
                "<{tag}> is {what} with no cursor, so the pointer stays an arrow over it; neither the browser nor resetCss() sets one."
            ),
            if disabled {
                "Add cursor=\"pointer\", and _disabled={{ cursor: \"not-allowed\" }} for its disabled state."
            } else {
                "Add cursor=\"pointer\". If it can be disabled, also add _disabled={{ cursor: \"not-allowed\" }}."
            },
        );
        finding
            .context
            .insert("nativeButton".into(), serde_json::json!(button));
        self.findings.push(finding);
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_jsx_element(&mut self, node: &JSXElement<'a>) {
        let cursor = self.element_cursor(&node.opening_element);
        self.check(&node.opening_element, cursor);
        self.inherited.push(cursor == Cursor::Set);
        walk::walk_jsx_element(self, node);
        self.inherited.pop();
    }
}

fn declarations(program: &Program<'_>) -> Declarations {
    let mut declared = Declarations::default();
    declared.visit_program(program);
    declared
}

/// Whether a source gives every button a cursor through `globalCss`.
pub fn has_global_button_cursor(source: &str) -> bool {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    !parsed.fatal_error
        && parsed.diagnostics.is_empty()
        && declarations(&parsed.program).global_button
}

/// Whether a finding is answered by a global button cursor found elsewhere.
pub fn answered_by_global(finding: &Violation) -> bool {
    finding.rule == RULE && finding.context.get("nativeButton") == Some(&serde_json::json!(true))
}

pub(super) fn findings(source: &str) -> Vec<Violation> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Vec::new();
    }
    let mut collector = Collector {
        source,
        attributes: AttributeContext::from_program(&parsed.program),
        declared: declarations(&parsed.program),
        inherited: Vec::new(),
        findings: Vec::new(),
    };
    collector.visit_program(&parsed.program);
    collector.findings
}
