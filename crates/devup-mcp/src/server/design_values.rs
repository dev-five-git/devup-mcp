//! `devup_ui_validate` designValues: one Figma node after another, property by
//! property, against what the browser computed and what the source writes.
//!
//! A screen moved onto shared components keeps no exported element to join on,
//! so token and structure checks passed while a gap, a missing border and an
//! inherited letter-spacing differed from the design. Values come from the
//! cached snapshot and from the caller's browser; this server opens neither.
//! Spacing is the distance to the previous sibling, so one shifted block is one
//! difference and not one per block after it. A node or property nobody
//! measured is unverified, never a match.
use std::collections::{BTreeMap, BTreeSet};

use devup_mcp_devup_ui::{
    codegen::{CodegenOptions, generate_component},
    theme::ProjectTheme,
    ui_validate::{
        Severity, Violation,
        design_tokens::{TokenKind, TokenScope, compare_tokens},
    },
};
use devup_mcp_figma::{CollectedPayload, RawNode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::verification_matrix::{
    Prop, compare_props, design_from_snapshot, normalize_state, solid_paint,
};

/// Runs in the page: `page.evaluate(collector, targets)`.
pub(super) const COLLECTOR: &str = include_str!("text/design-values-collector.js");

/// Figma nodes compared with the implementation, property by property.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(extend("additionalProperties" = serde_json::json!({"not": {}})))]
pub struct DesignValuesInput {
    /// The devup_figma_export artifact holding the nodes.
    pub artifact_id: String,
    /// The node whose visible descendants must all be measured; defaults to the exported node. Used only with measured.
    #[serde(default)]
    pub root_node_id: Option<String>,
    /// Compare the icon paths and colour, typography and spacing tokens each node exports with those its source uses.
    #[serde(default)]
    #[schemars(length(max = 100))]
    pub tokens: Vec<DesignTokenCheck>,
    /// Browser values per node, as returned by designValues.collector.
    #[serde(default)]
    #[schemars(length(max = 2000))]
    pub measured: Vec<MeasuredNode>,
    /// Intended differences. They are listed as accepted, with the reason.
    #[serde(default)]
    #[schemars(length(max = 500))]
    pub exceptions: Vec<DesignException>,
    /// Size and spacing tolerance in CSS px, default 0.5. Letter-spacing is always held to 0.05.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 8.0))]
    pub tolerance_px: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(extend("additionalProperties" = serde_json::json!({"not": {}})))]
pub struct DesignTokenCheck {
    pub node_id: String,
    /// The supplied or read source that implements the node; may be omitted with a single source.
    #[serde(default)]
    pub path: Option<String>,
    /// The function or const component inside that source. Without component or line the whole source is searched, and values the node does not have are not reported.
    #[serde(default)]
    pub component: Option<String>,
    /// 1-based line in the opening tag of the element that draws the node, for a part of a larger component.
    #[serde(default)]
    pub line: Option<usize>,
    /// The state this node draws: default, hover, active, focus, disabled, selected, open.
    #[serde(default)]
    pub state: Option<String>,
    /// Conditions of the source in this state, e.g. {"open": true}. An unresolved condition leaves its values unverified.
    #[serde(default)]
    pub conditions: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(extend("additionalProperties" = serde_json::json!({"not": {}})))]
pub struct MeasuredNode {
    pub node_id: String,
    #[serde(default)]
    pub state: Option<String>,
    /// How many elements the selector matched; anything but 1 is unverified.
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default, rename = "box")]
    pub bounds: Option<MeasuredBox>,
    /// getComputedStyle values under their camelCase names, unchanged.
    #[serde(default)]
    pub style: BTreeMap<String, String>,
}

/// getBoundingClientRect in CSS px; one origin for every node.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(extend("additionalProperties" = serde_json::json!({"not": {}})))]
pub struct MeasuredBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schemars(extend("additionalProperties" = serde_json::json!({"not": {}})))]
pub struct DesignException {
    /// Every node when omitted.
    #[serde(default)]
    pub node_id: Option<String>,
    /// A reported property or token kind; "*" accepts the whole node, also when it is not measured.
    pub property: String,
    pub reason: String,
}

/// What the comparison adds to the tool's answer.
pub(super) struct DesignValues {
    pub result: Value,
    pub violations: Vec<Violation>,
}

struct Rows<'a> {
    payload: &'a CollectedPayload,
    exceptions: &'a [DesignException],
    used: BTreeSet<usize>,
    compared: usize,
    differences: Vec<Value>,
    unverified: Vec<Value>,
    accepted: Vec<Value>,
    violations: Vec<Violation>,
}

impl Rows<'_> {
    fn name(&self, id: &str) -> String {
        self.payload
            .snapshot
            .nodes
            .get(id)
            .and_then(|node| node.typed_view().name())
            .unwrap_or(id)
            .to_owned()
    }

    fn exception(&mut self, ids: &[&str], properties: &[&str]) -> Option<String> {
        let at = self.exceptions.iter().position(|item| {
            item.node_id
                .as_deref()
                .is_none_or(|node| ids.contains(&node))
                && (properties.contains(&item.property.as_str())
                    || item.property == "*" && item.node_id.is_some())
        })?;
        self.used.insert(at);
        Some(self.exceptions[at].reason.clone())
    }

    fn unverified(&mut self, id: &str, state: Option<&str>, property: Option<&str>, reason: &str) {
        let mut row = json!({"nodeId":id,"nodeName":self.name(id),"reason":reason});
        if let Some(state) = state {
            row["state"] = json!(state);
        }
        if let Some(property) = property {
            row["property"] = json!(property);
        }
        if let Some(reason) = self.exception(&[id], &[property.unwrap_or("*")]) {
            row["accepted"] = json!(reason);
            self.accepted.push(row);
        } else {
            self.unverified.push(row);
        }
    }
}

fn shown(node: &RawNode) -> bool {
    node.typed_view().bool("visible") != Some(false)
}

fn is_vector(node: &RawNode) -> bool {
    matches!(
        node.node_type.as_str(),
        "VECTOR" | "BOOLEAN_OPERATION" | "STAR" | "POLYGON"
    )
}

fn children<'a>(payload: &'a CollectedPayload, id: &str) -> Vec<&'a RawNode> {
    payload
        .snapshot
        .nodes
        .get(id)
        .into_iter()
        .flat_map(|node| node.typed_view().child_ids().collect::<Vec<_>>())
        .filter_map(|id| payload.snapshot.nodes.get(id))
        .filter(|node| shown(node))
        .collect()
}

/// A vector, or a wrapper of nothing but vectors: an icon is one asset. Its box
/// is compared here; its file and colour are the token comparison's, because a
/// page may draw it as an image or as a mask.
fn is_icon(payload: &CollectedPayload, node: &RawNode, depth: usize) -> bool {
    if is_vector(node) {
        return true;
    }
    let inner = children(payload, &node.id);
    depth < 64
        && !inner.is_empty()
        && inner
            .into_iter()
            .all(|child| is_icon(payload, child, depth + 1))
}

/// Every node a complete comparison has to measure, in design order.
fn required(payload: &CollectedPayload, root: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending = vec![root.to_owned()];
    while let Some(id) = pending.pop() {
        let Some(node) = payload.snapshot.nodes.get(&id) else {
            continue;
        };
        if !shown(node) || !seen.insert(id.clone()) {
            continue;
        }
        if !is_icon(payload, node, 0) {
            pending.extend(children(payload, &id).iter().rev().map(|n| n.id.clone()));
        }
        found.push(id);
    }
    found
}

fn design_box(node: &RawNode) -> Option<MeasuredBox> {
    let view = node.typed_view();
    let bounds = view.value("absoluteBoundingBox")?;
    Some(MeasuredBox {
        x: bounds["x"].as_f64()?,
        y: bounds["y"].as_f64()?,
        width: bounds["width"].as_f64()?,
        height: bounds["height"].as_f64()?,
    })
}

fn px(value: &str) -> Option<f64> {
    let value = value.trim();
    value.strip_suffix("px").unwrap_or(value).parse().ok()
}

const SIDES: [(&str, &str, &str, &str); 4] = [
    ("strokeTopWeight", "borderTopWidth", "borderTopColor", "borderTopStyle"),
    ("strokeRightWeight", "borderRightWidth", "borderRightColor", "borderRightStyle"),
    ("strokeBottomWeight", "borderBottomWidth", "borderBottomColor", "borderBottomStyle"),
    ("strokeLeftWeight", "borderLeftWidth", "borderLeftColor", "borderLeftStyle"),
];

type Props = BTreeMap<&'static str, Prop>;

/// What the design says and what the browser computed, under one set of names.
fn styles(payload: &CollectedPayload, node: &RawNode, measured: &MeasuredNode) -> (Props, Props) {
    let view = node.typed_view();
    let text = node.node_type == "TEXT";
    let style = |name: &str| measured.style.get(name).map(String::as_str);
    let mut design = design_from_snapshot(payload, &node.id);
    for name in ["x", "y", "borderWidth", "borderColor"] {
        design.remove(name);
    }
    // Glyph widths belong to the rasteriser, not to the code.
    if text || view.string("layoutSizingHorizontal") == Some("HUG") {
        design.remove("width");
    }
    if text {
        design.remove("height");
        design.remove("borderRadius");
        design.entry("letterSpacing").or_insert(Prop::Num(0.0));
    }
    let mut code = Props::new();
    if let Some(bounds) = measured.bounds {
        code.insert("width", Prop::Num(bounds.width));
        code.insert("height", Prop::Num(bounds.height));
    }
    if is_icon(payload, node, 0) {
        design.retain(|name, _| matches!(*name, "width" | "height"));
        return (design, code);
    }
    for name in ["color", "backgroundColor", "fontFamily"] {
        if let Some(value) = style(name) {
            code.insert(name, Prop::Text(value.to_owned()));
        }
    }
    for name in ["fontSize", "fontWeight", "lineHeight", "letterSpacing"] {
        let value = style(name).and_then(|value| match (name, value) {
            ("letterSpacing", "normal") => Some(0.0),
            _ => px(value),
        });
        if let Some(value) = value {
            code.insert(name, Prop::Num(value));
        }
    }
    if let Some(radius) = style("borderTopLeftRadius").and_then(px) {
        code.insert("borderRadius", Prop::Num(radius));
        // Any radius past half the short side draws the same pill.
        if let (Some(Prop::Num(drawn)), Some(bounds)) = (design.get("borderRadius"), measured.bounds) {
            let pill = bounds.width.min(bounds.height) / 2.0;
            if *drawn >= pill && radius >= pill {
                code.insert("borderRadius", Prop::Num(*drawn));
            }
        }
    }
    let stroke = solid_paint(view.value("strokes"));
    if node.node_type == "LINE" {
        // A line is written as a border or as a filled box one pixel high.
        for name in ["width", "height", "backgroundColor", "borderRadius"] {
            design.remove(name);
        }
        if let (Some(color), Some(weight)) = (stroke, view.number("strokeWeight")) {
            design.insert("lineWidth", Prop::Num(weight));
            design.insert("lineColor", Prop::Text(color));
        }
        let border = SIDES.iter().find_map(|(_, width, color, _)| {
            let width = style(width).and_then(px).filter(|width| *width > 0.0)?;
            Some((width, style(color)?))
        });
        let filled = measured
            .bounds
            .map(|bounds| bounds.width.min(bounds.height))
            .zip(style("backgroundColor"));
        if let Some((width, color)) = border.or(filled) {
            code.insert("lineWidth", Prop::Num(width));
            code.insert("lineColor", Prop::Text(color.to_owned()));
        }
        return (design, code);
    }
    if text || view.value("strokes").is_none() {
        return (design, code);
    }
    let dashed = view
        .value("dashPattern")
        .and_then(Value::as_array)
        .is_some_and(|pattern| !pattern.is_empty());
    let mut painted = false;
    for (field, width, color, line) in SIDES {
        let weight = stroke
            .as_ref()
            .and_then(|_| view.number(field).or_else(|| view.number("strokeWeight")))
            .unwrap_or(0.0);
        design.insert(width, Prop::Num(weight));
        let Some(actual) = style(width).and_then(px) else {
            continue;
        };
        code.insert(width, Prop::Num(actual));
        // A missing side is one difference, and equal sides are judged once.
        if weight > 0.0 && actual > 0.0 && !painted {
            painted = true;
            if let Some(stroke) = &stroke {
                design.insert(color, Prop::Text(stroke.clone()));
            }
            design.insert(
                line,
                Prop::Text(if dashed { "dashed" } else { "solid" }.to_owned()),
            );
            for name in [color, line] {
                if let Some(value) = style(name) {
                    code.insert(name, Prop::Text(value.to_owned()));
                }
            }
        }
    }
    (design, code)
}

/// The theme's name for the variable a paint binds, for the report.
fn token_of(payload: &CollectedPayload, node: &RawNode, property: &str) -> Option<String> {
    let field = match property {
        "color" | "backgroundColor" => "fills",
        _ if property.ends_with("Color") => "strokes",
        _ => return None,
    };
    let view = node.typed_view();
    let id = view
        .value("boundVariables")
        .and_then(|bound| bound[field][0]["id"].as_str())
        .or_else(|| {
            view.value(field)
                .and_then(|paints| paints[0]["boundVariables"]["color"]["id"].as_str())
        })?;
    let variables =
        devup_mcp_devup_ui::theme::variable_snapshot_from_result(payload.variables.as_ref()?)
            .ok()?;
    devup_mcp_devup_ui::theme::variable_token_names(&variables)
        .get(id)
        .map(|name| format!("${name}"))
}

/// Distance along the axis on which the second box follows the first.
fn distance(first: MeasuredBox, second: MeasuredBox) -> Option<(&'static str, f64)> {
    let below = second.y - (first.y + first.height);
    let beside = second.x - (first.x + first.width);
    if below >= -0.5 {
        Some(("spaceAbove", below))
    } else if beside >= -0.5 {
        Some(("spaceBefore", beside))
    } else {
        None
    }
}

fn along(axis: &str, first: MeasuredBox, second: MeasuredBox) -> f64 {
    if axis == "spaceAbove" {
        second.y - (first.y + first.height)
    } else {
        second.x - (first.x + first.width)
    }
}

/// Where a node sits: after its previous measured sibling, or inside its
/// nearest measured ancestor when it is the first one there.
fn placement(
    payload: &CollectedPayload,
    node: &RawNode,
    boxes: &BTreeMap<&str, MeasuredBox>,
    tolerance: f64,
) -> Vec<(&'static str, String, f64, f64)> {
    let nodes = &payload.snapshot.nodes;
    let (Some(own), Some(drawn)) = (boxes.get(node.id.as_str()), design_box(node)) else {
        return Vec::new();
    };
    let absolute = |node: &RawNode| node.typed_view().string("layoutPositioning") == Some("ABSOLUTE");
    let Some(parent) = node.typed_view().string("parentId") else {
        return Vec::new();
    };
    let siblings = children(payload, parent);
    let at = siblings.iter().position(|item| item.id == node.id).unwrap_or(0);
    let previous = siblings[..at]
        .iter()
        .rev()
        .filter(|item| !absolute(item) && !absolute(node))
        .find_map(|item| Some((*item, *boxes.get(item.id.as_str())?, design_box(item)?)));
    let hugs = |node: &RawNode| {
        node.node_type == "TEXT"
            || node.typed_view().string("layoutSizingHorizontal") == Some("HUG")
    };
    if let Some((item, measured, designed)) = previous {
        let Some((axis, wanted)) = distance(designed, drawn) else {
            return Vec::new();
        };
        let actual = along(axis, measured, *own);
        // Pinned to the far side of its row, a node keeps that inset while the
        // label before it is as wide as its glyphs. A row that hugs its content
        // keeps the inset whatever the gap, so there the gap is what counts.
        if axis == "spaceBefore"
            && (actual - wanted).abs() > tolerance
            && hugs(item)
            && let Some(outer) = nodes.get(parent).filter(|outer| !hugs(outer))
            && let (Some(row), Some(design_row)) = (boxes.get(parent), design_box(outer))
        {
            let inset = |row: &MeasuredBox, own: &MeasuredBox| row.x + row.width - own.x - own.width;
            let (wanted, actual) = (inset(&design_row, &drawn), inset(row, own));
            if (actual - wanted).abs() <= tolerance {
                return vec![("insetRight", outer.id.clone(), wanted, actual)];
            }
        }
        return vec![(axis, item.id.clone(), wanted, actual)];
    }
    let mut ancestor = nodes.get(parent);
    let mut steps = 0;
    while let Some(outer) = ancestor {
        if let (Some(measured), Some(designed)) = (boxes.get(outer.id.as_str()), design_box(outer)) {
            let mut found = vec![(
                "insetTop",
                outer.id.clone(),
                drawn.y - designed.y,
                own.y - measured.y,
            )];
            if node.node_type != "TEXT" {
                found.push((
                    "insetLeft",
                    outer.id.clone(),
                    drawn.x - designed.x,
                    own.x - measured.x,
                ));
            }
            return found;
        }
        steps += 1;
        ancestor = outer
            .typed_view()
            .string("parentId")
            .filter(|_| steps < 256)
            .and_then(|id| nodes.get(id));
    }
    Vec::new()
}

fn violation(rule: &'static str, severity: Severity, message: String, suggestion: &str) -> Violation {
    Violation {
        rule,
        severity,
        byte_range: [0, 0],
        context: Default::default(),
        message,
        suggestion: Some(suggestion.into()),
    }
}

fn show(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

fn compare_measured(rows: &mut Rows<'_>, input: &DesignValuesInput) {
    let payload = rows.payload;
    let tolerance = input.tolerance_px.unwrap_or(0.5).clamp(0.0, 8.0);
    let root = input
        .root_node_id
        .clone()
        .or_else(|| payload.target.node_id.clone())
        .or_else(|| payload.snapshot.roots.first().cloned())
        .unwrap_or_default();
    let mut by_state = BTreeMap::<String, Vec<&MeasuredNode>>::new();
    for item in &input.measured {
        by_state
            .entry(normalize_state(item.state.as_deref().unwrap_or("default")))
            .or_default()
            .push(item);
    }
    for (state, items) in by_state {
        let boxes = items
            .iter()
            .filter(|item| item.count.unwrap_or(1) == 1)
            .filter_map(|item| Some((item.node_id.as_str(), item.bounds?)))
            .collect::<BTreeMap<_, _>>();
        // A root that hugs its text is as wide as its glyphs, not as the screen.
        let resized = boxes
            .get(root.as_str())
            .zip(
                payload
                    .snapshot
                    .nodes
                    .get(&root)
                    .filter(|node| {
                        node.node_type != "TEXT"
                            && node.typed_view().string("layoutSizingHorizontal") != Some("HUG")
                    })
                    .and_then(design_box),
            )
            .filter(|(own, drawn)| (own.width - drawn.width).abs() > tolerance.max(1.0))
            .map(|(own, drawn)| (own.width, drawn.width));
        if let Some((own, drawn)) = resized {
            rows.unverified(&root, Some(&state), Some("spacing"), &format!(
                "Measured at {own}px but drawn at {drawn}px, so sizes and spacing were not compared; measure at the drawn width."
            ));
        }
        for item in &items {
            let id = item.node_id.as_str();
            let Some(node) = payload.snapshot.nodes.get(id) else {
                rows.unverified(id, Some(&state), None, "The node is not in this artifact; export it, or correct the id.");
                continue;
            };
            let count = item.count.unwrap_or(1);
            if count != 1 || item.bounds.is_none() && item.style.is_empty() {
                rows.unverified(id, Some(&state), None, &format!("Its selector matched {} elements; exactly one is needed.", if count == 1 { 0 } else { count }));
                continue;
            }
            for field in node.field_errors.keys() {
                rows.unverified(id, Some(&state), Some(field), "Figma did not return this field.");
            }
            let (mut design, code) = styles(payload, node, item);
            if resized.is_some() {
                design.remove("width");
                design.remove("height");
            }
            let mut found = compare_props(&design, &code, tolerance);
            if resized.is_none() {
                for (property, relative, wanted, actual) in placement(payload, node, &boxes, tolerance) {
                    let delta = actual - wanted;
                    let round = |value: f64| json!((value * 100.0).round() / 100.0);
                    found.push(json!({"property":property,"category":"spacing","design":round(wanted),
                        "implementation":round(actual),"delta":round(delta),"relativeTo":rows.name(&relative),
                        "status":if delta.abs() <= tolerance {"match"} else {"mismatch"}}));
                }
            }
            for mut row in found {
                let property = row["property"].as_str().unwrap_or_default().to_owned();
                if row["status"] == "not-measured" {
                    rows.unverified(id, Some(&state), Some(&property), "Not measured on the implementation.");
                    continue;
                }
                rows.compared += 1;
                if row["status"] == "match" {
                    continue;
                }
                let object = row.as_object_mut().expect("a comparison row");
                object.remove("status");
                object.remove("rule");
                object.insert("nodeId".into(), json!(id));
                object.insert("nodeName".into(), json!(rows.name(id)));
                object.insert("state".into(), json!(state));
                if let Some(token) = token_of(payload, node, &property) {
                    object.insert("designToken".into(), json!(token));
                }
                let category = row["category"].as_str().unwrap_or_default().to_owned();
                if let Some(reason) = rows.exception(&[id], &[&property, &category]) {
                    row["accepted"] = json!(reason);
                    rows.accepted.push(row);
                    continue;
                }
                let mut finding = violation(
                    "design-value-mismatch",
                    Severity::Error,
                    format!(
                        "{} ({id}, {state}): {property}{} is {} but the design has {}{}.",
                        rows.name(id),
                        row["relativeTo"].as_str().map(|name| format!(" from {name}")).unwrap_or_default(),
                        show(&row["implementation"]),
                        show(&row["design"]),
                        row["designToken"].as_str().map(|token| format!(" ({token})")).unwrap_or_default(),
                    ),
                    "Write the design value, or declare the difference in designValues.exceptions with its reason.",
                );
                finding.context.insert("nodeId".into(), json!(id));
                rows.violations.push(finding);
                rows.differences.push(row);
            }
        }
        // Only the resting screen owes every node; a state is measured where it shows.
        if state == "default" {
            let measured = items.iter().map(|item| item.node_id.as_str()).collect::<BTreeSet<_>>();
            for id in required(payload, &root) {
                if !measured.contains(id.as_str()) {
                    rows.unverified(&id, Some(&state), None, "No implementation element was measured for this node.");
                }
            }
        }
    }
}

/// The theme governing a source path, when one is known.
pub(super) type ThemeOf<'a> = &'a dyn Fn(&str) -> Option<&'a ProjectTheme>;

fn compare_sources(
    rows: &mut Rows<'_>,
    checks: &[DesignTokenCheck],
    sources: &[(&str, &str)],
    theme_of: ThemeOf<'_>,
) {
    let payload = rows.payload;
    for check in checks {
        let id = check.node_id.as_str();
        let state = normalize_state(check.state.as_deref().unwrap_or("default"));
        let source = match &check.path {
            Some(path) => {
                let wanted = path.trim_start_matches("./").replace('\\', "/");
                sources.iter().find(|(name, _)| name.trim_start_matches("./").replace('\\', "/") == wanted)
            }
            None if sources.len() == 1 => sources.first(),
            None => None,
        };
        let Some((path, code)) = source else {
            rows.unverified(id, Some(&state), Some("tokens"), "Its source is not among the validated ones; set path to one of them.");
            continue;
        };
        if !payload.snapshot.nodes.contains_key(id) {
            rows.unverified(id, Some(&state), Some("tokens"), "The node is not in this artifact; export it, or correct the id.");
            continue;
        }
        // An instance otherwise exports as a reference that holds no value.
        let options = CodegenOptions {
            inline_instances: true,
            ..CodegenOptions::default()
        }
        .with_payload_tokens(payload);
        let design = match generate_component(&payload.snapshot, id, &options) {
            Ok(design) => design,
            Err(error) => {
                rows.unverified(id, Some(&state), Some("tokens"), &format!("The node could not be exported: {error}"));
                continue;
            }
        };
        let map = serde_json::to_value(&design.source_map).unwrap_or_default();
        let element_node = |element: Option<usize>| {
            map["entries"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|entry| element.is_some() && entry["elementIndex"].as_u64() == element.map(|e| e as u64))
                .and_then(|entry| entry["nodeId"].as_str())
                .unwrap_or(id)
                .to_owned()
        };
        // The node already draws the state, so its export is read at rest.
        let compared = compare_tokens(
            &design.tsx,
            &TokenScope::default(),
            code,
            &TokenScope {
                component: check.component.as_deref(),
                line: check.line,
                state: Some(&state),
                conditions: check.conditions.clone(),
                theme: theme_of(path),
            },
        );
        rows.compared += compared.compared;
        for item in compared.unverified {
            let reason = match &item.design {
                Some(value) => format!("{value}: {}", item.reason),
                None => item.reason,
            };
            let kind = item.kind.map(kind_name);
            rows.unverified(id, Some(&state), Some(kind.unwrap_or("tokens")), &reason);
        }
        for item in compared.differences {
            let node = element_node(item.design_element);
            let kind = kind_name(item.kind);
            let mut row = json!({"nodeId":node,"nodeName":rows.name(&node),"checkedNodeId":id,"state":state,
                "category":kind,"property":item.property,"design":item.design,"implementation":item.implementation});
            if !path.is_empty() {
                row["path"] = json!(path);
            }
            if let Some(reason) = rows.exception(&[&node, id], &[kind, &item.property]) {
                row["accepted"] = json!(reason);
                rows.accepted.push(row);
                continue;
            }
            let (severity, message) = match (&item.design, &item.implementation) {
                (Some(design), Some(code)) => (Severity::Error, format!("{property} uses {code} but the design has {design}", property = item.property)),
                (Some(design), None) => (Severity::Error, format!("the design's {kind} {design} is not used")),
                (None, code) => (Severity::Warning, format!("{} uses {}, which this node does not have", item.property, code.as_deref().unwrap_or_default())),
            };
            let mut finding = violation(
                "design-token-mismatch",
                severity,
                format!("{} ({node}, {state}): {message}.", rows.name(&node)),
                "Use the design's asset or token, or declare the difference in designValues.exceptions with its reason.",
            );
            finding.byte_range = item.byte_range.unwrap_or([0, 0]);
            finding.context.insert("nodeId".into(), json!(node));
            if !path.is_empty() {
                finding.context.insert("path".into(), json!(path));
            }
            rows.violations.push(finding);
            rows.differences.push(row);
        }
    }
}

fn kind_name(kind: TokenKind) -> &'static str {
    match kind {
        TokenKind::Icon => "icon",
        TokenKind::Color => "color",
        TokenKind::Typography => "typography",
        TokenKind::Spacing => "spacing",
    }
}

/// Rows returned per list; counts always cover all of them.
const ROW_LIMIT: usize = 200;

pub(super) fn run(
    input: &DesignValuesInput,
    payload: Option<&CollectedPayload>,
    sources: &[(&str, &str)],
    theme_of: ThemeOf<'_>,
) -> DesignValues {
    let unverified = |message: String| {
        violation(
            "design-unverified",
            Severity::Warning,
            message,
            "Measure the listed nodes with designValues.collector, or accept one in designValues.exceptions with property \"*\".",
        )
    };
    let Some(payload) = payload else {
        return DesignValues {
            result: json!({"status":"unverified","reason":"artifactId is missing or expired; export the design again.","differences":[],"unverified":[]}),
            violations: vec![unverified("The design artifact is missing or expired, so nothing was compared with the design.".into())],
        };
    };
    if input.measured.is_empty() && input.tokens.is_empty() {
        return DesignValues {
            result: json!({"status":"unverified","reason":"Neither measured nor tokens was supplied.","differences":[],"unverified":[],
                "collector":COLLECTOR,
                "collectorUse":"At the drawn width run page.evaluate(collector, [{nodeId, selector, state?}]) and pass the result as measured. Selectors belong in the app's .devup/rendered-targets.json, not in JSX."}),
            violations: vec![unverified("No measured values or token checks were supplied, so nothing was compared with the design.".into())],
        };
    }
    let mut rows = Rows {
        payload,
        exceptions: &input.exceptions,
        used: BTreeSet::new(),
        compared: 0,
        differences: Vec::new(),
        unverified: Vec::new(),
        accepted: Vec::new(),
        violations: Vec::new(),
    };
    compare_sources(&mut rows, &input.tokens, sources, theme_of);
    if !input.measured.is_empty() {
        compare_measured(&mut rows, input);
    }
    if !rows.unverified.is_empty() {
        let mut names = rows
            .unverified
            .iter()
            .filter_map(|row| row["nodeName"].as_str())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        names.dedup();
        let more = names.len().saturating_sub(5);
        names.truncate(5);
        rows.violations.push(unverified(format!(
            "{} design values or nodes were not verified: {}{}.",
            rows.unverified.len(),
            names.join(", "),
            if more > 0 { format!(" and {more} more") } else { String::new() }
        )));
    }
    let unused = rows
        .exceptions
        .iter()
        .enumerate()
        .filter(|(at, _)| !rows.used.contains(at))
        .map(|(_, item)| json!(item))
        .collect::<Vec<_>>();
    let status = if !rows.differences.is_empty() {
        "different"
    } else if !rows.unverified.is_empty() {
        "unverified"
    } else {
        "match"
    };
    let counts = json!({"compared":rows.compared,"differences":rows.differences.len(),
        "unverified":rows.unverified.len(),"accepted":rows.accepted.len()});
    let truncated = [&rows.differences, &rows.unverified, &rows.accepted]
        .iter()
        .any(|list| list.len() > ROW_LIMIT);
    for list in [&mut rows.differences, &mut rows.unverified, &mut rows.accepted] {
        list.truncate(ROW_LIMIT);
    }
    DesignValues {
        result: json!({"status":status,"counts":counts,"differences":rows.differences,"unverified":rows.unverified,
            "accepted":rows.accepted,"unusedExceptions":unused,"truncated":truncated}),
        violations: rows.violations,
    }
}

#[cfg(test)]
#[path = "design_values_tests.rs"]
mod tests;
