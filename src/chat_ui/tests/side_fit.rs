//! How tall the card of a side is once it has rows, as data (fix113 p6): `side::fit::wanted` reads what the last paint saw of the list, and `Fit` is what
//! the paint writes. The window's own tests, at 1200, 700 and 410 points, are in `window_tests/side_fit.rs`.

use crate::chat_ui::side::fit::{Fit, LEAST, Sight, wanted};
use crate::chat_ui::side::layout::Place;
use crate::chat_ui::{S1, S3};

/// A sight of the list: how many rows it had, the height of those that were drawn (none for one that was not), and what is not the list's.
fn sight(count: usize, rows: &[Option<f32>], chrome: Option<f32>) -> Sight {
    Sight { epoch: 1, count, rows: rows.to_vec(), chrome }
}

/// The part of a card's height that is not its list: what the window's tests measured for a card with its head and its field (the head, the room
/// between, the field and the edge).
const CHROME: f32 = 130.0;

#[test]
fn a_card_that_has_seen_nothing_keeps_the_height_it_had_or_has_its_least_and_never_more_than_its_room() {
    assert_eq!(wanted(&Sight::default(), None, 600.0), LEAST);
    assert_eq!(wanted(&Sight::default(), Some(300.0), 600.0), 300.0);
    assert_eq!(wanted(&Sight::default(), Some(900.0), 600.0), 600.0, "never more than the room it has");
    assert_eq!(wanted(&Sight::default(), Some(40.0), 600.0), LEAST, "never less than its least where the room has it");
    assert_eq!(wanted(&Sight::default(), None, 100.0), 100.0, "a pane that is lower than the least gives the card all it has");
}

#[test]
fn rows_that_were_all_drawn_make_the_card_as_tall_as_they_and_the_lists_padding_and_what_is_not_the_list_come_to() {
    let seen = sight(2, &[Some(36.0), Some(60.0)], Some(CHROME));
    let height = wanted(&seen, None, 640.0);
    assert_eq!(height, CHROME + S1 + S3 + 36.0 + 60.0 + 2.0, "the card, its list's padding, the two rows and a hair over");
    // One more line of answer is one more line of card.
    let longer = sight(2, &[Some(36.0), Some(84.0)], Some(CHROME));
    assert_eq!(wanted(&longer, None, 640.0) - height, 24.0);
    // What was asked the time before does not matter once every row is known.
    assert_eq!(wanted(&seen, Some(500.0), 640.0), height);
}

#[test]
fn a_card_is_never_less_than_its_least_and_never_more_than_the_room_it_has() {
    let tiny = sight(1, &[Some(4.0)], Some(CHROME));
    assert_eq!(wanted(&tiny, None, 640.0), LEAST, "a row of nothing is not a card of nothing: the field stays in reach");
    let huge = sight(3, &[Some(300.0), Some(300.0), Some(300.0)], Some(CHROME));
    assert_eq!(wanted(&huge, None, 640.0), 640.0, "rows that come to more than the room are the room");
    assert_eq!(wanted(&huge, None, 350.0), 350.0, "and in a sheet the room is the half of the pane");
}

#[test]
fn a_row_that_was_not_drawn_means_an_answer_longer_than_what_the_list_shows_and_the_card_takes_all_its_room() {
    let gap = sight(3, &[Some(40.0), Some(40.0), None], Some(CHROME));
    assert_eq!(wanted(&gap, Some(250.0), 640.0), 640.0);
    let none_drawn = sight(2, &[], Some(CHROME));
    assert_eq!(wanted(&none_drawn, None, 500.0), 500.0, "a list that drew nothing in a card that has rows has more than it can show");
}

#[test]
fn a_list_that_had_no_height_yet_cannot_say_what_is_not_the_list_and_the_card_keeps_its_height() {
    let seen = sight(2, &[Some(36.0), Some(60.0)], None);
    assert_eq!(wanted(&seen, Some(300.0), 640.0), 300.0);
    assert_eq!(wanted(&seen, None, 640.0), LEAST);
    assert_eq!(wanted(&sight(0, &[], Some(CHROME)), Some(300.0), 640.0), 300.0, "and a list with no rows has nothing to fit");
}

/// The list draws what is in view and this much more (`LIST_OVERDRAW` of `MessageScroller`), and a row that begins past that is not drawn.
const OVERDRAW: f32 = 400.0;

/// One frame of a card with rows of these heights in a room of `max`: the render asks for a height, the list is as tall as what the card has left, it
/// draws the rows it has room for and tells how tall they are, and the list tells how tall it is. The height asked, and whether anything was woken.
fn frame(fit: &Fit, rows: &[f32], max: f32) -> (f32, bool) {
    fit.render(rows.len());
    let Place::Card { height: Some(asked), .. } = fit.place(Place::Card { width: 400.0, height: Some(max) }) else { panic!("a card with rows has a height") };
    let viewport = (asked - CHROME).max(0.0);
    let (mut woke, mut top) = (false, S1);
    for (at, row) in rows.iter().enumerate() {
        if top > viewport + OVERDRAW {
            break;
        }
        woke |= fit.row_seen(at, *row);
        top += row;
    }
    woke |= fit.viewport_seen(viewport);
    (asked, woke)
}

/// The frames of a card until it asks for no more of them: each height it asked, and the card is told to be settled within `most` of them.
fn settle(rows: &[f32], max: f32, most: usize) -> Vec<f32> {
    let fit = Fit::new(|_| {});
    let mut asked = Vec::new();
    for _ in 0..most {
        let (height, woke) = frame(&fit, rows, max);
        asked.push(height);
        if !woke {
            return asked;
        }
    }
    panic!("the card did not settle within {most} frames: {asked:?}");
}

#[test]
fn a_card_with_a_short_answer_settles_at_the_height_of_its_rows_in_a_few_frames_and_asks_for_no_more() {
    let heights = settle(&[36.0, 60.0], 640.0, 6);
    let last = *heights.last().expect("a frame");
    assert_eq!(last, CHROME + S1 + S3 + 96.0 + 2.0, "the height of the rows: {heights:?}");
    assert!(heights.len() <= 4, "a few frames: {heights:?}");
    // Settled is settled: a frame more asks the same and wakes nothing.
    let fit = Fit::new(|_| {});
    while frame(&fit, &[36.0, 60.0], 640.0).1 {}
    let (again, woke) = frame(&fit, &[36.0, 60.0], 640.0);
    assert!(!woke && again == last, "{again} woke {woke}");
}

#[test]
fn a_card_with_an_answer_longer_than_its_room_settles_at_the_room_and_never_goes_up_and_down() {
    let rows = [200.0; 10];
    let heights = settle(&rows, 600.0, 6);
    assert_eq!(*heights.last().expect("a frame"), 600.0, "{heights:?}");
    assert!(heights.windows(2).all(|pair| pair[1] >= pair[0]), "it only grows to the room: {heights:?}");
    // Rows that come to a little more than the card has room for are the room too, and the list scrolls inside it.
    let heights = settle(&[300.0, 300.0], 600.0, 6);
    assert_eq!(*heights.last().expect("a frame"), 600.0, "{heights:?}");
}

#[test]
fn an_answer_that_is_written_makes_the_card_grow_a_frame_behind_it_to_the_room_and_no_further() {
    let fit = Fit::new(|_| {});
    let mut rows = vec![36.0, 20.0];
    let mut seen = Vec::new();
    for _ in 0..60 {
        rows[1] += 12.0;
        // Two frames for each line that is written: the card follows what the paint saw, so it is behind by at most the line that came last.
        for _ in 0..2 {
            seen.push(frame(&fit, &rows, 520.0).0);
        }
        let fitted = CHROME + S1 + S3 + rows.iter().sum::<f32>() + 2.0;
        let now = *seen.last().expect("a frame");
        assert!((LEAST..=520.0).contains(&now), "{now}");
        assert!(now <= fitted + 0.01, "the card is never taller than its rows: {now} against {fitted}");
        assert!(fitted.min(520.0) - now <= 12.0 + 0.01, "and never more than the last line behind them: {now} against {fitted}");
    }
    assert_eq!(*seen.last().expect("a frame"), 520.0);
}

#[test]
fn a_sheet_is_fitted_too_and_a_card_that_has_no_rows_is_left_alone() {
    let fit = Fit::new(|_| {});
    fit.render(2);
    let card = Place::Card { width: 400.0, height: None };
    assert_eq!(fit.place(card), card, "a card with only its head and its field is as high as they are");
    // The sheet's room is the half of the pane; its rows fill what they need of it.
    let mut height = 350.0;
    for _ in 0..4 {
        fit.render(2);
        let Place::Sheet { height: asked } = fit.place(Place::Sheet { height: 350.0 }) else { panic!("a sheet stays a sheet") };
        height = asked;
        let viewport = (asked - CHROME).max(0.0);
        fit.row_seen(0, 36.0);
        fit.row_seen(1, 60.0);
        fit.viewport_seen(viewport);
    }
    assert_eq!(height, CHROME + S1 + S3 + 96.0 + 2.0, "less than the half of the pane that it has");
    assert!(height < 350.0);
}
