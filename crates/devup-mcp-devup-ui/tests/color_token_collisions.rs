//! A catalog whose colour groups share numeric steps — `gold/200`,
//! `line/200`, `red/200`, `ink/700`, `green/700` — used to collapse to `_200`
//! and `_700`: one token for several colours in the code, one value for it
//! in `devup.json`, and source-map entries naming variables the node never
//! bound. The export has to be committable as it comes: every token unique,
//! the theme and the code agreeing on each one, and every variable mapping
//! proven by the node's own binding — including a button instance whose
//! label binds a different variable from the button itself.

use std::collections::{BTreeMap, BTreeSet};

use devup_mcp_devup_ui::codegen::{CodegenOptions, generate_component};
use devup_mcp_devup_ui::theme::{
    ThemeScope, generate_devup_json, variable_snapshot_from_result, variable_token_names,
};
use devup_mcp_devup_ui::ui_validate::token_bindings::{TokenBinding, token_binding_findings};
use devup_mcp_figma::{Snapshot, SnapshotChunk, UpstreamResult, merge_chunks};
use serde_json::{Value, json};

fn rgb(r: f64, g: f64, b: f64) -> Value {
    json!({"r": r, "g": g, "b": b, "a": 1})
}

fn variables() -> UpstreamResult {
    let color = |id: &str, name: &str, value: Value| {
        json!({"id": id, "name": name, "resolvedType": "COLOR",
               "variableCollectionId": "c", "valuesByMode": {"m": value}})
    };
    UpstreamResult {
        raw: json!({
            "collections": [
                {"id": "c", "name": "Colors", "defaultModeId": "m",
                 "modes": [{"modeId": "m", "name": "Mode 1"}]}
            ],
            "variables": [
                color("VariableID:15:14", "red/200", rgb(1.0, 0.8, 0.8)),
                color("VariableID:15:18", "gold/200", rgb(1.0, 0.9, 0.5)),
                color("VariableID:15:22", "line/200", rgb(0.9, 0.9, 0.9)),
                color("VariableID:15:30", "green/700", rgb(0.1, 0.5, 0.2)),
                color("VariableID:15:31", "ink/700", rgb(0.2, 0.2, 0.2)),
                color("VariableID:15:40", "green/50", rgb(0.9, 1.0, 0.9)),
                color("VariableID:15:41", "gold/50", rgb(1.0, 1.0, 0.9))
            ],
            "styles": [],
            "usedVariableIds": ["VariableID:15:22", "VariableID:15:30", "VariableID:15:31", "VariableID:15:18"],
            "usedRemoteVariables": [],
            "localComplete": true,
            "usedRemoteComplete": true
        }),
    }
}

fn paint(id: &str, color: Value) -> Value {
    json!([{"type": "SOLID", "visible": true, "color": color,
            "boundVariables": {"color": {"type": "VARIABLE_ALIAS", "id": id}}}])
}

fn snapshot() -> Snapshot {
    let node = |id: &str, kind: &str, fields: Value| json!({"id": id, "type": kind, "extra": {}, "fieldErrors": {}, "fields": fields});
    let chunk: SnapshotChunk = serde_json::from_value(json!({
        "fileKey": "file-key",
        "version": "1",
        "rootIds": ["15:399"],
        "nodes": [
            node("15:399", "FRAME", json!({
                "name": "Card", "childrenIds": ["15:400", "15:410", "15:420"],
                "layoutMode": "VERTICAL", "itemSpacing": 12,
                "layoutSizingHorizontal": "FIXED", "layoutSizingVertical": "HUG",
                "width": 320, "height": 160, "strokeWeight": 1, "strokeAlign": "INSIDE",
                "fills": [],
                "strokes": paint("VariableID:15:22", rgb(0.9, 0.9, 0.9))
            })),
            // A notice: gold/200, and nothing else in the card is gold.
            node("15:400", "FRAME", json!({
                "name": "Notice", "parentId": "15:399", "childrenIds": [],
                "layoutMode": "HORIZONTAL",
                "layoutSizingHorizontal": "FILL", "layoutSizingVertical": "FIXED",
                "width": 320, "height": 40,
                "fills": paint("VariableID:15:18", rgb(1.0, 0.9, 0.5))
            })),
            // A button instance painted green/700 whose label is ink/700.
            node("15:410", "INSTANCE", json!({
                "name": "Button", "parentId": "15:399", "childrenIds": ["15:411"],
                "layoutMode": "HORIZONTAL", "paddingLeft": 16, "paddingRight": 16,
                "paddingTop": 8, "paddingBottom": 8,
                "layoutSizingHorizontal": "HUG", "layoutSizingVertical": "HUG",
                "width": 100, "height": 40,
                "fills": paint("VariableID:15:30", rgb(0.1, 0.5, 0.2))
            })),
            node("15:411", "TEXT", json!({
                "name": "Label", "parentId": "15:410", "childrenIds": [],
                "characters": "Apply", "textAutoResize": "WIDTH_AND_HEIGHT",
                "layoutSizingHorizontal": "HUG", "layoutSizingVertical": "HUG",
                "width": 68, "height": 24,
                "fills": paint("VariableID:15:31", rgb(0.2, 0.2, 0.2)),
                "styledTextSegments": [{
                    "characters": "Apply",
                    "fontName": {"family": "Pretendard", "style": "Bold"},
                    "fontSize": 16, "fontWeight": 700,
                    "lineHeight": {"unit": "PIXELS", "value": 24},
                    "fills": paint("VariableID:15:31", rgb(0.2, 0.2, 0.2))
                }]
            })),
            // An icon beside a label in a row that fits as drawn.
            node("15:420", "FRAME", json!({
                "name": "Row", "parentId": "15:399", "childrenIds": ["15:421", "15:422"],
                "layoutMode": "HORIZONTAL", "itemSpacing": 8,
                "layoutSizingHorizontal": "FILL", "layoutSizingVertical": "HUG",
                "width": 320, "height": 24, "fills": []
            })),
            node("15:421", "VECTOR", json!({
                "name": "Icon", "parentId": "15:420", "childrenIds": [],
                "layoutSizingHorizontal": "FIXED", "layoutSizingVertical": "FIXED",
                "width": 24, "height": 24,
                "fills": paint("VariableID:15:30", rgb(0.1, 0.5, 0.2))
            })),
            node("15:422", "TEXT", json!({
                "name": "Caption", "parentId": "15:420", "childrenIds": [],
                "characters": "Short label", "textAutoResize": "HEIGHT",
                "layoutSizingHorizontal": "FILL", "layoutSizingVertical": "HUG",
                "width": 288, "height": 20,
                "fills": paint("VariableID:15:31", rgb(0.2, 0.2, 0.2)),
                "styledTextSegments": [{
                    "characters": "Short label",
                    "fontName": {"family": "Pretendard", "style": "Regular"},
                    "fontSize": 14, "fontWeight": 400,
                    "lineHeight": {"unit": "PIXELS", "value": 20},
                    "fills": paint("VariableID:15:31", rgb(0.2, 0.2, 0.2))
                }]
            }))
        ],
        "diagnostics": []
    }))
    .expect("synthetic snapshot");
    merge_chunks(vec![chunk]).expect("snapshot")
}

fn options() -> CodegenOptions {
    CodegenOptions {
        include_diagnostics: true,
        inline_instances: true,
        ..CodegenOptions::default()
    }
    .with_resource_results(Some(&variables()), None)
}

#[test]
fn colour_groups_sharing_a_step_get_unique_names_in_theme_and_code() {
    let catalog = variable_snapshot_from_result(&variables()).expect("catalog");
    let names = variable_token_names(&catalog);
    assert_eq!(names["VariableID:15:14"], "red200");
    assert_eq!(names["VariableID:15:18"], "gold200");
    assert_eq!(names["VariableID:15:22"], "line200");
    assert_eq!(names["VariableID:15:30"], "green700");
    assert_eq!(names["VariableID:15:31"], "ink700");
    assert_eq!(names["VariableID:15:40"], "green50");
    assert_eq!(names["VariableID:15:41"], "gold50");

    for scope in [ThemeScope::File, ThemeScope::Node] {
        let theme = generate_devup_json(&catalog, scope).expect("theme");
        assert!(theme.conflicts.is_empty(), "{:?}", theme.conflicts);
        let json: Value = serde_json::from_str(&theme.json).expect("devup.json");
        let colors = json["theme"]["colors"]
            .as_object()
            .and_then(|themes| themes.values().next())
            .and_then(Value::as_object)
            .expect("one colour theme");
        assert!(
            colors.keys().all(|token| !token.starts_with('_')),
            "{colors:?}"
        );
        // One name, one variable id.
        let mut by_token = BTreeMap::<String, BTreeSet<String>>::new();
        for entry in &theme.source_map.entries {
            if let (Some(pointer), Some(id)) = (&entry.json_pointer, &entry.variable_id) {
                by_token
                    .entry(pointer.rsplit('/').next().unwrap().to_owned())
                    .or_default()
                    .insert(id.clone());
            }
        }
        assert!(!by_token.is_empty());
        assert!(by_token.values().all(|ids| ids.len() == 1), "{by_token:?}");
    }

    let output = generate_component(&snapshot(), "15:399", &options()).expect("codegen");
    assert!(output.tsx.contains("$line200"), "{}", output.tsx);
    assert!(output.tsx.contains("$gold200"), "{}", output.tsx);
    assert!(output.tsx.contains("$green700"), "{}", output.tsx);
    assert!(output.tsx.contains("$ink700"), "{}", output.tsx);
    assert!(!output.tsx.contains("$_"), "{}", output.tsx);
    assert!(!output.tsx.contains("$red200"), "{}", output.tsx);
}

#[test]
fn every_source_map_variable_is_the_one_the_node_binds() {
    let snapshot = snapshot();
    let output = generate_component(&snapshot, "15:399", &options()).expect("codegen");
    let bound = |node_id: &str| -> BTreeSet<String> {
        fn scan(value: &Value, ids: &mut BTreeSet<String>) {
            match value {
                Value::Object(object) => {
                    if object.get("type").and_then(Value::as_str) == Some("VARIABLE_ALIAS")
                        && let Some(id) = object.get("id").and_then(Value::as_str)
                    {
                        ids.insert(id.to_owned());
                    }
                    object.values().for_each(|value| scan(value, ids));
                }
                Value::Array(values) => values.iter().for_each(|value| scan(value, ids)),
                _ => {}
            }
        }
        let mut ids = BTreeSet::new();
        for value in snapshot.nodes[node_id].fields.values() {
            scan(value, &mut ids);
        }
        ids
    };
    let mapped = output
        .source_map
        .entries
        .iter()
        .filter_map(|entry| Some((entry.node_id.clone()?, entry.variable_id.clone()?)))
        .collect::<Vec<_>>();
    assert!(!mapped.is_empty());
    for (node_id, variable_id) in &mapped {
        assert!(
            bound(node_id).contains(variable_id),
            "{node_id} does not bind {variable_id}: {mapped:?}"
        );
    }
    // The card's own stroke is line/200, and only line/200.
    let card_stroke = mapped
        .iter()
        .filter(|(node_id, _)| node_id == "15:399")
        .map(|(_, id)| id.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(card_stroke, BTreeSet::from(["VariableID:15:22"]));
    // The button keeps green/700; its label's ink/700 is the label's.
    let button = mapped
        .iter()
        .filter(|(node_id, _)| node_id == "15:410")
        .map(|(_, id)| id.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(button, BTreeSet::from(["VariableID:15:30"]));
    assert!(mapped.contains(&("15:411".into(), "VariableID:15:31".into())));
    assert_eq!(output.fidelity_report.unverified_variable_entries, 0);
    assert!(
        output.fidelity_report.variables.complete(),
        "{:?}",
        output.fidelity_report.variables
    );
}

#[test]
fn a_fixed_icon_in_a_row_never_shrinks() {
    let output = generate_component(&snapshot(), "15:399", &options()).expect("codegen");
    let start = output
        .tsx
        .find("boxSize=\"24px\"")
        .unwrap_or_else(|| panic!("icon: {}", output.tsx));
    let open = output.tsx[..start].rfind('<').expect("icon opening");
    let close = start + output.tsx[start..].find('>').expect("icon end");
    let icon = &output.tsx[open..close];
    assert!(icon.contains("flexShrink=\"0\""), "{}", output.tsx);
    // The label beside it may shrink; only the fixed asset is held.
    let label = &output.tsx[close..];
    let label = &label[..label.find("Short label").expect("label")];
    assert!(!label.contains("flexShrink"), "{}", output.tsx);
}

#[test]
fn a_token_swapped_after_export_is_a_validation_error() {
    let output = generate_component(&snapshot(), "15:399", &options()).expect("codegen");
    let bindings = output
        .source_map
        .entries
        .iter()
        .filter(|entry| entry.resolution == "variable-token")
        .filter_map(|entry| {
            Some(TokenBinding {
                element_index: entry.element_index?,
                node_id: entry.node_id.clone(),
                property: entry.property.clone(),
                generated_property: entry.generated_property.clone()?,
                variable_id: entry.variable_id.clone()?,
            })
        })
        .collect::<Vec<_>>();
    assert!(!bindings.is_empty());
    assert!(token_binding_findings(&output.tsx, &bindings).is_empty());
    // The post-processing that turned a grey border yellow.
    let swapped = output.tsx.replacen("$line200", "$gold200", 1);
    let findings = token_binding_findings(&swapped, &bindings);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].context["figmaBindings"][0]["variableId"],
        "VariableID:15:22"
    );
    // And the one that turned a green button grey.
    let swapped = output.tsx.replacen("$green700", "$ink700", 1);
    assert_eq!(token_binding_findings(&swapped, &bindings).len(), 1);
}
