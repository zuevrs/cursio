//! The two adapters that were moved on 2026-11-25 say their options in another ORDER than the ones before them (model first, the mode among the last), and Codex's Fast mode has a category of
//! its own now (`speed`, it was `model_config`). The frames of `vendors/fixtures/` (`claude.json`, `codex.json`) are what the two answer to `session/new`. What a Thread makes of them must not depend
//! on where an option stands, so each frame is made into the settings of a Thread (`fixtures::learned`, the engine's own reading) and into the footer, in the order that the adapter said and in the
//! REVERSE of it, and the mode, the model, how much it thinks and Fast mode are the same either way.
//!
//! The readers of `configOptions` that were read for this move (`acp/engine/session.rs`, `change_hold.rs`, `air_updates.rs`, `acp/write.rs`, `acp/models_read.rs`, `chat_options.rs`, `server_power.rs`
//! and `vendors/session_picks.rs`) all take an option by its id or its category; none takes the first, the last or one by its index. What stands by an index is the number that names a chip and
//! the place of its menu (`view_hunks::model_entry`, `view_edit::edit_model_chip`): it is found by the option's id, so it moves with the list and nothing the agent said goes with it.

use super::*;
use serde_json::Value;

const CLAUDE: &str = include_str!("../vendors/fixtures/claude.json");
const CODEX: &str = include_str!("../vendors/fixtures/codex.json");

/// The footer that a Thread of `who` has from the frame `text`, whose options stand in the order the adapter said them, or in the reverse of it.
fn footer_from(who: &str, text: &str, reversed: bool) -> Footer {
    let mut said: Value = serde_json::from_str(text).expect("a frame of `vendors/fixtures/` is JSON");
    if reversed {
        said["configOptions"].as_array_mut().expect("a frame has its options").reverse();
    }
    footer(who, &fixtures::learned(&said))
}

/// The value of the row that is on, in the list of a mode or of a model.
fn lit<'a>(rows: impl IntoIterator<Item = (&'a str, bool)>) -> Option<&'a str> {
    rows.into_iter().find(|(_, on)| *on).map(|(value, _)| value)
}

/// The ids of the other options of a footer, sorted: the order of that list is the agent's own, so it is the one thing that turns with the frame.
fn others_of(footer: &Footer) -> Vec<String> {
    let mut ids: Vec<String> = footer.others.iter().map(|other| other.id.clone()).collect();
    ids.sort();
    ids
}

#[test]
fn claude_code_at_0_112_0_has_its_mode_model_and_effort_found_by_what_they_are_in_either_order() {
    for reversed in [false, true] {
        let footer = footer_from("Claude Code", CLAUDE, reversed);
        let mode = footer.mode.as_ref().unwrap_or_else(|| panic!("reversed {reversed}: the mode is found"));
        assert_eq!(mode.id, "mode", "reversed {reversed}");
        assert_eq!(lit(mode.rows.iter().map(|row| (row.value.as_str(), row.current))), Some("auto"), "reversed {reversed}: the mode that the session begins in");
        let model = footer.model.as_ref().unwrap_or_else(|| panic!("reversed {reversed}: the model is found"));
        assert_eq!(model.id, "model", "reversed {reversed}");
        assert_eq!(model.rows.iter().map(|row| row.value.as_str()).collect::<Vec<_>>(), ["model-a", "model-b"], "reversed {reversed}");
        assert_eq!(lit(model.rows.iter().map(|row| (row.value.as_str(), row.current))), Some("model-a"), "reversed {reversed}");
        assert_eq!(model.levels_id.as_deref(), Some("effort"), "reversed {reversed}: how much it thinks is the option of the category `thought_level`");
        assert_eq!(model.levels.iter().map(|level| level.value.as_str()).collect::<Vec<_>>(), ["default", "low", "medium", "high", "xhigh", "max"], "reversed {reversed}");
        assert_eq!(lit(model.levels.iter().map(|level| (level.value.as_str(), level.current))), Some("default"), "reversed {reversed}");
    }
}

#[test]
fn claude_codes_ultracode_is_a_switch_of_its_own_and_not_fast_mode_in_either_order() {
    for reversed in [false, true] {
        let footer = footer_from("Claude Code", CLAUDE, reversed);
        let model = footer.model.as_ref().expect("the model is found");
        assert!(model.fast.is_none(), "reversed {reversed}: `ultracode` is of the category `model_config` and is no Fast mode: {:?}", model.fast);
        let ultracode = footer.others.iter().find(|other| other.id == "ultracode").unwrap_or_else(|| panic!("reversed {reversed}: `ultracode` is one of the other options: {:?}", footer.others));
        assert!(matches!(ultracode.kind, OtherKind::Switch { on: false, .. }), "reversed {reversed}: a switch that is off: {:?}", ultracode.kind);
    }
}

#[test]
fn codex_at_2_12_0_has_its_mode_model_effort_and_fast_mode_found_by_what_they_are_in_either_order() {
    for reversed in [false, true] {
        let footer = footer_from("Codex", CODEX, reversed);
        let mode = footer.mode.as_ref().unwrap_or_else(|| panic!("reversed {reversed}: the mode is found"));
        assert_eq!(mode.id, "mode", "reversed {reversed}");
        assert_eq!(lit(mode.rows.iter().map(|row| (row.value.as_str(), row.current))), Some("agent"), "reversed {reversed}: the mode that the session begins in");
        let model = footer.model.as_ref().unwrap_or_else(|| panic!("reversed {reversed}: the model is found"));
        assert_eq!(model.id, "model", "reversed {reversed}");
        assert_eq!(model.rows.iter().map(|row| row.value.as_str()).collect::<Vec<_>>(), ["model-a", "model-b"], "reversed {reversed}");
        assert_eq!(model.levels_id.as_deref(), Some("reasoning_effort"), "reversed {reversed}");
        assert_eq!(model.levels.iter().map(|level| level.value.as_str()).collect::<Vec<_>>(), ["low", "medium", "high", "xhigh", "max", "ultra"], "reversed {reversed}");
        assert_eq!(lit(model.levels.iter().map(|level| (level.value.as_str(), level.current))), Some("ultra"), "reversed {reversed}");
        // Fast mode is found by its id (`fast-mode`), whatever its category is and wherever it stands, and it is off.
        let fast = model.fast.as_ref().unwrap_or_else(|| panic!("reversed {reversed}: Fast mode is found"));
        assert_eq!(fast.id, "fast-mode", "reversed {reversed}");
        assert!(matches!(fast.kind, OtherKind::Switch { on: false, .. }), "reversed {reversed}: Fast mode is off: {:?}", fast.kind);
    }
}

#[test]
fn a_frame_with_its_options_in_the_reverse_order_gives_the_same_mode_model_and_other_options() {
    for (who, text) in [("Claude Code", CLAUDE), ("Codex", CODEX)] {
        let (plain, turned) = (footer_from(who, text, false), footer_from(who, text, true));
        assert!(plain.mode.is_some() && plain.model.is_some(), "{who}: the frame has a mode and a model");
        assert_eq!(plain.mode, turned.mode, "{who}: the mode");
        assert_eq!(plain.model, turned.model, "{who}: the model, its rows, its levels and Fast mode");
        assert_eq!(others_of(&plain), others_of(&turned), "{who}: the options besides the three");
    }
}

#[test]
fn the_category_of_codexs_fast_mode_is_no_part_of_how_it_is_found() {
    // 2.6.0 said `model_config` and 2.12.0 says `speed`; a card that is moved to another word again is found by the id all the same, and an option of the category `speed` that is no switch of
    // Fast mode is not taken for it.
    for category in ["model_config", "speed", "", "anything"] {
        let mut said: Value = serde_json::from_str(CODEX).expect("a frame is JSON");
        for option in said["configOptions"].as_array_mut().expect("options") {
            if option["id"] == "fast-mode" {
                option["category"] = category.into();
            }
        }
        let model = footer("Codex", &fixtures::learned(&said)).model.expect("the model is found");
        assert_eq!(model.fast.map(|fast| fast.id), Some("fast-mode".to_string()), "category {category:?}");
    }
    let mut said: Value = serde_json::from_str(CODEX).expect("a frame is JSON");
    for option in said["configOptions"].as_array_mut().expect("options") {
        if option["id"] == "fast-mode" {
            option["id"] = "verbosity".into();
            option["name"] = "Verbosity".into();
        }
    }
    let model = footer("Codex", &fixtures::learned(&said)).model.expect("the model is found");
    assert!(model.fast.is_none(), "a switch of the category `speed` that says nothing of Fast mode is not Fast mode: {:?}", model.fast);
}
