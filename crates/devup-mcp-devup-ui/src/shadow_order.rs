use serde_json::Value;

/// Shadow effects in the order CSS lists them.
///
/// Figma keeps effects bottom first, as it does fills, and CSS paints the
/// first shadow on top. A focus ring of 2px white over 4px violet written in
/// Figma's order hides the white under the violet.
///
/// Shadows of one colour look the same in either order, so they keep the
/// order the plugin writes and code already generated does not change.
pub(crate) fn css_shadow_order(mut shadows: Vec<&Value>) -> Vec<&Value> {
    let colour = |shadow: &Value| {
        ["r", "g", "b"].map(|channel| shadow["color"][channel].as_f64().map(f64::to_bits))
    };
    if shadows
        .windows(2)
        .any(|pair| colour(pair[0]) != colour(pair[1]))
    {
        shadows.reverse();
    }
    shadows
}

#[cfg(test)]
mod tests {
    use super::css_shadow_order;
    use serde_json::{Value, json};

    fn spreads(shadows: &[Value]) -> Vec<i64> {
        css_shadow_order(shadows.iter().collect())
            .into_iter()
            .filter_map(|shadow| shadow["spread"].as_i64())
            .collect()
    }

    #[test]
    fn the_top_shadow_comes_first() {
        let violet = json!({"spread": 4, "color": {"r": 0.3, "g": 0.1, "b": 1.0, "a": 1.0}});
        let white = json!({"spread": 2, "color": {"r": 1.0, "g": 1.0, "b": 1.0, "a": 1.0}});
        assert_eq!(spreads(&[violet, white]), [2, 4]);
    }

    #[test]
    fn shadows_of_one_colour_keep_their_order() {
        let shadow = |spread: i64, alpha: f64| json!({"spread": spread, "color": {"r": 0.0, "g": 0.0, "b": 0.0, "a": alpha}});
        assert_eq!(spreads(&[shadow(1, 0.1), shadow(2, 0.2)]), [1, 2]);
    }
}
