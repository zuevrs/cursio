//! Where the card of a side stands over its pane, as data (`build48_side_thread`): the card at the right of a pane that has the room, the sheet
//! over the lower half of one that has not, and the words that the card says. The window's own tests are in `window_tests/side.rs`.

use crate::chat_ui::side::layout::{CARD_LEAST, CARD_MOST, MARGIN, Place, SHEET_BELOW, most_height, place, sheet_foot};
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
    // The new fact: the room over the Thread's field is the most (the pane less the margin over and under it), as a card's is; it was the pane less the margin
    // at its foot, 138.
    assert_eq!(place((300.0, 150.0), false), Place::Sheet { height: 150.0 - 2.0 * MARGIN });
}

#[test]
fn a_sheet_has_the_room_over_the_threads_field_that_a_card_with_rows_has() {
    for height in [150.0, 240.0, 300.0, 372.0, 500.0, 700.0, 900.0, 2400.0] {
        let Place::Card { height: Some(card), .. } = place((860.0, height), true) else { panic!("a card with rows at {height}") };
        assert_eq!(most_height((300.0, height)), card, "{height}: the sheet that says as much as it has to say is held to the room of a card");
        let Place::Sheet { height: sheet } = place((300.0, height), true) else { panic!("a sheet at {height}") };
        assert!(sheet <= card, "{height}: its half of the pane is never more than that room: {sheet} of {card}");
    }
}

#[test]
fn a_sheet_that_is_as_tall_as_what_it_says_is_held_to_the_room_over_the_threads_field() {
    // The new fact: the pane less the 140 points that the Thread's field keeps and the margin over the sheet (it was the pane less its margins).
    assert_eq!(most_height((300.0, 500.0)), 500.0 - 140.0 - MARGIN, "the room of a card with rows");
    assert_eq!(most_height((300.0, 20.0)), 1.0, "a pane that is lower than its margins still has a card of a point, and never a negative height");
    assert_eq!(most_height((0.0, 0.0)), 700.0 - 140.0 - MARGIN, "an unmeasured pane is a roomy one, so that the first frame is not drawn flat");
}

#[test]
fn the_foot_of_a_sheet_stands_above_the_room_that_the_threads_field_keeps_unless_the_pane_is_too_low_for_it() {
    // Room enough (a card with rows ends 140 points over the foot of the pane at the most, from 372 points up): the foot is there, for the sheet that has its
    // half of the pane and for the one that says as much as it has to say, and the Thread's field is not under it.
    for height in [372.0, 400.0, 500.0, 600.0, 700.0, 1200.0, 2400.0] {
        let Place::Sheet { height: half } = place((400.0, height), false) else { panic!("a sheet at {height}") };
        for high in [half, most_height((400.0, height))] {
            assert_eq!(sheet_foot((400.0, height), high), 140.0, "{height} high, a sheet of {high}");
        }
    }
    // A pane that cannot hold the sheet over that room with its margin over it lowers the sheet, as little as it must; its top is never over the pane's.
    assert_eq!(sheet_foot((400.0, 300.0), 200.0), 300.0 - MARGIN - 200.0);
    assert_eq!(sheet_foot((400.0, 300.0), 220.0), 300.0 - MARGIN - 220.0);
    // A pane lower than the sheet and its margins has the margin at the foot, as the sheet always had.
    assert_eq!(sheet_foot((400.0, 150.0), 126.0), MARGIN);
    assert_eq!(sheet_foot((400.0, 20.0), 1.0), MARGIN);
    // A pane that is not measured is a roomy one.
    assert_eq!(sheet_foot((0.0, 0.0), 350.0), 140.0);
    // The sheet and its foot together never leave the pane: the top is at 12 points or lower, whatever the pane.
    for height in [100.0, 150.0, 240.0, 300.0, 372.0, 500.0, 700.0, 900.0] {
        let Place::Sheet { height: high } = place((300.0, height), false) else { panic!("a sheet at {height}") };
        let top = height - sheet_foot((300.0, height), high) - high;
        assert!(top >= MARGIN - 0.001, "{height}: the sheet of {high} stands from {top}");
    }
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
