//! JavaScript strings as Rust text.
//!
//! A JavaScript string may hold half of a surrogate pair, which UTF-8 cannot,
//! so oxc hands string values and property names over as types of their own.
//! Everything here compares and reports text, so they are turned into text in
//! this one place. The rare string UTF-8 cannot hold is written with the half
//! escaped (`\ud83d`) instead of being dropped.

use std::borrow::Cow;

use oxc_ast::{StaticPropertyName, ast::PropertyKey};
use oxc_str::JSStr;

pub trait ScriptText<'a> {
    fn text(self) -> Cow<'a, str>;
}

impl<'a> ScriptText<'a> for JSStr<'a> {
    fn text(self) -> Cow<'a, str> {
        match self.as_str() {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(self.display().to_string()),
        }
    }
}

impl<'a> ScriptText<'a> for StaticPropertyName<'a> {
    fn text(self) -> Cow<'a, str> {
        match self {
            Self::Borrowed(name) => name.text(),
            Self::Owned(name) => Cow::Owned(name.into_string()),
        }
    }
}

pub trait KeyText<'a> {
    /// The key's name when the source spells it out: `a`, `"a"` or `["a"]`.
    fn key_text(&self) -> Option<Cow<'a, str>>;
}

impl<'a> KeyText<'a> for PropertyKey<'a> {
    fn key_text(&self) -> Option<Cow<'a, str>> {
        self.static_name().map(ScriptText::text)
    }
}

#[cfg(test)]
mod tests {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{Expression, ObjectPropertyKind, Statement};
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    use super::*;

    /// Each key and string value of the one object in `source`.
    fn entries(source: &str) -> Vec<(Option<String>, String)> {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        let Some(Statement::ExpressionStatement(statement)) = parsed.program.body.first() else {
            panic!("one expression: {source}");
        };
        let Expression::ObjectExpression(object) = statement.expression.get_inner_expression()
        else {
            panic!("one object: {source}");
        };
        let entry = |property: &ObjectPropertyKind<'_>| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                panic!("a value: {source}");
            };
            let Expression::StringLiteral(value) = &property.value else {
                panic!("a string: {source}");
            };
            (
                property.key.key_text().map(Cow::into_owned),
                value.value.text().into_owned(),
            )
        };
        object.properties.iter().map(entry).collect()
    }

    #[test]
    fn every_spelled_out_key_has_its_name() {
        let names = entries(r#"({ a: "1", "&:hover": "2", ["b"]: "3", 4: "4", [c]: "5" })"#);
        let names: Vec<_> = names.iter().map(|(name, _)| name.as_deref()).collect();
        assert_eq!(
            names,
            [Some("a"), Some("&:hover"), Some("b"), Some("4"), None]
        );
    }

    #[test]
    fn half_a_surrogate_pair_is_escaped_instead_of_dropped() {
        let found = entries(r#"({ whole: "\ud83d\ude00", "\ud83d": "x\ud83dy" })"#);
        assert_eq!(found[0].1, "😀");
        assert_eq!(found[1], (Some("\\ud83d".into()), "x\\ud83dy".into()));
    }
}
