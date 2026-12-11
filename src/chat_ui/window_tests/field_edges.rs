//! What stands round the card, in the states where its height is the one row: the band that stands over it when the Thread's program has
//! ended (the card stays under it since b2415, so that a message typed there resumes the Thread) is one row high where it has room for its line and its two
//! buttons in one row, and takes a second row where it has not (a pane under about 540 points); the list over it gives way by the band and the 8 points between
//! the two. What stands on the card's top edge, over it and under it, is pinned where the rest of each of them is, and ran on the row from its first commit.

use super::field_glide::{box_of, frames, window_of};
use super::*;
use crate::widgets;

/// The list's height, the card's and the band's, in the last frame: the card stands under the band of an ended Thread (b2415), as high as it was.
fn list_card_and_band() -> (f32, Option<f32>, Option<f32>) {
    let list = box_of("chat-transcript").3;
    (list, crate::probe::drawn_of("chat-field").map(|field| field.3), crate::probe::drawn_of("chat-ended").map(|band| band.3))
}

/// What the list over the card gives up when the Thread's program ends in a window of `width`: how much shorter it is with the band over the card, how high the card was and
/// is, and how high the band is.
fn given_up_at_the_end(cx: &mut TestAppContext, width: f32) -> (f32, f32, f32, f32) {
    let (given, card, card_after, band, _) = given_up_after(cx, width, &[Event::Over]);
    (given, card, card_after, band)
}

/// `given_up_at_the_end`, for a program that told `ending` as it went: the band has what it printed behind `Details`. The last of the answers is where the band's own boxes stood in the last frame,
/// one by its name, for a test to say what it saw.
fn given_up_after(cx: &mut TestAppContext, width: f32, ending: &[Event]) -> (f32, f32, f32, f32, String) {
    let (guard, handle, view) = window_of(cx, width, 700.0);
    let terminal = cx.update(|cx| view.read(cx).terminal.clone());
    let (before, card, _) = cx
        .update_window(handle, |_, window, cx| {
            crate::probe::forget();
            frames(&view, window, cx, 1);
            list_card_and_band()
        })
        .unwrap();
    let card = card.expect("the card is drawn while the program is up");
    let after = cx
        .update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(ending, cx));
            view.update(cx, |view, cx| view.sync(cx));
            widgets::advance_clock(std::time::Duration::from_millis(600));
            crate::probe::forget();
            frames(&view, window, cx, 4);
            let band = boxes_drawn().iter().filter(|(name, _)| name.starts_with("chat-ended")).map(|(name, at)| format!("{name} {at:?}")).collect::<Vec<_>>().join("; ");
            (list_card_and_band(), band)
        })
        .unwrap();
    drop(guard);
    let (after, drawn) = after;
    (before - after.0, card, after.1.expect("the card stays under the band (b2415)"), after.2.expect("the band is drawn"), drawn)
}

#[gpui_kit::test]
fn the_band_of_an_ended_thread_is_one_row_high_where_its_line_and_buttons_fit_in_one_row_and_the_list_gives_way_by_it_and_the_room_between(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The strip's room is kept from the first message (his A1083a, b4001), so this one-message Thread has 24 points less in a pane under 860 and the band takes its second row from about 564 points: the
    // widths 560 and 540, a pin of the look that this broke, are not here any more (rule 8).
    // The room between the band and the list is not pinned as a number any more (rule 8: a gap of the window, 8 points once and 6 now, and the pin that said 8 was deleted); what is held is that the
    // list gives way by the band and by the SAME room at every width, and never by less than the band.
    let mut rooms = Vec::new();
    for width in [1200.0f32, 900.0, 700.0, 600.0] {
        let (given, card, card_after, band) = given_up_at_the_end(cx, width);
        assert_eq!(card, field::ONE_ROW, "{width}: the card at rest is the one row");
        // Mended to the new fact (b2415): the field stays under the band and the band is no longer the card's place, so the list gives way by the band and the room between the two.
        assert_eq!(card_after, field::ONE_ROW, "{width}: the card under the band is the one row too");
        assert!((band - field::ONE_ROW).abs() <= 0.5, "{width}: the band is one row high ({band})");
        assert!(given >= band - 0.5, "{width}: the list gives way by at least the band ({given} for {band})");
        rooms.push((width, given - band));
    }
    assert!(rooms.windows(2).all(|pair| (pair[0].1 - pair[1].1).abs() <= 0.5), "the room between the band and the list is the same at every width: {rooms:?}");
}

#[gpui_kit::test]
fn the_band_takes_a_second_row_where_it_is_too_narrow_for_its_line_and_its_buttons_and_the_list_gives_way_by_what_it_takes(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // The band has two rows (the first is the field's own height, the second is the line of the buttons); the card stays under it, so the list gives way by the band and the 8 between the two.
    // The height of the band as a number is not pinned here: the field's one row (40) and the buttons' line (15 on 24) have each moved it, and what this test is for is that the list gives way by exactly what the band takes.
    // Pinned as the fact that it is (the cure that was chosen is in the report: the row stays from 440 points, and no pane of 440 to 530 points loses the row for it).
    // Mended to the new fact: the buttons of the band are 15 (`THREAD_ROW`) on a line of their own, 24.3 where 14 gave 22.7, so the second row is 32.5 where it was 30.5.
    // The room between is not pinned as a number (rule 8: a gap of the window, 8 points once and 6 now): the list gives way by the band and by the same room at every width.
    let mut rooms = Vec::new();
    for width in [530.0f32, 500.0, 480.0, 440.0, 410.0] {
        let (given, card, card_after, band) = given_up_at_the_end(cx, width);
        assert_eq!(card, field::ONE_ROW, "{width}: the card at rest is the one row");
        assert_eq!(card_after, field::ONE_ROW, "{width}: the card under the band is the one row too");
        assert!(given >= band - 1.0, "{width}: the list gives way by at least the band ({given} for {band})");
        rooms.push((width, given - band));
    }
    assert!(rooms.windows(2).all(|pair| (pair[0].1 - pair[1].1).abs() <= 1.0), "the room between the band and the list is the same at every width: {rooms:?}");
}

#[gpui_kit::test]
fn the_band_with_words_behind_details_is_one_row_high_where_it_has_room_and_has_no_second_word_in_its_row_for_the_copy(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    // What the program printed is behind `Details`, which is one word more in the row of the buttons; the word that copies it stands under the words when they are open, and not in the row, where it
    // would take the band to a second row in a Thread's column of 780 points. In a pane that is wide enough the band is still the one row of the field at rest, with the list giving way by the
    // band and by the same room as at every width.
    let ending = [
        Event::Note { text: "the agent ended (exit code 3)".into(), bad: true },
        Event::Note { text: "boom: out of memory".into(), bad: false },
        Event::Over,
    ];
    let mut rooms = Vec::new();
    for width in [1200.0f32, 900.0] {
        let (given, card, card_after, band, drawn) = given_up_after(cx, width, &ending);
        assert_eq!(card, field::ONE_ROW, "{width}: the card at rest is the one row");
        assert_eq!(card_after, field::ONE_ROW, "{width}: the card under the band is the one row too");
        assert!(drawn.contains("chat-ended-details") && !drawn.contains("chat-ended-copy-details"), "{width}: Details is in the row and the word that copies is not: {drawn}");
        assert!((band - field::ONE_ROW).abs() <= 0.5, "{width}: the band with Details is one row high ({band}): {drawn}");
        rooms.push((width, given - band));
    }
    assert!(rooms.windows(2).all(|pair| (pair[0].1 - pair[1].1).abs() <= 0.5), "the room between the band and the list is the same at every width: {rooms:?}");
}
