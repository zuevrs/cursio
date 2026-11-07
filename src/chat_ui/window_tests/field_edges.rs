//! What stands round the card, in the states where its height is the one row: the band that takes its place when the Thread's program has
//! ended is as high as the card was where it has room for its line and its two buttons in one row, and takes a second row where it has not
//! (a pane under about 540 points), which is what it did before the row too, with the 80 points of the stacked card to hold it; what stands
//! on the card's top edge, over it and under it, is pinned where the rest of each of them is, and ran on the row from its first commit.

use super::field_glide::{box_of, frames, window_of};
use super::*;
use crate::widgets;

/// The list's height and the card's, in the last frame: the card is not drawn while a band stands in its place.
fn list_and_card() -> (f32, Option<f32>) {
    let list = box_of("chat-transcript").3;
    (list, crate::probe::drawn_of("chat-field").map(|field| field.3))
}

/// What the list over the card gives up when the Thread's program ends in a window of `width`: how much shorter it is with the band in the place of
/// the card, and how high the card was.
fn given_up_at_the_end(cx: &mut TestAppContext, width: f32) -> (f32, f32) {
    let (guard, handle, view) = window_of(cx, width, 700.0);
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    let (before, card) = cx
        .update_window(handle, |_, window, cx| {
            crate::probe::forget();
            frames(&view, window, cx, 1);
            list_and_card()
        })
        .unwrap();
    let card = card.expect("the card is drawn while the program is up");
    let after = cx
        .update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Over], cx));
            view.update(cx, |view, cx| view.sync(cx));
            widgets::advance_clock(std::time::Duration::from_millis(600));
            crate::probe::forget();
            frames(&view, window, cx, 4);
            list_and_card()
        })
        .unwrap();
    assert_eq!(after.1, None, "{width}: the card is not drawn while the band stands in its place");
    drop(guard);
    (before - after.0, card)
}

#[gpui_kit::test]
fn the_band_of_an_ended_thread_is_as_high_as_the_row_where_its_line_and_buttons_fit_in_one_row_and_the_list_does_not_move(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    for width in [1200.0f32, 900.0, 700.0, 600.0, 560.0, 540.0] {
        let (given, card) = given_up_at_the_end(cx, width);
        assert_eq!(card, field::ONE_ROW, "{width}: the card at rest is the one row");
        assert!(given.abs() <= 0.5, "{width}: the band is one row of the card's height, so the list over it is where it was ({given})");
    }
}

#[gpui_kit::test]
fn the_band_takes_a_second_row_where_it_is_too_narrow_for_its_line_and_its_buttons_and_the_list_gives_way_by_what_the_second_row_takes(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // Before the row the card was 80 and held the band's two rows (74.5); the row is 44, so the second row is 30.5 more than the card has.
    // Pinned as the fact that it is (the cure that was chosen is in the report: the row stays from 440 points, the list moves once at the end of
    // a Thread, and no pane of 440 to 530 points loses the row for it).
    for width in [530.0f32, 500.0, 480.0, 440.0, 410.0] {
        let (given, card) = given_up_at_the_end(cx, width);
        assert_eq!(card, field::ONE_ROW, "{width}: the card at rest is the one row");
        assert!((given - 30.5).abs() <= 1.0, "{width}: the band is two rows, 74.5 high, and the list gives way by what it takes over the 44 of the card ({given})");
    }
}
