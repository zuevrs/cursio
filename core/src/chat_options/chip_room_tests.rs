//! The label of the model's chip by the room that its row has: the short chip is cut at `CHIP_WORDS` letters, as every chip is, and the chip of a row that has room for the name says it
//! up to `CHIP_ROOM` letters; a model whose name the short chip says whole has no chip of its own for room. The window's side (the bar giving the name what the words can spare) is read
//! by `chat_ui::window_tests::chip_room` and `chat_ui::slots::chip_room_tests`.

use super::{CHIP_ROOM, CHIP_WORDS, ModelControl, fixtures, footer, model_chip_label};
use crate::testkit::hostile;
use serde_json::json;

/// A name as long as a gateway's: 38 letters, four more than the short chip's 22 cut it to.
const LONG: &str = "DeepSeek V4.1 Flash 1M Context Preview";

/// The control of a Claude Thread whose model in use is called `name`.
fn control_named(name: &str) -> ModelControl {
    let said = json!({
        "sessionId": "claude-s2",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "m", "options": [
                {"value": "m", "name": name},
                {"value": "n", "name": "Opus 4.5"},
            ]},
        ]
    });
    footer("Claude", &fixtures::learned(&said)).model.expect("a model chip")
}

#[test]
fn a_label_is_cut_at_the_room_it_is_given_and_a_name_that_the_room_holds_is_said_whole() {
    // Mended to the new fact: the short chip is 22 letters with an ellipsis in their middle, which keeps the start and the end of an id (it was cut at the end, `DeepSeek V4.1 Flash 1\u{2026}`).
    assert_eq!(model_chip_label(LONG, CHIP_WORDS), crate::graphemes::middle(LONG, CHIP_WORDS));
    assert_eq!(model_chip_label(LONG, CHIP_WORDS), "DeepSeek V4\u{2026}xt Preview");
    // The chip of a row that has room says all of it, and a short name is the same in both.
    assert_eq!(model_chip_label(LONG, CHIP_ROOM), LONG);
    assert_eq!(model_chip_label("Opus 4.5", CHIP_WORDS), "Opus 4.5");
    assert_eq!(model_chip_label("Opus 4.5", CHIP_ROOM), "Opus 4.5");
    // A name that no row holds is cut at the room with an ellipsis in its middle, and the qualifier in brackets goes by the same rule for both.
    let absurd = "x".repeat(CHIP_ROOM + 20);
    let cut = model_chip_label(&absurd, CHIP_ROOM);
    assert_eq!((cut.chars().count(), cut.contains('\u{2026}'), cut.ends_with('\u{2026}')), (CHIP_ROOM, true, false), "{cut}");
    assert_eq!(model_chip_label("DeepSeek-V4.1-Flash (auto, off-peak)", CHIP_ROOM), "DeepSeek-V4.1-Flash");
    assert_eq!(model_chip_label("Default (recommended)", CHIP_ROOM), "Default (recommended)");
}

#[test]
fn a_label_is_cut_between_whole_clusters_at_any_room() {
    hostile::each_cut(CHIP_ROOM + 4, |text, room| {
        if !text.ends_with(')') {
            // The label is a cut of the name without the blanks around it (a name of blanks alone has none).
            hostile::assert_cut_ends(text.trim(), room, &model_chip_label(text, room));
        }
    });
}

#[test]
fn a_model_has_a_chip_for_a_row_with_room_only_where_its_name_is_longer_than_the_short_chip_says() {
    let long = control_named(LONG);
    assert_eq!(long.name_in_use(), LONG, "the name in use is the title of the row that is lit");
    assert_eq!(long.chip, "DeepSeek V4\u{2026}xt Preview", "the chip that every reader of it has is the short one");
    assert_eq!(long.chip_with_room().as_deref(), Some(LONG));
    let at_the_edge = "z".repeat(CHIP_WORDS);
    for name in ["Opus 4.5", "Sonnet 5.5 Max", at_the_edge.as_str(), "DeepSeek-V4.1-Flash (auto, off-peak)"] {
        let control = control_named(name);
        assert_eq!(control.chip_with_room(), None, "{name}: the short chip says all that the row could");
    }
}
