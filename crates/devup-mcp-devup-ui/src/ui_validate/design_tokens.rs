//! Icons, colours, typography and spacing of one Figma node against the code
//! that implements it.
//!
//! `token-binding-mismatch` joins on element order, so it judges only code that
//! still has the exported tree. Code moved into a shared component has another
//! tree and passed: a sort button drew the wrong arrow in the wrong grey, and
//! both the icon file and the token existed. Here the values a node uses are
//! compared as sets, wherever in the implementation they are written. What
//! source cannot settle - a value inside another component, or an unresolved
//! condition - is reported as unverified, never as a match.
use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use serde::Serialize;
use std::collections::BTreeMap;

use crate::style_props::DEVUP_PRIMITIVE_ELEMENTS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TokenKind {
    Icon,
    Color,
    Typography,
    Spacing,
}

/// One value an element uses. A responsive array or an unresolved condition
/// writes several; the element shows one of them at a time.
#[derive(Debug, Clone)]
struct Use {
    kind: TokenKind,
    property: String,
    values: Vec<String>,
    conditional: bool,
    state: Option<String>,
    element: usize,
    span: Span,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenDifference {
    pub kind: TokenKind,
    pub property: String,
    pub design: Option<String>,
    pub implementation: Option<String>,
    /// The element of the design export that uses the design value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design_element: Option<usize>,
    #[serde(skip)]
    pub byte_range: Option<[usize; 2]>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenComparison {
    pub compared: usize,
    pub differences: Vec<TokenDifference>,
    /// Design values this source cannot confirm or deny, with the reason.
    pub unverified: Vec<UnverifiedToken>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnverifiedToken {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<TokenKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design: Option<String>,
    pub reason: String,
}

/// Which part of the implementation draws the node, and in which state.
#[derive(Debug, Clone, Default)]
pub struct TokenScope<'a> {
    /// A function or const component; the whole source when absent.
    pub component: Option<&'a str>,
    /// `default`, `hover`, `active`, `focus`, `disabled`, `selected` or `open`.
    pub state: Option<&'a str>,
    /// Source text of a condition -> its value in this state (`open` -> true).
    pub conditions: BTreeMap<String, bool>,
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

fn pseudo_props(state: &str) -> &'static [&'static str] {
    match state {
        "hover" => &["_hover"],
        "active" => &["_active"],
        "focus" => &["_focusVisible", "_focus", "_focusWithin"],
        "disabled" => &["_disabled"],
        "selected" => &["_selected", "_checked"],
        "open" => &["_open", "_expanded"],
        _ => &[],
    }
}

struct Uses<'s> {
    source: &'s str,
    conditions: &'s BTreeMap<String, bool>,
    component: Option<&'s str>,
    /// Depth inside the named component; always inside when none is named.
    inside: usize,
    found_component: bool,
    elements: usize,
    uses: Vec<Use>,
    /// Components whose own values are written elsewhere.
    opaque: Vec<String>,
}

impl Uses<'_> {
    fn text(&self, span: Span) -> &str {
        self.source
            .get(span.start as usize..span.end as usize)
            .unwrap_or("")
    }

    fn names(&self, function: &Function<'_>) -> bool {
        function
            .id
            .as_ref()
            .is_some_and(|id| self.component == Some(id.name.as_str()))
    }

    /// What a condition is in the requested state, when the caller said.
    fn decided(&self, test: &Expression<'_>) -> Option<bool> {
        let text = compact(self.text(test.span()));
        self.conditions
            .iter()
            .find_map(|(name, value)| {
                let name = compact(name);
                if name == text {
                    Some(*value)
                } else if text.strip_prefix('!') == Some(name.as_str())
                    || name.strip_prefix('!') == Some(text.as_str())
                {
                    Some(!*value)
                } else {
                    None
                }
            })
    }

    /// Every literal an expression can produce, and whether a condition that
    /// nobody resolved chooses between them.
    fn literals(&self, expression: &Expression<'_>, out: &mut Vec<String>) -> bool {
        match expression.get_inner_expression() {
            Expression::StringLiteral(value) => {
                out.push(value.value.to_string());
                false
            }
            // Devup UI reads a bare number as a multiple of 4px.
            Expression::NumericLiteral(value) => {
                out.push(format!("{}px", value.value * 4.0));
                false
            }
            Expression::TemplateLiteral(value) if value.expressions.is_empty() => {
                out.extend(value.quasis.iter().map(|quasi| quasi.value.raw.to_string()));
                false
            }
            Expression::ConditionalExpression(value) => match self.decided(&value.test) {
                Some(true) => self.literals(&value.consequent, out),
                Some(false) => self.literals(&value.alternate, out),
                None => {
                    self.literals(&value.consequent, out);
                    self.literals(&value.alternate, out);
                    true
                }
            },
            Expression::LogicalExpression(value) => {
                if value.operator.is_and() && self.decided(&value.left) == Some(false) {
                    return false;
                }
                let resolved = self.decided(&value.left) == Some(true);
                if !value.operator.is_and() {
                    self.literals(&value.left, out);
                }
                self.literals(&value.right, out);
                !resolved
            }
            Expression::ArrayExpression(value) => {
                let mut conditional = false;
                for item in value.elements.iter().filter_map(|item| item.as_expression()) {
                    conditional |= self.literals(item, out);
                }
                conditional
            }
            _ => false,
        }
    }

    fn record(
        &mut self,
        element: usize,
        property: &str,
        literals: &[String],
        conditional: bool,
        state: Option<&str>,
        span: Span,
    ) {
        for (kind, values) in classify(property, literals) {
            self.uses.push(Use {
                kind,
                property: property.to_owned(),
                values,
                conditional,
                state: state.map(str::to_owned),
                element,
                span,
            });
        }
    }

    fn property(
        &mut self,
        element: usize,
        name: &str,
        value: &Expression<'_>,
        state: Option<&str>,
        span: Span,
    ) {
        if let Expression::ObjectExpression(object) = value.get_inner_expression() {
            // A nested object is a state's own styles; deeper ones are not read.
            if name.starts_with('_') && state.is_none() {
                self.object(element, object, Some(name));
            }
            return;
        }
        let mut literals = Vec::new();
        let conditional = self.literals(value, &mut literals);
        self.record(element, name, &literals, conditional, state, span);
    }

    fn object(&mut self, element: usize, object: &ObjectExpression<'_>, state: Option<&str>) {
        for property in &object.properties {
            if let ObjectPropertyKind::ObjectProperty(property) = property
                && let Some(name) = property.key.static_name()
            {
                self.property(element, &name, &property.value, state, property.span);
            }
        }
    }

    /// The styles of every `css({ ... })` a className is made of.
    fn class_styles(&mut self, element: usize, expression: &Expression<'_>) {
        match expression.get_inner_expression() {
            Expression::CallExpression(call) => {
                let css = matches!(&call.callee, Expression::Identifier(id) if id.name == "css");
                for argument in call.arguments.iter().filter_map(|item| item.as_expression()) {
                    match argument.get_inner_expression() {
                        Expression::ObjectExpression(object) if css => {
                            self.object(element, object, None)
                        }
                        _ => self.class_styles(element, argument),
                    }
                }
            }
            Expression::ConditionalExpression(value) => {
                let decided = self.decided(&value.test);
                if decided != Some(false) {
                    self.class_styles(element, &value.consequent);
                }
                if decided != Some(true) {
                    self.class_styles(element, &value.alternate);
                }
            }
            Expression::LogicalExpression(value) => self.class_styles(element, &value.right),
            _ => {}
        }
    }
}

/// The paths inside `url(...)`, or the value itself for an image source.
fn asset_paths(property: &str, value: &str) -> Vec<String> {
    let mut paths = value
        .split("url(")
        .skip(1)
        .filter_map(|tail| tail.split(')').next())
        .map(|path| path.trim().trim_matches(['"', '\'']).to_owned())
        .collect::<Vec<_>>();
    if property == "src" {
        paths.push(value.to_owned());
    }
    paths.retain(|path| !path.is_empty() && !path.starts_with("data:"));
    paths
}

/// `$tokens` and literal colours in a value, one spelling each.
fn colors(value: &str) -> Vec<String> {
    value
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')'))
        .filter(|part| part.len() > 1 && (part.starts_with('$') || part.starts_with('#')))
        .map(|part| {
            if part.starts_with('$') {
                part.to_owned()
            } else {
                part.to_ascii_uppercase()
            }
        })
        .collect()
}

fn is_color_property(name: &str) -> bool {
    matches!(
        name,
        "color" | "bg" | "background" | "backgroundColor" | "fill" | "stroke" | "caretColor"
    ) || name.starts_with("border") && !name.contains("Radius")
        || name.starts_with("outline")
}

fn is_spacing_property(name: &str) -> bool {
    matches!(
        name,
        "gap" | "rowGap" | "columnGap" | "p" | "px" | "py" | "pt" | "pr" | "pb" | "pl" | "m"
            | "mx" | "my" | "mt" | "mr" | "mb" | "ml"
    ) || name.starts_with("padding")
        || name.starts_with("margin")
}

fn classify(property: &str, literals: &[String]) -> Vec<(TokenKind, Vec<String>)> {
    let collect = |read: &dyn Fn(&str) -> Vec<String>| {
        let mut values = literals.iter().flat_map(|value| read(value)).collect::<Vec<_>>();
        values.dedup();
        values
    };
    let mut found = Vec::new();
    if matches!(
        property,
        "src" | "maskImage" | "bgImage" | "backgroundImage" | "bg" | "background" | "mask"
    ) {
        found.push((TokenKind::Icon, collect(&|value| asset_paths(property, value))));
    }
    if is_color_property(property) {
        found.push((
            TokenKind::Color,
            collect(&|value| if value.contains("url(") { Vec::new() } else { colors(value) }),
        ));
    }
    if property == "typography" {
        found.push((TokenKind::Typography, collect(&|value| vec![value.to_owned()])));
    }
    if is_spacing_property(property) {
        found.push((
            TokenKind::Spacing,
            collect(&|value| {
                value
                    .split_whitespace()
                    .filter(|part| !matches!(*part, "0" | "0px" | "auto"))
                    .map(str::to_owned)
                    .collect()
            }),
        ));
    }
    found.retain(|(_, values)| !values.is_empty());
    found
}

impl<'a> Visit<'a> for Uses<'_> {
    fn visit_declaration(&mut self, node: &Declaration<'a>) {
        let named = matches!(node, Declaration::FunctionDeclaration(function)
            if self.names(function));
        self.found_component |= named;
        self.inside += usize::from(named);
        walk::walk_declaration(self, node);
        self.inside -= usize::from(named);
    }

    fn visit_export_default_declaration(&mut self, node: &ExportDefaultDeclaration<'a>) {
        let named = matches!(&node.declaration,
            ExportDefaultDeclarationKind::FunctionDeclaration(function) if self.names(function));
        self.found_component |= named;
        self.inside += usize::from(named);
        walk::walk_export_default_declaration(self, node);
        self.inside -= usize::from(named);
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        let named = matches!(&node.id, BindingPattern::BindingIdentifier(id)
            if self.component == Some(id.name.as_str()));
        self.found_component |= named;
        self.inside += usize::from(named);
        walk::walk_variable_declarator(self, node);
        self.inside -= usize::from(named);
    }

    fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
        let element = self.elements;
        self.elements += 1;
        if self.component.is_some() && self.inside == 0 {
            walk::walk_jsx_opening_element(self, opening);
            return;
        }
        let tag = self.text(opening.name.span()).to_owned();
        if tag.starts_with(|c: char| c.is_ascii_uppercase())
            && !DEVUP_PRIMITIVE_ELEMENTS.contains(&tag.as_str())
            && !matches!(tag.as_str(), "VStack" | "Button" | "Input" | "Link" | "Fragment")
        {
            self.opaque.push(tag);
        }
        for item in &opening.attributes {
            let JSXAttributeItem::Attribute(attribute) = item else {
                continue;
            };
            let JSXAttributeName::Identifier(name) = &attribute.name else {
                continue;
            };
            match &attribute.value {
                Some(JSXAttributeValue::StringLiteral(value)) => self.record(
                    element,
                    &name.name,
                    &[value.value.to_string()],
                    false,
                    None,
                    attribute.span,
                ),
                Some(JSXAttributeValue::ExpressionContainer(container)) => {
                    let Some(value) = container.expression.as_expression() else {
                        continue;
                    };
                    if name.name == "className" {
                        self.class_styles(element, value);
                    } else {
                        self.property(element, &name.name, value, None, attribute.span);
                    }
                }
                _ => {}
            }
        }
        walk::walk_jsx_opening_element(self, opening);
    }

    fn visit_conditional_expression(&mut self, node: &ConditionalExpression<'a>) {
        // A branch this state does not render contributes nothing.
        match self.decided(&node.test) {
            Some(true) => self.visit_expression(&node.consequent),
            Some(false) => self.visit_expression(&node.alternate),
            None => walk::walk_conditional_expression(self, node),
        }
    }

    fn visit_logical_expression(&mut self, node: &LogicalExpression<'a>) {
        if node.operator.is_and() && self.decided(&node.left) == Some(false) {
            return;
        }
        walk::walk_logical_expression(self, node);
    }
}

struct Read {
    uses: Vec<Use>,
    opaque: Vec<String>,
}

fn read(source: &str, scope: &TokenScope<'_>) -> Result<Read, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if parsed.panicked || !parsed.diagnostics.is_empty() {
        return Err("the source does not parse".into());
    }
    let mut uses = Uses {
        source,
        conditions: &scope.conditions,
        component: scope.component,
        inside: 0,
        found_component: scope.component.is_none(),
        elements: 0,
        uses: Vec::new(),
        opaque: Vec::new(),
    };
    uses.visit_program(&parsed.program);
    if !uses.found_component {
        return Err(format!(
            "no component named {} is declared in the source",
            scope.component.unwrap_or_default()
        ));
    }
    let wanted = pseudo_props(scope.state.unwrap_or("default"));
    let applies = |item: &Use| {
        item.state
            .as_deref()
            .is_some_and(|state| wanted.contains(&state))
    };
    let overridden = uses
        .uses
        .iter()
        .filter(|item| applies(item))
        .map(|item| (item.element, item.property.clone(), item.kind))
        .collect::<Vec<_>>();
    uses.uses.retain(|item| {
        applies(item)
            || item.state.is_none()
                && !overridden.contains(&(item.element, item.property.clone(), item.kind))
    });
    Ok(Read {
        uses: uses.uses,
        opaque: uses.opaque,
    })
}

fn same(kind: TokenKind, a: &str, b: &str) -> bool {
    let file = |path: &str| {
        path.split(['?', '#'])
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_owned()
    };
    a == b || kind == TokenKind::Icon && file(a) == file(b)
}

/// Compare what a node's export uses with what the implementation uses.
pub fn compare_tokens(
    design: &str,
    design_scope: &TokenScope<'_>,
    implementation: &str,
    scope: &TokenScope<'_>,
) -> TokenComparison {
    let mut result = TokenComparison::default();
    let sides = read(design, design_scope)
        .map_err(|reason| format!("Design export: {reason}."))
        .and_then(|design| {
            read(implementation, scope)
                .map(|code| (design, code))
                .map_err(|reason| format!("Implementation: {reason}."))
        });
    let (design, code) = match sides {
        Ok(sides) => sides,
        Err(reason) => {
            result.unverified.push(UnverifiedToken {
                kind: None,
                design: None,
                reason,
            });
            return result;
        }
    };
    for kind in [
        TokenKind::Icon,
        TokenKind::Color,
        TokenKind::Typography,
        TokenKind::Spacing,
    ] {
        let mut wanted: Vec<(&str, &Use)> = Vec::new();
        for item in design.uses.iter().filter(|item| item.kind == kind) {
            for value in &item.values {
                if !wanted.iter().any(|(known, _)| same(kind, known, value)) {
                    wanted.push((value, item));
                }
            }
        }
        let written = code
            .uses
            .iter()
            .filter(|item| item.kind == kind)
            .collect::<Vec<_>>();
        result.compared += wanted.len();
        let mut extra: Vec<(&str, &Use)> = Vec::new();
        for item in &written {
            let drawn = item
                .values
                .iter()
                .any(|value| wanted.iter().any(|(known, _)| same(kind, known, value)));
            if !drawn
                && let Some(value) = item.values.first()
                && !extra.iter().any(|(known, _)| same(kind, known, value))
            {
                extra.push((value, item));
            }
        }
        for (value, source) in wanted {
            let hits = written
                .iter()
                .filter(|item| item.values.iter().any(|other| same(kind, value, other)))
                .collect::<Vec<_>>();
            if !hits.is_empty() {
                if hits.iter().all(|item| item.conditional) {
                    result.unverified.push(UnverifiedToken {
                        kind: Some(kind),
                        design: Some(value.to_owned()),
                        reason: "The implementation uses this value under a condition; say what the condition is in this state.".into(),
                    });
                }
                continue;
            }
            let pair = extra
                .iter()
                .position(|(_, item)| item.property == source.property)
                .or((!extra.is_empty()).then_some(0))
                .map(|at| extra.remove(at));
            if pair.is_none() && !code.opaque.is_empty() {
                result.unverified.push(UnverifiedToken {
                    kind: Some(kind),
                    design: Some(value.to_owned()),
                    reason: format!(
                        "Not written here; {} may set it. Compare that component's own source.",
                        code.opaque
                            .iter()
                            .map(|tag| format!("<{tag}>"))
                            .collect::<std::collections::BTreeSet<_>>()
                            .into_iter()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                });
                continue;
            }
            result.differences.push(TokenDifference {
                kind,
                property: pair
                    .map_or(source.property.as_str(), |(_, item)| item.property.as_str())
                    .to_owned(),
                design: Some(value.to_owned()),
                implementation: pair.map(|(value, _)| value.to_owned()),
                design_element: Some(source.element),
                byte_range: pair
                    .map(|(_, item)| [item.span.start as usize, item.span.end as usize]),
            });
        }
        // A value the node never draws, beside every one it does.
        result
            .differences
            .extend(extra.into_iter().map(|(value, item)| TokenDifference {
                kind,
                property: item.property.clone(),
                design: None,
                implementation: Some(value.to_owned()),
                design_element: None,
                byte_range: Some([item.span.start as usize, item.span.end as usize]),
            }));
    }
    result
}
