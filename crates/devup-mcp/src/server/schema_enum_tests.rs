//! A schema that says a field may be null, or defaults it to null, has to list
//! null among the allowed values too. `enum` applies on top of `type`, so a
//! client that fills in defaults before validating had every export refused.

use super::*;

/// Every schema object that allows null, or has a default, that its own
/// `enum` leaves out.
fn contradictions(schema: &Value, path: &str, found: &mut Vec<String>) {
    match schema {
        Value::Object(object) => {
            if let Some(Value::Array(allowed)) = object.get("enum") {
                let nullable = match object.get("type") {
                    Some(Value::Array(kinds)) => kinds.contains(&json!("null")),
                    kind => kind == Some(&json!("null")),
                };
                if nullable && !allowed.contains(&Value::Null) {
                    found.push(format!("{path}: null"));
                }
                if let Some(default) = object.get("default")
                    && !allowed.contains(default)
                {
                    found.push(format!("{path}: default {default}"));
                }
            }
            for (key, child) in object {
                contradictions(child, &format!("{path}.{key}"), found);
            }
        }
        Value::Array(children) => {
            for (index, child) in children.iter().enumerate() {
                contradictions(child, &format!("{path}.{index}"), found);
            }
        }
        _ => {}
    }
}

#[test]
fn enums_list_every_value_their_field_takes() {
    let mut found = Vec::new();
    for tool in DevupServer::tool_router().list_all() {
        let schema = Value::Object(tool.input_schema.as_ref().clone());
        contradictions(&schema, &tool.name, &mut found);
    }
    assert!(found.is_empty(), "{found:#?}");
}
