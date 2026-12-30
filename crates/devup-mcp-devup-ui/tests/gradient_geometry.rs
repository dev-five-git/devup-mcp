//! dev-five-git/devup-figma-plugin#50: a gradient in a box that is not square,
//! or one that is turned, must be where Figma draws it. Each case checks the
//! CSS and how far it is from the position that Figma's transform defines.

use devup_mcp_devup_ui::codegen::{CodegenOptions, generate_component};
use devup_mcp_figma::Snapshot;
use serde_json::json;
use std::f64::consts::FRAC_1_SQRT_2;

type Transform = [[f64; 3]; 2];

/// A gradient turned by 45 degrees in the unit square.
const TURNED: Transform = [
    [FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.5 - FRAC_1_SQRT_2],
    [-FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.5],
];

fn css(kind: &str, transform: Transform, width: f64, height: f64) -> String {
    let snapshot: Snapshot = serde_json::from_value(json!({
        "fileKey": "gradient-geometry", "version": null, "diagnostics": [], "roots": ["box"],
        "nodes": {"box": {"id": "box", "type": "FRAME", "fields": {
            "name": "Box", "width": width, "height": height, "childrenIds": [],
            "layoutSizingHorizontal": "FIXED", "layoutSizingVertical": "FIXED",
            "fills": [{
                "type": kind, "visible": true, "opacity": 1, "gradientTransform": transform,
                "gradientStops": [
                    {"position": 0, "color": {"r": 1, "g": 0, "b": 0, "a": 1}},
                    {"position": 1, "color": {"r": 0, "g": 0, "b": 1, "a": 1}}
                ]
            }]
        }}}
    }))
    .unwrap();
    let tsx = generate_component(&snapshot, "box", &CodegenOptions::default())
        .unwrap()
        .tsx;
    tsx.split("bg=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_else(|| panic!("no background in {tsx}"))
        .to_owned()
}

fn numbers(css: &str) -> Vec<f64> {
    css.replace("#F00", "")
        .replace("#00F", "")
        .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// The largest difference, from 0 to 1, of the position between the colours.
fn error(css: &str, [[a, b, c], [d, e, f]]: Transform, width: f64, height: f64) -> f64 {
    let linear = css.starts_with("linear");
    let values = numbers(css);
    let figma = |x: f64, y: f64| {
        let along = a * x + b * y + c;
        if linear {
            along
        } else {
            2.0 * (along - 0.5).hypot(d * x + e * y + f - 0.5)
        }
    };
    let browser = |x: f64, y: f64| {
        if linear {
            let (dx, dy) = (values[0].to_radians().sin(), -values[0].to_radians().cos());
            let length = (width * dx).abs() + (height * dy).abs();
            let across = (x - 0.5) * width * dx + (y - 0.5) * height * dy;
            ((across / length + 0.5) * 100.0 - values[1]) / (values[2] - values[1])
        } else {
            let across = (x * 100.0 - values[2]) / values[0];
            let down = (y * 100.0 - values[3]) / values[1];
            (across.hypot(down) * 100.0 - values[4]) / (values[5] - values[4])
        }
    };
    (0..=20)
        .flat_map(|i| (0..=20).map(move |j| (f64::from(i) / 20.0, f64::from(j) / 20.0)))
        .map(|(x, y)| (figma(x, y).clamp(0.0, 1.0) - browser(x, y).clamp(0.0, 1.0)).abs())
        .fold(0.0, f64::max)
}

#[test]
fn linear_gradients_are_where_figma_draws_them() {
    let phone = [[0.94, 0.34, -0.14], [-0.34, 0.94, 0.2]];
    let right = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let left = [[-1.0, 0.0, 1.0], [0.0, -1.0, 1.0]];
    let down = [[0.0, 1.0, 0.0], [-1.0, 0.0, 1.0]];
    let up = [[0.0, -1.0, 1.0], [1.0, 0.0, 0.0]];
    for (transform, width, height, expected) in [
        (TURNED, 400.0, 400.0, "135deg, #F00 14.64%, #00F 85.36%"),
        (TURNED, 400.0, 100.0, "165.96deg, #F00 14.64%, #00F 85.36%"),
        (TURNED, 100.0, 400.0, "104.04deg, #F00 14.64%, #00F 85.36%"),
        (phone, 390.0, 844.0, "99.49deg, #F00 10.94%, #00F 89.06%"),
        (right, 400.0, 100.0, "90deg, #F00 0%, #00F 100%"),
        (left, 400.0, 100.0, "-90deg, #F00 0%, #00F 100%"),
        (down, 400.0, 100.0, "-180deg, #F00 0%, #00F 100%"),
        (up, 400.0, 100.0, "0deg, #F00 0%, #00F 100%"),
    ] {
        let css = css("GRADIENT_LINEAR", transform, width, height);
        assert_eq!(css, format!("linear-gradient({expected})"));
        let error = error(&css, transform, width, height);
        assert!(error < 0.002, "{css} is {error} off in {width}x{height}");
    }
}

#[test]
fn a_gradient_along_something_without_a_height_keeps_its_direction() {
    let right = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    assert_eq!(
        css("GRADIENT_LINEAR", right, 400.0, 0.0),
        "linear-gradient(90deg, #F00 0%, #00F 100%)"
    );
}

#[test]
fn radial_gradients_are_where_figma_draws_them() {
    let ellipse = [[1.0, 0.0, 0.0], [0.0, 2.0, -0.5]];
    let on_its_side = [[0.0, 1.0, 0.0], [-2.0, 0.0, 1.5]];
    for (transform, expected) in [
        (ellipse, "50% 25% at 50% 50%"),
        (TURNED, "50% 50% at 50% 50%"),
        (on_its_side, "25% 50% at 50% 50%"),
    ] {
        let css = css("GRADIENT_RADIAL", transform, 400.0, 100.0);
        assert_eq!(
            css,
            format!("radial-gradient({expected}, #F00 0%, #00F 100%)")
        );
        let error = error(&css, transform, 400.0, 100.0);
        assert!(error < 0.002, "{css} is {error} off");
    }
}
