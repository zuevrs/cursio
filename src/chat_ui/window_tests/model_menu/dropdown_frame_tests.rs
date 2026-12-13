//! The drop-down of a chip in the foot line (the model's, where it is the one list the agent has: the mode that this was drawn on is a row of the model's menu since his A1399) in the frame and
//! the arrival of every other menu (`controls::dropdown`; his A994 on b1696): it comes in clear to whole in a hundred milliseconds as the first menu of the model does (`frame_tests`),
//! where the library's own drop-down was on the screen at once, with its own ring and shadows.

use super::*;
use crate::controls::dropdown::DROPDOWN;

/// How clear the mark `name` was last drawn: the product of the arrivals it is inside.
fn clear_of(name: &str) -> f32 {
    let (_, _, _, _, opacity, _, _) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
    opacity
}

/// Steps the motion clock by `ms` and draws what is on the screen again.
fn after(window: &mut Window, cx: &mut App, ms: u64) {
    crate::widgets::advance_clock(Duration::from_millis(ms));
    drawn_again(window, cx);
}

#[gpui_kit::test]
fn the_drop_down_of_a_chip_in_the_foot_fades_in_over_a_hundred_milliseconds_as_every_menu_does(cx: &mut TestAppContext) {
    // The model alone: with nothing else to set, its chip opens the list at once, as a drop-down.
    let items = fixtures::learned(&json!({
        "sessionId": "one-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus", "options": [
                {"value": "opus", "name": "Opus 4.5"}, {"value": "sonnet", "name": "Sonnet 4.5"}
            ]}
        ]
    }));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    cx.update_window(handle, |_, window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        // The motion clock is the test's: it moves by what `after` says and by nothing else.
        let _clock = crate::widgets::step_clock_in_test();
        click_on(window, cx, "chat-setting-model");
        drawn_again(window, cx);
        let first = clear_of(DROPDOWN);
        after(window, cx, 25);
        let quarter = clear_of(DROPDOWN);
        after(window, cx, 75);
        let whole = clear_of(DROPDOWN);
        assert!(first < 0.05, "the list is clear the moment it opens: {first}");
        assert!(quarter > 0.5 && quarter < 0.95, "a quarter of the way in time is most of the way in sight (outQuint): {quarter}");
        assert!(whole > 0.999, "after the hundred milliseconds it is whole: {whole}");
    })
    .unwrap();
}
