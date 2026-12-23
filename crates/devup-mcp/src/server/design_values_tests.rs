use super::*;
use crate::server::artifacts::w3_tests;

fn node(value: Value) -> RawNode {
    serde_json::from_value(value).unwrap()
}

fn grey(level: f64) -> Value {
    json!([{"type":"SOLID","color":{"r":level,"g":level,"b":level}}])
}

/// Tabs with a line under them, a dashed card 12px below, and a title.
fn payload() -> CollectedPayload {
    let mut payload = w3_tests::payload();
    payload.target.node_id = Some("1:1".into());
    for value in [
        json!({"id":"1:1","type":"FRAME","fields":{"name":"Screen","width":400,"height":300,"layoutMode":"VERTICAL","itemSpacing":12,
            "absoluteBoundingBox":{"x":100,"y":100,"width":400,"height":300},"childrenIds":["1:2","1:3"]}}),
        json!({"id":"1:2","type":"FRAME","fields":{"name":"Tabs","parentId":"1:1","width":400,"height":40,"strokes":grey(0.8),
            "strokeTopWeight":0,"strokeRightWeight":0,"strokeBottomWeight":1,"strokeLeftWeight":0,"strokeWeight":1,
            "absoluteBoundingBox":{"x":100,"y":100,"width":400,"height":40},"childrenIds":[]}}),
        json!({"id":"1:3","type":"FRAME","fields":{"name":"List","parentId":"1:1","width":400,"height":100,"strokes":grey(0.6),
            "strokeWeight":1,"dashPattern":[4,4],"cornerRadius":8,
            "absoluteBoundingBox":{"x":100,"y":152,"width":400,"height":100},"childrenIds":["1:4","1:5"]}}),
        json!({"id":"1:4","type":"TEXT","fields":{"name":"Title","parentId":"1:3","width":80,"height":24,"fontSize":16,
            "letterSpacing":{"unit":"PERCENT","value":0},"lineHeight":{"unit":"PIXELS","value":24},"fontName":{"family":"Pretendard","style":"Regular"},
            "fills":grey(0.0),"absoluteBoundingBox":{"x":116,"y":168,"width":80,"height":24}}}),
        json!({"id":"1:5","type":"FRAME","fields":{"name":"Chevron","parentId":"1:3","width":16,"height":16,
            "absoluteBoundingBox":{"x":460,"y":168,"width":16,"height":16},"childrenIds":["1:6"]}}),
        json!({"id":"1:6","type":"VECTOR","fields":{"name":"Path","parentId":"1:5","fills":grey(0.0)}}),
    ] {
        let node = node(value);
        payload.snapshot.nodes.insert(node.id.clone(), node);
    }
    payload
}

fn sides(width: [&str; 4], color: &str, line: &str) -> Value {
    let mut style = serde_json::Map::new();
    for (side, width) in ["Top", "Right", "Bottom", "Left"].into_iter().zip(width) {
        style.insert(format!("border{side}Width"), json!(width));
        style.insert(format!("border{side}Color"), json!(color));
        style.insert(format!("border{side}Style"), json!(line));
    }
    style.insert("borderTopLeftRadius".into(), json!("0px"));
    Value::Object(style)
}

/// The same screen as a browser reports it, equal to the design.
fn screen() -> Value {
    let mut list = sides(["1px"; 4], "rgb(153, 153, 153)", "dashed");
    list["borderTopLeftRadius"] = json!("8px");
    // The icon is a mask over a coloured box, which is not the design's fill.
    let icon = json!({"backgroundColor":"rgb(1, 2, 3)"});
    json!([
        {"nodeId":"1:1","count":1,"box":{"x":0,"y":0,"width":400,"height":300},"style":{}},
        {"nodeId":"1:2","count":1,"box":{"x":0,"y":0,"width":400,"height":40},
            "style":sides(["0px","0px","1px","0px"], "rgb(204, 204, 204)", "solid")},
        {"nodeId":"1:3","count":1,"box":{"x":0,"y":52,"width":400,"height":100},"style":list},
        {"nodeId":"1:4","count":1,"box":{"x":16,"y":68,"width":81.3,"height":24},
            "style":{"color":"rgb(0, 0, 0)","fontFamily":"Pretendard, sans-serif","fontSize":"16px","fontWeight":"400","lineHeight":"24px","letterSpacing":"normal"}},
        {"nodeId":"1:5","count":1,"box":{"x":360,"y":68,"width":16,"height":16},"style":icon}
    ])
}

/// The four reported faults: 24px for 12px, no line under the tabs, another
/// dashed colour, and an inherited letter-spacing.
fn faulty() -> Value {
    let mut screen = screen();
    screen[1]["style"]["borderBottomWidth"] = json!("0px");
    screen[2]["box"]["y"] = json!(64);
    screen[3]["box"]["y"] = json!(80);
    screen[4]["box"]["y"] = json!(80);
    for side in ["Top", "Right", "Bottom", "Left"] {
        screen[2]["style"][format!("border{side}Color")] = json!("rgb(204, 204, 204)");
    }
    screen[3]["style"]["letterSpacing"] = json!("-0.32px");
    screen
}

fn compare(input: Value, sources: &[(&str, &str)]) -> DesignValues {
    let mut input = input;
    input["artifactId"] = json!("a");
    run(&serde_json::from_value(input).unwrap(), Some(&payload()), sources, &|_| None)
}

fn listed(result: &Value) -> Vec<(String, String)> {
    result["differences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["nodeName"].as_str().unwrap().to_owned(),
                row["property"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn the_four_reported_faults_are_four_differences_and_the_fixed_screen_has_none() {
    let found = compare(json!({"measured": faulty()}), &[]);
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        listed(&found.result),
        [
            pair("Tabs", "borderBottomWidth"),
            pair("List", "borderTopColor"),
            pair("List", "spaceAbove"),
            pair("Title", "letterSpacing"),
        ],
        "{}",
        found.result
    );
    let rows = &found.result["differences"];
    assert_eq!((&rows[0]["design"], &rows[0]["implementation"]), (&json!(1.0), &json!(0.0)));
    assert_eq!((&rows[2]["design"], &rows[2]["implementation"]), (&json!(12.0), &json!(24.0)));
    assert_eq!(rows[2]["relativeTo"], "Tabs");
    assert_eq!((&rows[3]["design"], &rows[3]["implementation"]), (&json!(0.0), &json!(-0.32)));
    assert!(found.violations.iter().all(|item| item.severity == Severity::Error));

    let fixed = compare(json!({"measured": screen()}), &[]);
    assert_eq!(fixed.result["status"], "match", "{}", fixed.result);
    assert!(fixed.violations.is_empty());
}

#[test]
fn a_node_without_a_counterpart_is_unverified_and_never_a_match() {
    let mut measured = screen();
    measured.as_array_mut().unwrap().truncate(3);
    measured[1] = json!({"nodeId":"1:2","count":2});
    let found = compare(json!({"measured": measured}), &[]);
    assert_eq!(found.result["status"], "unverified");
    let names = found.result["unverified"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["nodeName"].as_str().unwrap())
        .collect::<Vec<_>>();
    // The icon counts once, by its own box, and its vectors do not.
    assert_eq!(names, ["Tabs", "Title", "Chevron"]);
    assert_eq!(found.violations.len(), 1);
    assert_eq!(found.violations[0].rule, "design-unverified");
}

#[test]
fn intended_differences_are_accepted_with_their_reason() {
    let found = compare(
        json!({"measured": faulty(), "exceptions": [
            {"nodeId":"1:3","property":"spaceAbove","reason":"Room for the filter"},
            {"nodeId":"1:2","property":"border","reason":"Dropped with the designer"},
            {"nodeId":"1:3","property":"width","reason":"Never needed"}
        ]}),
        &[],
    );
    assert_eq!(found.result["counts"]["differences"], 2);
    assert_eq!(found.result["counts"]["accepted"], 2);
    assert_eq!(found.result["accepted"][0]["accepted"], "Dropped with the designer");
    assert_eq!(found.result["unusedExceptions"].as_array().unwrap().len(), 1);
}

#[test]
fn another_width_leaves_the_layout_unverified() {
    let mut measured = screen();
    measured[0]["box"]["width"] = json!(390);
    let found = compare(json!({"measured": measured}), &[]);
    assert_eq!(found.result["status"], "unverified", "{}", found.result);
    assert!(listed(&found.result).is_empty());
}

#[test]
fn no_artifact_or_no_values_is_not_a_pass() {
    let input: DesignValuesInput = serde_json::from_value(json!({"artifactId":"gone"})).unwrap();
    assert_eq!(run(&input, None, &[], &|_| None).violations.len(), 1);
    let empty = compare(json!({}), &[]);
    assert_eq!(empty.result["status"], "unverified");
    assert!(empty.result["collector"].as_str().unwrap().contains("getComputedStyle"));
}

#[test]
fn a_nodes_exported_colour_is_held_against_the_source() {
    let check = json!({"tokens":[{"nodeId":"1:4","path":"src/Title.tsx"}]});
    let design = generate_component(&payload().snapshot, "1:4", &CodegenOptions::default()).unwrap();
    let same = compare(check.clone(), &[("src/Title.tsx", &design.tsx)]);
    assert_eq!(same.result["status"], "match", "{} {}", same.result, design.tsx);
    let code = "export function Title() { return <Text color=\"$primary\">T</Text>; }";
    let found = compare(check.clone(), &[("src/Title.tsx", code)]);
    assert!(
        found.result["differences"].as_array().unwrap().iter().any(|row| row["category"] == "color"
            && row["implementation"] == "$primary"
            && row["nodeName"] == "Title"),
        "{}",
        found.result
    );
    assert_eq!(compare(check, &[("src/Other.tsx", code), ("src/B.tsx", code)]).result["status"], "unverified");
}

#[test]
fn an_instance_is_compared_by_what_it_draws() {
    let mut payload = payload();
    for value in [
        json!({"id":"5:1","type":"INSTANCE","fields":{"name":"Align","mainComponentId":"6:1","width":90,"height":33,"layoutMode":"HORIZONTAL","itemSpacing":4,
            "absoluteBoundingBox":{"x":0,"y":0,"width":90,"height":33},"childrenIds":["5:2"]}}),
        json!({"id":"5:2","type":"TEXT","fields":{"name":"Label","parentId":"5:1","characters":"Left","width":50,"height":21,"fontSize":14,
            "fontName":{"family":"Pretendard","style":"Medium"},"fills":grey(0.4),"absoluteBoundingBox":{"x":10,"y":6,"width":50,"height":21}}}),
    ] {
        let node = node(value);
        payload.snapshot.nodes.insert(node.id.clone(), node);
    }
    let input: DesignValuesInput =
        serde_json::from_value(json!({"artifactId":"a","tokens":[{"nodeId":"5:1","line":1}]})).unwrap();
    let code = "export function A() { return <Flex gap=\"4px\"><Text color=\"#FF0000\">Left</Text></Flex>; }";
    // Line 1 opens the Flex first.
    let found = run(&input, Some(&payload), &[("", code)], &|_| None);
    assert!(found.result["counts"]["compared"].as_u64().unwrap() > 0, "{}", found.result);
    assert!(
        found.result["differences"].as_array().unwrap().iter().any(|row| row["design"] == "#666" || row["design"] == "#666666"),
        "{}",
        found.result
    );
}

#[test]
fn a_button_as_wide_as_its_label_is_still_compared_with_its_icon_gap() {
    let mut payload = payload();
    payload.target.node_id = Some("7:1".into());
    for value in [
        json!({"id":"7:1","type":"INSTANCE","fields":{"name":"Align","width":95,"height":33,"layoutMode":"HORIZONTAL","itemSpacing":4,"layoutSizingHorizontal":"HUG",
            "absoluteBoundingBox":{"x":0,"y":0,"width":95,"height":33},"childrenIds":["7:2","7:3"]}}),
        json!({"id":"7:2","type":"TEXT","fields":{"name":"Label","parentId":"7:1","width":55,"height":21,"absoluteBoundingBox":{"x":10,"y":6,"width":55,"height":21}}}),
        json!({"id":"7:3","type":"FRAME","fields":{"name":"Triangle","parentId":"7:1","width":16,"height":16,
            "absoluteBoundingBox":{"x":69,"y":8.5,"width":16,"height":16},"childrenIds":["7:4"]}}),
        json!({"id":"7:4","type":"VECTOR","fields":{"name":"Path","parentId":"7:3"}}),
    ] {
        let node = node(value);
        payload.snapshot.nodes.insert(node.id.clone(), node);
    }
    // Another font renders the label two pixels narrower.
    let spaces = |gap: f64| {
        let input: DesignValuesInput = serde_json::from_value(json!({"artifactId":"a","measured":[
            {"nodeId":"7:1","box":{"x":0,"y":0,"width":89.0 + gap,"height":33},"style":{}},
            {"nodeId":"7:2","box":{"x":10,"y":6,"width":53,"height":21},"style":{"letterSpacing":"normal"}},
            {"nodeId":"7:3","box":{"x":63.0 + gap,"y":8.5,"width":16,"height":16},"style":{}}
        ]}))
        .unwrap();
        run(&input, Some(&payload), &[], &|_| None).result
    };
    assert_eq!(spaces(4.0)["status"], "match", "{}", spaces(4.0));
    let wide = spaces(8.0);
    assert_eq!(listed(&wide), [("Triangle".to_owned(), "spaceBefore".to_owned())], "{wide}");
    assert_eq!(wide["differences"][0]["design"], 4.0);
}
