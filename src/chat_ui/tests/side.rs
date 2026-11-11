//! Where the card of a side stands over its pane, as data (`build48_side_thread`): the card at the right of a pane that has the room, the sheet
//! over the lower half of one that has not, and the words that the card says. The window's own tests are in `window_tests/side.rs`.

use crate::chat_ui::side::layout::{CARD_LEAST, CARD_MOST, MARGIN, Place, SHEET_BELOW, most_height, place};
use crate::chat_ui::side::{PANE_NAME, sentence};

fn card(width: f32, height: Option<f32>) -> Place {
    Place::Card { width, height }
}

#[test]
fn a_pane_with_room_has_the_card_at_its_right_as_wide_as_its_share_between_the_least_and_the_most() {
    assert_eq!(place((860.0, 700.0), false), card(860.0 * 0.46, None));
    assert_eq!(place((480.0, 700.0), false), card(CARD_LEAST, None), "at the width where the sheet ends the card has its least");
    assert_eq!(place((1440.0, 900.0), false), card(CARD_MOST, None), "a wide pane does not widen it past its most");
    for width in [480.0, 520.0, 700.0, 860.0, 1200.0, 1440.0, 2600.0] {
        let Place::Card { width: wide, .. } = place((width, 800.0), false) else { panic!("a card at {width}") };
        assert!((CARD_LEAST..=CARD_MOST).contains(&wide), "{width}: {wide}");
        assert!(wide <= width - 2.0 * MARGIN, "the margin is kept at {width}");
    }
}

#[test]
fn a_card_with_rows_has_a_height_of_its_own_that_leaves_the_threads_field_in_view() {
    let Place::Card { height: Some(tall), .. } = place((860.0, 700.0), true) else { panic!("a height") };
    assert_eq!(tall, 700.0 - 140.0 - MARGIN);
    let Place::Card { height: Some(small), .. } = place((860.0, 300.0), true) else { panic!("a height") };
    assert_eq!(small, 220.0, "a list is not left less than its least");
    let Place::Card { height: Some(most), .. } = place((860.0, 2400.0), true) else { panic!("a height") };
    assert_eq!(most, 640.0);
    let Place::Card { height: Some(low), .. } = place((860.0, 240.0), true) else { panic!("a height") };
    assert!(low <= 240.0 - 2.0 * MARGIN, "a pane that is lower than the least keeps its margin: {low}");
}

#[test]
fn a_pane_under_the_width_of_a_card_has_a_sheet_over_its_lower_half() {
    assert_eq!(SHEET_BELOW, 480.0);
    assert_eq!(place((479.0, 700.0), false), Place::Sheet { height: 350.0 });
    assert_eq!(place((410.0, 700.0), true), Place::Sheet { height: 350.0 }, "rows make no difference to a sheet: it has its half");
    assert_eq!(place((300.0, 500.0), false), Place::Sheet { height: 250.0 });
    // A pane that is low has the sheet's least, and never more than the pane less the margin.
    assert_eq!(place((300.0, 300.0), false), Place::Sheet { height: 200.0 });
    assert_eq!(place((300.0, 150.0), false), Place::Sheet { height: 150.0 - MARGIN });
}

#[test]
fn a_sheet_that_is_as_tall_as_what_it_says_is_held_to_the_pane_less_its_margins() {
    assert_eq!(most_height((300.0, 500.0)), 500.0 - 2.0 * MARGIN, "the pane less the margin over and under the card");
    assert_eq!(most_height((300.0, 20.0)), 1.0, "a pane that is lower than its margins still has a card of a point, and never a negative height");
    assert_eq!(most_height((0.0, 0.0)), 700.0 - 2.0 * MARGIN, "an unmeasured pane is a roomy one, so that the first frame is not drawn flat");
}

#[test]
fn a_pane_that_is_not_measured_yet_is_taken_as_a_roomy_one() {
    assert_eq!(place((0.0, 0.0), false), card(860.0 * 0.46, None));
    assert_eq!(place((0.0, 500.0), false), card(860.0 * 0.46, None), "a half-measured pane is not measured");
}

#[test]
fn a_reason_is_said_as_a_sentence_whichever_way_it_was_worded() {
    assert_eq!(sentence("it did not open within a minute"), "It did not open within a minute.");
    assert_eq!(sentence("Codex did not take `read-only` for its `sandbox`: it cannot be asked on the side, which only reads."), "Codex did not take `read-only` for its `sandbox`: it cannot be asked on the side, which only reads.");
    assert_eq!(sentence("  it ended  "), "It ended.");
    assert_eq!(sentence("Why?"), "Why?");
    assert_eq!(sentence(""), "");
    assert_eq!(sentence("\u{e9}chec"), "\u{c9}chec.", "a capital is the letter's own, not the first byte's");
}

#[test]
fn the_pane_of_a_side_has_a_name_that_is_no_one_s_tab() {
    // The window that starts later closes the panes with this name that it finds on the server (`workspace/panes`), so it is not a name
    // that a person gives a tab or an agent gives itself.
    assert_eq!(PANE_NAME, "Side question");
}
