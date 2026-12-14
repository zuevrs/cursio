//! The bars of the chip of the model: how many there are and how many are lit, from the agent's own levels (`bars_of`). The tests hold what the chip says, never how it is drawn.

use crate::chat_options::{self, ModelControl};
use crate::chat_ui::effort_card::bars::{Bars, LEAST_BARS, MOST_BARS, bars_of, heights};
use crate::testkit::chat_options::fixtures;
use serde_json::Value;

/// The model control of an agent's real settings (`fixtures`) with its option `id` at `value`.
fn control_at(who: &str, mut said: Value, id: &str, value: &str) -> ModelControl {
    for option in said["configOptions"].as_array_mut().expect("the agent lists its options") {
        if option["id"] == id {
            option["currentValue"] = value.into();
        }
    }
    chat_options::footer(who, &fixtures::learned(&said)).model.expect("the agent has a model control")
}

fn bars(of: usize, lit: usize, away: bool) -> Option<Bars> {
    Some(Bars { of, lit, away })
}

#[test]
fn an_agent_at_its_own_default_has_no_bars_and_one_that_was_moved_has_them_lit_up_to_its_level() {
    let at = |value: &str| bars_of(&control_at("Claude", fixtures::claude_code(), "effort", value));
    assert_eq!(at("default"), None, "Default is the agent's own choice: the chip says nothing of it, and no bars either");
    // Low, Medium, High and Max are the four points of Claude's scale, and Default is where the agent usually works: any level is away from it.
    assert_eq!(at("low"), bars(4, 1, true));
    assert_eq!(at("medium"), bars(4, 2, true));
    assert_eq!(at("high"), bars(4, 3, true));
    assert_eq!(at("max"), bars(4, 4, true));
}

#[test]
fn a_scale_that_has_five_points_has_five_bars_and_off_is_the_scale_with_none_lit() {
    let at = |value: &str| bars_of(&control_at("pi", fixtures::pi(), "thought_level", value));
    // pi's list is `off` to `xhigh`: five points and the off. It names no level of its own, so no level is away from where it usually works.
    assert_eq!(at("off"), bars(5, 0, false));
    assert_eq!(at("minimal"), bars(5, 1, false));
    assert_eq!(at("medium"), bars(5, 3, false));
    assert_eq!(at("xhigh"), bars(5, 5, false));
}

#[test]
fn a_level_that_the_agent_recommends_is_where_it_usually_works_and_any_other_is_away_from_it() {
    let mut codex = control_at("Codex", fixtures::codex(), "reasoning_effort", "medium");
    // Codex's list is low, medium, high and extra high; it says which it recommends (`ModelControl::recommended`).
    assert_eq!(bars_of(&codex), bars(4, 2, false), "no recommendation said: nothing to be away from");
    codex.recommended = vec![("reasoning_effort".to_string(), "medium".to_string())];
    assert_eq!(bars_of(&codex), bars(4, 2, false), "the recommended level is where it usually works");
    let xhigh = control_at("Codex", fixtures::codex(), "reasoning_effort", "xhigh");
    let xhigh = ModelControl { recommended: codex.recommended.clone(), ..xhigh };
    assert_eq!(bars_of(&xhigh), bars(4, 4, true), "extra high is the top of four, and away from the recommended medium");
}

#[test]
fn levels_that_make_no_track_keep_the_word_and_a_model_with_no_levels_has_neither() {
    // Default, High and Max: two points of a scale, which is the least that a track of bars has.
    let opencode = control_at("OpenCode", fixtures::opencode(), "effort", "max");
    assert_eq!(bars_of(&opencode), bars(3, 3, true), "two points are the ends of three bars");
    let one_level = ModelControl { levels: opencode.levels.iter().take(2).cloned().collect(), ..opencode.clone() };
    assert_eq!(bars_of(&one_level), None, "Default and one level are no scale: the chip keeps the word");
    let none = ModelControl { levels: Vec::new(), levels_id: None, level: None, ..opencode };
    assert_eq!(bars_of(&none), None, "an agent that lists no levels says none");
}

#[test]
fn a_level_that_the_agent_forces_or_a_note_in_its_place_has_no_bars() {
    let mut claude = control_at("Claude", fixtures::claude_code(), "effort", "high");
    assert!(bars_of(&claude).is_some());
    claude.levels_note = Some("This model has no levels.".to_string());
    assert_eq!(bars_of(&claude), None, "a model whose levels are no choice says no level (`level_words`), and no bars");
}

#[test]
fn the_longest_scale_that_has_a_track_shares_five_bars_among_its_levels_and_each_end_is_its_own() {
    // `none, minimal, low, medium, high, xhigh, max, ultra`: seven points and the off.
    let words = ["none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra"];
    let option = |value: &str| {
        let options: Vec<Value> = words.iter().map(|word| serde_json::json!({"value": word, "name": word})).collect();
        serde_json::json!({"configOptions": [{"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": value, "options": options}]})
    };
    let at = |value: &str| bars_of(&chat_options::footer("pi", &fixtures::learned(&option(value))).model.expect("a control"));
    assert_eq!(at("none"), bars(5, 0, false));
    assert_eq!(at("minimal"), bars(5, 1, false));
    assert_eq!(at("ultra"), bars(5, 5, false));
    let lit: Vec<usize> = words[1..].iter().map(|word| at(word).expect("a level in the scale").lit).collect();
    assert!(lit.windows(2).all(|pair| pair[0] <= pair[1]), "the higher the level, the more bars: {lit:?}");
    assert!(lit.iter().all(|&lit| (1..=5).contains(&lit)), "{lit:?}");
}

#[test]
fn the_lit_bars_rise_and_the_others_are_lower_than_every_one_that_is_lit() {
    for of in LEAST_BARS..=MOST_BARS {
        for lit in 0..=of {
            let tall = heights(Bars { of, lit, away: false });
            assert_eq!(tall.len(), of, "one bar for each point of the scale: {of} bars, {lit} lit");
            assert!(tall[..lit].windows(2).all(|pair| pair[0] < pair[1]), "each lit bar is higher than the one before it: {tall:?}");
            let lowest_lit = tall[..lit].iter().copied().fold(f32::MAX, f32::min);
            assert!(tall[lit..].iter().all(|&stub| stub < lowest_lit), "a bar that is not lit is lower than every bar that is: {tall:?}");
        }
        // A bar is as high as its place on the scale says, whatever the level is: a person reads the rise of the chip and not a scale of its own.
        let (low, high) = (heights(Bars { of, lit: 2, away: false }), heights(Bars { of, lit: of, away: false }));
        assert_eq!(low[..2], high[..2], "the first two of {of} bars stand as high at level two as at the top");
    }
}
