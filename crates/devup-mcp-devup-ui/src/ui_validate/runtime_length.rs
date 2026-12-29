//! `runtime-length-number`: a length prop given a value that may be a number at
//! runtime.
//!
//! A literal is converted while the author looks at it (`w={60}` is 240px). From
//! @devup-ui/react 1.1.1 the build passes a value read at runtime through the
//! same scale, so code that meant pixels - `minW={minWidth ?? width}` with 240 -
//! became 960px when the package moved, and nothing said so. Earlier versions
//! wrote the bare number, which is no CSS length.
//!
//! Types are read from this source alone: annotations, same-file types, and
//! `typeof` checks. A value whose type is written elsewhere is an info, because
//! nothing here says it is a number.
use crate::script_text::{KeyText, ScriptText};
use super::{Severity, Violation, site};
use crate::style_props::{DEVUP_PRIMITIVE_ELEMENTS, is_length_like_prop};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};
use std::collections::{BTreeMap, BTreeSet};

pub const RULE: &str = "runtime-length-number";

/// Length props whose bare numbers Devup UI keeps as written.
const UNITLESS: &[&str] = &["lineHeight", "strokeWidth", "tabSize"];

/// Whether a value may be a number when the page runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Number {
    Never,
    /// A number the build reads as a literal.
    Static,
    May,
    Unknown,
}

impl Number {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::May, _) | (_, Self::May) => Self::May,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::Static, _) | (_, Self::Static) => Self::Static,
            _ => Self::Never,
        }
    }

    /// The same value once it is chosen at runtime.
    fn at_runtime(self) -> Self {
        if self == Self::Static { Self::May } else { self }
    }
}

type Shape = BTreeMap<String, Number>;

#[derive(Debug, Clone)]
struct Binding {
    number: Number,
    shape: Option<Shape>,
}

const UNKNOWN: Binding = Binding {
    number: Number::Unknown,
    shape: None,
};

/// Types this source declares at its top level.
#[derive(Default)]
struct Types<'p, 'a> {
    aliases: BTreeMap<&'p str, &'p TSType<'a>>,
    interfaces: BTreeMap<&'p str, &'p TSInterfaceDeclaration<'a>>,
}

const TYPE_DEPTH: usize = 12;

impl<'p, 'a> Types<'p, 'a> {
    fn collect(program: &'p Program<'a>) -> Self {
        let mut types = Self::default();
        for statement in &program.body {
            match statement {
                Statement::TSTypeAliasDeclaration(alias) => types.alias(alias),
                Statement::TSInterfaceDeclaration(interface) => types.interface(interface),
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::TSTypeAliasDeclaration(alias) => types.alias(alias),
                    Declaration::TSInterfaceDeclaration(interface) => types.interface(interface),
                    _ => {}
                },
                _ => {}
            }
        }
        types
    }

    fn alias(&mut self, alias: &'p TSTypeAliasDeclaration<'a>) {
        self.aliases
            .insert(alias.id.name.as_str(), &alias.type_annotation);
    }

    fn interface(&mut self, interface: &'p TSInterfaceDeclaration<'a>) {
        self.interfaces.insert(interface.id.name.as_str(), interface);
    }

    fn number(&self, ty: &TSType<'_>, depth: usize) -> Number {
        if depth > TYPE_DEPTH {
            return Number::Unknown;
        }
        match ty {
            TSType::TSNumberKeyword(_) => Number::May,
            TSType::TSStringKeyword(_)
            | TSType::TSBooleanKeyword(_)
            | TSType::TSNullKeyword(_)
            | TSType::TSUndefinedKeyword(_)
            | TSType::TSVoidKeyword(_)
            | TSType::TSNeverKeyword(_)
            | TSType::TSTemplateLiteralType(_) => Number::Never,
            TSType::TSLiteralType(literal) => match &literal.literal {
                TSLiteral::NumericLiteral(_) | TSLiteral::UnaryExpression(_) => Number::May,
                _ => Number::Never,
            },
            TSType::TSUnionType(union) => union
                .types
                .iter()
                .fold(Number::Never, |found, ty| found.or(self.number(ty, depth + 1))),
            TSType::TSParenthesizedType(inner) => self.number(&inner.type_annotation, depth + 1),
            // A responsive array holds the values themselves.
            TSType::TSArrayType(array) => self.number(&array.element_type, depth + 1),
            TSType::TSIndexedAccessType(access) => {
                let TSType::TSLiteralType(key) = &access.index_type else {
                    return Number::Unknown;
                };
                let TSLiteral::StringLiteral(key) = &key.literal else {
                    return Number::Unknown;
                };
                if type_name(&access.object_type).is_some_and(|name| name == "CSSProperties") {
                    return if is_length_like_prop(&key.value.text()) {
                        Number::May
                    } else {
                        Number::Unknown
                    };
                }
                self.shape(&access.object_type, depth + 1)
                    .and_then(|shape| shape.get(key.value.text().as_ref()).copied())
                    .unwrap_or(Number::Unknown)
            }
            TSType::TSTypeReference(_) => type_name(ty)
                .and_then(|name| self.aliases.get(name.as_str()))
                .map_or(Number::Unknown, |alias| self.number(alias, depth + 1)),
            _ => Number::Unknown,
        }
    }

    fn members(&self, members: &[TSSignature<'_>], depth: usize) -> Shape {
        members
            .iter()
            .filter_map(|member| {
                let TSSignature::TSPropertySignature(property) = member else {
                    return None;
                };
                let number = property
                    .type_annotation
                    .as_ref()
                    .map_or(Number::Unknown, |ty| {
                        self.number(&ty.type_annotation, depth + 1)
                    });
                Some((property.key.key_text()?.into_owned(), number))
            })
            .collect()
    }

    /// The properties an object type names in this source.
    fn shape(&self, ty: &TSType<'_>, depth: usize) -> Option<Shape> {
        if depth > TYPE_DEPTH {
            return None;
        }
        match ty {
            TSType::TSTypeLiteral(literal) => Some(self.members(&literal.members, depth)),
            TSType::TSParenthesizedType(inner) => self.shape(&inner.type_annotation, depth + 1),
            TSType::TSIntersectionType(all) => Some(
                all.types
                    .iter()
                    .filter_map(|ty| self.shape(ty, depth + 1))
                    .flatten()
                    .collect(),
            ),
            TSType::TSUnionType(any) => {
                let mut merged = Shape::new();
                for (name, number) in any
                    .types
                    .iter()
                    .filter_map(|ty| self.shape(ty, depth + 1))
                    .flatten()
                {
                    merged
                        .entry(name)
                        .and_modify(|known| *known = known.or(number))
                        .or_insert(number);
                }
                Some(merged)
            }
            TSType::TSTypeReference(reference) => {
                let name = type_name(ty)?;
                if let Some(alias) = self.aliases.get(name.as_str()) {
                    return self.shape(alias, depth + 1);
                }
                if let Some(interface) = self.interfaces.get(name.as_str()) {
                    return Some(self.interface_shape(interface, depth + 1));
                }
                matches!(
                    name.as_str(),
                    "Readonly" | "Partial" | "Required" | "PropsWithChildren" | "Omit" | "Pick"
                )
                .then(|| reference.type_arguments.as_ref()?.params.first())
                .flatten()
                .and_then(|inner| self.shape(inner, depth + 1))
            }
            _ => None,
        }
    }

    fn interface_shape(&self, interface: &TSInterfaceDeclaration<'_>, depth: usize) -> Shape {
        let mut shape = Shape::new();
        if depth <= TYPE_DEPTH {
            for parent in &interface.extends {
                if let TSTypeName::IdentifierReference(id) = &parent.type_name {
                    if let Some(parent) = self.interfaces.get(id.name.as_str()) {
                        shape.extend(self.interface_shape(parent, depth + 1));
                    } else if let Some(alias) = self.aliases.get(id.name.as_str()) {
                        shape.extend(self.shape(alias, depth + 1).unwrap_or_default());
                    }
                }
            }
        }
        shape.extend(self.members(&interface.body.body, depth));
        shape
    }

    fn binding(&self, ty: &TSType<'_>) -> Binding {
        Binding {
            number: self.number(ty, 0),
            shape: self.shape(ty, 0),
        }
    }
}

/// `Name` or the last part of `React.Name`.
fn type_name(ty: &TSType<'_>) -> Option<String> {
    let TSType::TSTypeReference(reference) = ty else {
        return None;
    };
    match &reference.type_name {
        TSTypeName::IdentifierReference(id) => Some(id.name.to_string()),
        TSTypeName::QualifiedName(name) => Some(name.right.name.to_string()),
        TSTypeName::ThisExpression(_) => None,
    }
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

struct Collector<'s, 'p, 'a> {
    source: &'s str,
    types: Types<'p, 'a>,
    /// Devup UI's own names, and names other modules gave to look-alikes.
    primitives: BTreeSet<String>,
    foreign: BTreeSet<String>,
    /// Names written to after they are declared.
    assigned: BTreeSet<String>,
    scopes: Vec<BTreeMap<String, Binding>>,
    /// What `typeof` checks around this point settled, by source text.
    narrowed: Vec<(String, Number)>,
    findings: Vec<Violation>,
}

impl Collector<'_, '_, '_> {
    fn text(&self, span: Span) -> &str {
        self.source
            .get(span.start as usize..span.end as usize)
            .unwrap_or("")
    }

    fn lookup(&self, name: &str) -> Option<&Binding> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn declare(&mut self, name: &str, binding: Binding) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), binding);
        }
    }

    fn annotated(&self, annotation: Option<&TSTypeAnnotation<'_>>) -> Option<Binding> {
        annotation.map(|annotation| self.types.binding(&annotation.type_annotation))
    }

    /// Bind every name in a pattern to what the value it takes apart holds.
    fn bind(&mut self, pattern: &BindingPattern<'_>, value: Binding) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => self.declare(&id.name, value),
            BindingPattern::AssignmentPattern(default) => {
                let fallback = self.number(&default.right).at_runtime();
                let number = value.number.or(fallback);
                self.bind(&default.left, Binding { number, ..value });
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    let number = property
                        .key
                        .key_text()
                        .and_then(|name| value.shape.as_ref()?.get(name.as_ref()).copied())
                        .unwrap_or(Number::Unknown);
                    self.bind(
                        &property.value,
                        Binding {
                            number,
                            shape: None,
                        },
                    );
                }
                if let Some(rest) = &object.rest {
                    self.bind(
                        &rest.argument,
                        Binding {
                            number: Number::Never,
                            shape: value.shape,
                        },
                    );
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array.elements.iter().filter_map(|item| item.as_binding_pattern()) {
                    self.bind(element, UNKNOWN);
                }
            }
        }
    }

    fn parameters(&mut self, parameters: &FormalParameters<'_>) {
        for parameter in &parameters.items {
            let mut value = self
                .annotated(parameter.type_annotation.as_deref())
                .unwrap_or(UNKNOWN);
            if let Some(default) = &parameter.initializer {
                let fallback = self.number(default).at_runtime();
                value.number = if parameter.type_annotation.is_some() {
                    value.number
                } else {
                    value.number.or(fallback)
                };
            }
            if let BindingPattern::BindingIdentifier(id) = &parameter.pattern
                && self.assigned.contains(id.name.as_str())
                && value.number == Number::May
            {
                // `if (typeof v === 'number') v = ...` may have settled it.
                value.number = Number::Unknown;
            }
            self.bind(&parameter.pattern, value);
        }
    }

    /// `typeof value === 'number'`: the text tested, and whether each branch
    /// may hold a number.
    fn type_test(&self, test: &Expression<'_>) -> Option<(String, Option<Number>, Option<Number>)> {
        let Expression::BinaryExpression(test) = test.get_inner_expression() else {
            return None;
        };
        let equal = match test.operator {
            BinaryOperator::StrictEquality | BinaryOperator::Equality => true,
            BinaryOperator::StrictInequality | BinaryOperator::Inequality => false,
            _ => return None,
        };
        let sides = [(&test.left, &test.right), (&test.right, &test.left)];
        let (value, kind) = sides.into_iter().find_map(|(left, right)| {
            let Expression::UnaryExpression(unary) = left.get_inner_expression() else {
                return None;
            };
            let Expression::StringLiteral(kind) = right.get_inner_expression() else {
                return None;
            };
            (unary.operator == UnaryOperator::Typeof)
                .then(|| (compact(self.text(unary.argument.span())), kind.value.as_str()))
        })?;
        let (matching, other) = match kind {
            Some("number") => (Some(Number::May), Some(Number::Never)),
            _ => (Some(Number::Never), None),
        };
        Some(if equal {
            (value, matching, other)
        } else {
            (value, other, matching)
        })
    }

    fn within<T>(
        &mut self,
        value: &str,
        number: Option<Number>,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if let Some(number) = number {
            self.narrowed.push((value.to_owned(), number));
        }
        let result = run(self);
        if number.is_some() {
            self.narrowed.pop();
        }
        result
    }

    fn known(&self, expression: &Expression<'_>) -> Option<Number> {
        let text = compact(self.text(expression.span()));
        self.narrowed
            .iter()
            .rev()
            .find(|(value, _)| *value == text)
            .map(|(_, number)| *number)
    }

    fn number(&mut self, expression: &Expression<'_>) -> Number {
        match expression {
            Expression::ParenthesizedExpression(inner) => return self.number(&inner.expression),
            Expression::TSNonNullExpression(inner) => return self.number(&inner.expression),
            Expression::TSSatisfiesExpression(inner) => return self.number(&inner.expression),
            Expression::TSAsExpression(cast) => {
                let is_const = type_name(&cast.type_annotation).is_some_and(|name| name == "const");
                return if is_const {
                    self.number(&cast.expression)
                } else {
                    self.types.number(&cast.type_annotation, 0)
                };
            }
            _ => {}
        }
        if let Some(number) = self.known(expression) {
            return number;
        }
        match expression {
            Expression::NumericLiteral(_) => Number::Static,
            Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_) => Number::Never,
            Expression::Identifier(id) if id.name == "undefined" => Number::Never,
            Expression::Identifier(id) => {
                self.lookup(&id.name).map_or(Number::Unknown, |b| b.number)
            }
            Expression::StaticMemberExpression(member) => self.member(member),
            Expression::ComputedMemberExpression(member) => self.selected(&member.object),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => self.member(member),
                ChainElement::ComputedMemberExpression(member) => self.selected(&member.object),
                ChainElement::CallExpression(call) => self.call(call),
                _ => Number::Unknown,
            },
            Expression::ConditionalExpression(value) => {
                let test = self.type_test(&value.test);
                let (text, yes, no) = test.unwrap_or_default();
                let yes = self.within(&text, yes, |this| this.number(&value.consequent));
                let no = self.within(&text, no, |this| this.number(&value.alternate));
                yes.or(no)
            }
            Expression::LogicalExpression(value) if value.operator.is_and() => {
                let (text, yes, _) = self.type_test(&value.left).unwrap_or_default();
                self.within(&text, yes, |this| this.number(&value.right))
            }
            Expression::LogicalExpression(value) => {
                self.number(&value.left).or(self.number(&value.right))
            }
            Expression::UnaryExpression(unary) => match unary.operator {
                UnaryOperator::UnaryNegation if self.number(&unary.argument) == Number::Static => {
                    Number::Static
                }
                UnaryOperator::UnaryNegation
                | UnaryOperator::UnaryPlus
                | UnaryOperator::BitwiseNot => Number::May,
                _ => Number::Never,
            },
            Expression::BinaryExpression(binary) => {
                let sides = (self.number(&binary.left), self.number(&binary.right));
                match binary.operator {
                    _ if sides == (Number::Static, Number::Static) => Number::Static,
                    // Adding to a string is a string.
                    BinaryOperator::Addition => match sides {
                        (Number::Never, _) | (_, Number::Never) => Number::Never,
                        (Number::Unknown, _) | (_, Number::Unknown) => Number::Unknown,
                        _ => Number::May,
                    },
                    BinaryOperator::Subtraction
                    | BinaryOperator::Multiplication
                    | BinaryOperator::Division
                    | BinaryOperator::Remainder
                    | BinaryOperator::Exponential => Number::May,
                    _ => Number::Never,
                }
            }
            Expression::ArrayExpression(array) => array
                .elements
                .iter()
                .filter_map(|item| item.as_expression())
                .fold(Number::Never, |found, item| found.or(self.number(item))),
            Expression::CallExpression(call) => self.call(call),
            _ => Number::Unknown,
        }
    }

    /// `object.name`, from the object's type or literal.
    fn member(&self, member: &StaticMemberExpression<'_>) -> Number {
        if member.property.name == "length" {
            return Number::May;
        }
        let Expression::Identifier(object) = member.object.get_inner_expression() else {
            return Number::Unknown;
        };
        self.lookup(&object.name)
            .and_then(|binding| binding.shape.as_ref()?.get(member.property.name.as_str()))
            .copied()
            .unwrap_or(Number::Unknown)
    }

    /// `{ sm: '32px', md: '36px' }[size]`: one of the values written there.
    fn selected(&mut self, object: &Expression<'_>) -> Number {
        match object.get_inner_expression() {
            Expression::ObjectExpression(object) => {
                object
                    .properties
                    .iter()
                    .fold(Number::Never, |found, property| {
                        found.or(match property {
                            ObjectPropertyKind::ObjectProperty(property) => {
                                self.number(&property.value)
                            }
                            ObjectPropertyKind::MethodProperty(_)
                            | ObjectPropertyKind::SpreadProperty(_) => Number::Unknown,
                        })
                    })
            }
            Expression::ArrayExpression(_) => self.number(object),
            Expression::Identifier(id) => self
                .lookup(&id.name)
                .and_then(|binding| binding.shape.as_ref())
                .filter(|shape| !shape.is_empty() && !shape.contains_key("()"))
                .map_or(Number::Unknown, |shape| {
                    shape
                        .values()
                        .fold(Number::Never, |found, number| found.or(*number))
                }),
            _ => Number::Unknown,
        }
    }

    fn call(&self, call: &CallExpression<'_>) -> Number {
        match call.callee.get_inner_expression() {
            Expression::Identifier(id) => match id.name.as_str() {
                "String" => Number::Never,
                "Number" | "parseInt" | "parseFloat" => Number::May,
                name => self
                    .lookup(name)
                    .and_then(|binding| binding.shape.as_ref()?.get("()"))
                    .copied()
                    .unwrap_or(Number::Unknown),
            },
            Expression::StaticMemberExpression(member) => {
                if matches!(&member.object, Expression::Identifier(id) if id.name == "Math") {
                    return Number::May;
                }
                match member.property.name.as_str() {
                    "toString" | "toFixed" | "toPrecision" | "join" | "concat" | "trim"
                    | "replace" | "replaceAll" | "padStart" | "padEnd" | "toLowerCase"
                    | "toUpperCase" => Number::Never,
                    _ => Number::Unknown,
                }
            }
            _ => Number::Unknown,
        }
    }

    /// What calling a function gives, kept in its shape as `()`.
    fn returns(&mut self, value: &Expression<'_>) -> Option<Shape> {
        let Expression::ArrowFunctionExpression(arrow) = value.get_inner_expression() else {
            return None;
        };
        let number = if let Some(annotation) = &arrow.return_type {
            self.types.number(&annotation.type_annotation, 0)
        } else if let Some(body) = arrow.body.as_expression() {
            self.scopes.push(BTreeMap::new());
            self.parameters(&arrow.params);
            let number = self.number(body).at_runtime();
            self.scopes.pop();
            number
        } else {
            Number::Unknown
        };
        Some([("()".to_owned(), number)].into())
    }

    fn declarator(&mut self, node: &VariableDeclarator<'_>) {
        let annotation = self.annotated(node.type_annotation.as_deref());
        // `const [width, setWidth] = useState(0)`
        if let (BindingPattern::ArrayPattern(pattern), Some(Expression::CallExpression(call))) =
            (&node.id, node.init.as_ref().map(|init| init.get_inner_expression()))
            && matches!(&call.callee, Expression::Identifier(id) if id.name == "useState")
            && let Some(state) = pattern.elements.first().and_then(|item| item.as_binding_pattern())
        {
            let binding = call
                .type_arguments
                .as_ref()
                .and_then(|types| types.params.first())
                .map(|ty| self.types.binding(ty))
                .unwrap_or_else(|| Binding {
                    number: call
                        .arguments
                        .first()
                        .and_then(|item| item.as_expression())
                        .map_or(Number::Unknown, |init| match self.number(init) {
                            // The state later holds what the setter is given.
                            Number::Never => match init.get_inner_expression() {
                                Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => {
                                    Number::Never
                                }
                                _ => Number::Unknown,
                            },
                            number => number.at_runtime(),
                        }),
                    shape: None,
                });
            self.bind(state, binding);
            return;
        }
        let value = annotation.unwrap_or_else(|| {
            let Some(init) = &node.init else {
                return UNKNOWN;
            };
            let object = match init.get_inner_expression() {
                Expression::ObjectExpression(object) => Some(object),
                _ => None,
            };
            let shape = match object {
                Some(object) => Some(
                    object
                        .properties
                        .iter()
                        .filter_map(|property| match property {
                            ObjectPropertyKind::ObjectProperty(property) => Some((
                                property.key.key_text()?.into_owned(),
                                self.number(&property.value),
                            )),
                            ObjectPropertyKind::MethodProperty(_)
                            | ObjectPropertyKind::SpreadProperty(_) => None,
                        })
                        .collect(),
                ),
                None => match init.get_inner_expression() {
                    Expression::Identifier(id) => {
                        self.lookup(&id.name).and_then(|binding| binding.shape.clone())
                    }
                    _ => self.returns(init),
                },
            };
            let mut number = self.number(init);
            let rewritten = matches!(&node.id, BindingPattern::BindingIdentifier(id)
                if self.assigned.contains(id.name.as_str()));
            if rewritten {
                number = number.at_runtime().or(Number::Unknown);
            }
            Binding { number, shape }
        });
        self.bind(&node.id, value);
    }

    fn is_primitive(&self, tag: &str) -> bool {
        !self.foreign.contains(tag)
            && (self.primitives.contains(tag)
                || DEVUP_PRIMITIVE_ELEMENTS.contains(&tag)
                || tag == "VStack")
    }

    fn check(&mut self, name: &str, value: &Expression<'_>, span: Span) {
        if let Expression::ObjectExpression(object) = value.get_inner_expression() {
            if name.starts_with('_') || name == "selectors" || name.contains('&') {
                for property in &object.properties {
                    if let ObjectPropertyKind::ObjectProperty(property) = property
                        && let Some(name) = property.key.key_text()
                    {
                        self.check(&name, &property.value, property.span);
                    }
                }
            }
            return;
        }
        if !is_length_like_prop(name) || UNITLESS.contains(&name) {
            return;
        }
        let severity = match self.number(value) {
            Number::May => Severity::Warning,
            Number::Unknown => Severity::Info,
            Number::Never | Number::Static => return,
        };
        let mut finding = site::violation(
            self.source,
            span,
            RULE,
            severity,
            String::new(),
            "Pass a string with its unit, `${value}px`: prop={typeof value === 'number' ? `${value}px` : value}. Keep the number only where 4px steps are meant.",
        );
        finding
            .context
            .insert("prop".into(), serde_json::json!(name));
        describe(&mut finding, None);
        self.findings.push(finding);
    }
}

/// The @devup-ui/react a source is built with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    /// Whether the package has the runtime scale the build calls.
    pub scales: bool,
}

/// Words a finding for the version that will read the number.
pub fn describe(finding: &mut Violation, installed: Option<&Installed>) {
    if finding.rule != RULE {
        return;
    }
    let prop = finding
        .context
        .get("prop")
        .and_then(|prop| prop.as_str())
        .unwrap_or_default()
        .to_owned();
    let value = if finding.severity == Severity::Warning {
        "a value that may be a number at runtime"
    } else {
        "a value whose type this source does not show; if it is a number at runtime"
    };
    let reads = match installed {
        Some(package) if package.scales => format!(
            "@devup-ui/react {} reads a runtime number as units of 4px, so 240 becomes 960px",
            package.version
        ),
        Some(package) => format!(
            "@devup-ui/react {} writes a runtime number without a unit, which is no CSS length, and 1.1.1 and later read it as units of 4px, so 240 becomes 960px",
            package.version
        ),
        None => "@devup-ui/react 1.1.1 and later read a runtime number as units of 4px, so 240 becomes 960px".into(),
    };
    let joint = if finding.severity == Severity::Warning {
        "; "
    } else {
        ", "
    };
    finding.message = format!("{prop} is given {value}{joint}{reads}.");
    if let Some(package) = installed {
        finding.context.insert(
            "devupUiVersion".into(),
            serde_json::json!(package.version),
        );
    }
}

impl<'a> Visit<'a> for Collector<'_, '_, '_> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        match kind {
            AstKind::Function(function) => {
                self.scopes.push(BTreeMap::new());
                self.parameters(&function.params);
            }
            AstKind::ArrowFunctionExpression(arrow) => {
                self.scopes.push(BTreeMap::new());
                self.parameters(&arrow.params);
            }
            _ => {}
        }
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        if matches!(
            kind,
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
        ) {
            self.scopes.pop();
        }
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator<'a>) {
        self.declarator(node);
        walk::walk_variable_declarator(self, node);
    }

    fn visit_conditional_expression(&mut self, node: &ConditionalExpression<'a>) {
        let (text, yes, no) = self.type_test(&node.test).unwrap_or_default();
        self.visit_expression(&node.test);
        self.within(&text, yes, |this| this.visit_expression(&node.consequent));
        self.within(&text, no, |this| this.visit_expression(&node.alternate));
    }

    fn visit_logical_expression(&mut self, node: &LogicalExpression<'a>) {
        let test = node
            .operator
            .is_and()
            .then(|| self.type_test(&node.left))
            .flatten();
        let (text, yes, _) = test.unwrap_or_default();
        self.visit_expression(&node.left);
        self.within(&text, yes, |this| this.visit_expression(&node.right));
    }

    fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
        let tag = self.text(opening.name.span()).to_owned();
        if self.is_primitive(&tag) {
            for item in &opening.attributes {
                if let JSXAttributeItem::Attribute(attribute) = item
                    && let JSXAttributeName::Identifier(name) = &attribute.name
                    && let Some(JSXAttributeValue::ExpressionContainer(container)) = &attribute.value
                    && let Some(value) = container.expression.as_expression()
                {
                    self.check(&name.name, value, attribute.span);
                }
            }
        }
        walk::walk_jsx_opening_element(self, opening);
    }
}

/// Names a source assigns to after declaring them, and what it imports.
#[derive(Default)]
struct Names {
    assigned: BTreeSet<String>,
    primitives: BTreeSet<String>,
    foreign: BTreeSet<String>,
}

impl<'a> Visit<'a> for Names {
    fn visit_assignment_expression(&mut self, node: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &node.left {
            self.assigned.insert(id.name.to_string());
        }
        walk::walk_assignment_expression(self, node);
    }

    fn visit_import_declaration(&mut self, node: &ImportDeclaration<'a>) {
        let names = if node.source.value == "@devup-ui/react" {
            &mut self.primitives
        } else {
            &mut self.foreign
        };
        for specifier in node.specifiers.iter().flatten() {
            names.insert(specifier.local().name.to_string());
        }
    }
}

pub(super) fn findings(source: &str) -> Vec<Violation> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Vec::new();
    }
    let mut names = Names::default();
    names.visit_program(&parsed.program);
    let mut collector = Collector {
        source,
        types: Types::collect(&parsed.program),
        primitives: names.primitives,
        foreign: names.foreign,
        assigned: names.assigned,
        scopes: vec![BTreeMap::new()],
        narrowed: Vec::new(),
        findings: Vec::new(),
    };
    // A component may read a constant or helper declared below it.
    for statement in &parsed.program.body {
        let variables = match statement {
            Statement::VariableDeclaration(variables) => Some(variables),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(variables) => Some(variables),
                _ => None,
            },
            _ => None,
        };
        for declarator in variables.into_iter().flat_map(|v| &v.declarations) {
            collector.declarator(declarator);
        }
        let function = match statement {
            Statement::FunctionDeclaration(function) => Some(function),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::FunctionDeclaration(function) => Some(function),
                _ => None,
            },
            _ => None,
        };
        if let Some(function) = function
            && let (Some(id), Some(returns)) = (&function.id, &function.return_type)
        {
            let number = collector.types.number(&returns.type_annotation, 0);
            collector.declare(
                &id.name,
                Binding {
                    number: Number::Never,
                    shape: Some([("()".to_owned(), number)].into()),
                },
            );
        }
    }
    collector.visit_program(&parsed.program);
    collector.findings
}
