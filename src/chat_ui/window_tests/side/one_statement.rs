//! The card of a side says what it waits for ONCE, and stands on the edges of the field it belongs to (b4647, the pack `pack_heads_cards_and_overlays_1201`): the
//! thought that is being thought has no row while the line under the question says it, and the sheet of a narrow pane is over the left and the right edge of the
//! Thread's field, not four points past them. The words of the field are not asked here: a word is no pin (rule 8). No agent runs: the side is told by hand.

use super::asking_states::{QUESTION, ask, names, up, works};
use super::*;
use std::time::Duration;

/// The rows of a thought that are drawn: `chat-thought-N`, and not the parts that stand inside one (`chat-thought-chevron-N`).
fn thought_rows(boxes: &Boxes) -> Vec<&String> {
    boxes.keys().filter(|name| name.strip_prefix("chat-thought-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))).collect()
}

#[gpui_kit::test]
fn the_thought_that_is_being_thought_has_no_row_while_the_line_says_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, view, standing, _) = up(cx, 860.0, 700.0);
    ask(cx, handle, &view, QUESTION);
    side_hears(cx, &standing, works(QUESTION));
    side_hears(cx, &standing, vec![Event::Thought { text: "Mapping the loader".into() }]);
    // The line comes the Thread's own wait after the thought (`live_line::COME_AFTER`); until it does the row is the one thing that says the side thinks.
    let early = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(!early.contains_key("chat-side-live"), "the line has not come yet: {:?}", names(&early));
    assert!(!thought_rows(&early).is_empty(), "so the thought has its row: {:?}", early.keys().filter(|name| name.contains("thought")).collect::<Vec<_>>());
    crate::widgets::advance_clock(Duration::from_millis(400));
    let boxes = drawn(cx, handle, &view, 860.0, 700.0);
    assert!(boxes.keys().any(|name| name.starts_with("chat-side-live-says-thinking")), "the line says it: {:?}", names(&boxes));
    assert!(thought_rows(&boxes).is_empty(), "and the thought has no row while it does: {:?}", thought_rows(&boxes));
}

#[gpui_kit::test]
fn the_sheet_of_a_narrow_pane_is_over_the_left_and_the_right_edge_of_the_threads_field(cx: &mut TestAppContext) {
    // A Small thread keeps 8 points at each side of its column and a wider one 16 (the strip of the history stands in the margin and takes none of it): the sheet takes
    // what the Thread says (`ChatView::side_card`), so that it is not a margin of its own that agrees with the field's at one width only.
    for width in [400.0, 300.0, 240.0] {
        let (_guard, handle, view, standing, _) = up(cx, width, 600.0);
        ask(cx, handle, &view, QUESTION);
        side_hears(cx, &standing, works(QUESTION));
        let boxes = drawn(cx, handle, &view, width, 600.0);
        assert!(boxes.contains_key("chat-side-sheet"), "{width}: a pane under 480 points has a sheet: {:?}", names(&boxes));
        let sheet = boxes["chat-side-card"];
        let field = boxes.get("chat-field").copied().unwrap_or_else(|| panic!("{width}: the Thread's field: {:?}", boxes.keys().collect::<Vec<_>>()));
        assert!((sheet.0 - field.0).abs() < 0.5, "{width}: the left edge of the sheet {sheet:?} is the left edge of the field {field:?}");
        assert!((sheet.0 + sheet.2 - (field.0 + field.2)).abs() < 0.5, "{width}: the right edge of the sheet {sheet:?} is the right edge of the field {field:?}");
    }
}
