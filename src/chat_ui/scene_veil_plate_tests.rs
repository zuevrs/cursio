//! The plate of the veil (`scene_veil::plate`, row `under_words` of the pack `scenes_originals_1to1`): in the empty room the veil is a plate round the block of words in the middle of the pane and not a band down
//! the whole card, it grows to the whole card as the room's calm rises, and it is held to its edges: the numbers that are not numbers, a card with no size, a card of any size.

use super::*;

fn card() -> Rect {
    Rect::new(0.0, -36.0, 1280.0, 836.0)
}

/// The words of an empty room as the Thread measures them: 300 points of room over the block, and the same under it.
fn block() -> Option<(f32, f32)> {
    Some((300.0, 536.0))
}

/// The plate's alpha at the point (`x`, `y`) of the room: the sample that holds it.
fn alpha(plate: &Plate, card: Rect, x: f32, y: f32) -> u8 {
    let column = (((x - card.x) / card.w * plate.cols as f32).floor() as usize).min(plate.cols - 1);
    let row = (((y - card.y) / card.h * plate.rows as f32).floor() as usize).min(plate.rows - 1);
    plate.veil[row * plate.cols + column]
}

fn made(words: Option<(f32, f32)>, tall: f32) -> Plate {
    plate(card(), 640.0, 780.0, 1.0, 0.5, words, tall).expect("a plate for a card with a size")
}

// ---- how far the veil has risen at a height ------------------------------------------------------------------

#[test]
fn the_veil_of_the_empty_room_is_whole_at_the_words_and_a_little_past_them_and_none_a_feather_past_that() {
    let (first, last) = (300.0, 536.0);
    for y in [first, 400.0, last, first - PAD_Y, last + PAD_Y] {
        assert_eq!(rise_at(y, card(), block(), 0.0), 1.0, "at {y}");
    }
    for y in [first - PAD_Y - FEATHER_Y, first - PAD_Y - FEATHER_Y - 1.0, last + PAD_Y + FEATHER_Y, last + PAD_Y + FEATHER_Y + 1.0, -36.0, 800.0] {
        assert_eq!(rise_at(y, card(), block(), 0.0), 0.0, "at {y}");
    }
    assert!((rise_at(first - PAD_Y - FEATHER_Y / 2.0, card(), block(), 0.0) - 0.5).abs() < 1e-6, "half way up is half");
    assert!((rise_at(last + PAD_Y + FEATHER_Y / 2.0, card(), block(), 0.0) - 0.5).abs() < 1e-6, "and half way down");
    // It only falls on the way out, either way.
    let mut before = 1.0f32;
    for step in 0..=100 {
        let at = rise_at(first - PAD_Y - step as f32 * FEATHER_Y / 100.0, card(), block(), 0.0);
        assert!(at <= before + 1e-6 && (0.0..=1.0).contains(&at), "{before} then {at}");
        before = at;
    }
}

#[test]
fn the_veil_grows_to_the_whole_card_as_the_room_grows_calm_and_never_shrinks_on_the_way() {
    let height = |tall: f32| (0..=160).filter(|step| rise_at(-36.0 + *step as f32 * 836.0 / 160.0, card(), block(), tall) > 0.5).count();
    let mut before = 0;
    for step in 0..=20 {
        let now = height(step as f32 / 20.0);
        assert!(now >= before, "more calm covers no less of the card: {before} then {now}");
        before = now;
    }
    for y in [-36.0, -35.0, 0.0, 300.0, 700.0, 799.0, 800.0] {
        assert_eq!(rise_at(y, card(), block(), 1.0), 1.0, "behind a conversation the veil is whole all the way down, at {y}");
    }
    assert!(rise_at(-36.0, card(), block(), 0.0) < 0.001, "and none at the top of an empty room");
    // A calm that is outside 0 to 1 is held to it.
    assert_eq!(rise_at(0.0, card(), block(), 7.0), 1.0);
    assert_eq!(rise_at(0.0, card(), block(), -3.0), rise_at(0.0, card(), block(), 0.0));
}

#[test]
fn a_rise_that_is_asked_of_numbers_that_are_not_numbers_is_the_whole_veil_never_a_panic() {
    assert_eq!(rise_at(100.0, card(), None, 0.0), 1.0, "words that cannot be told are the whole card");
    for words in [(f32::NAN, 500.0), (300.0, f32::NAN), (f32::INFINITY, 500.0), (300.0, f32::NEG_INFINITY)] {
        assert_eq!(rise_at(0.0, card(), Some(words), 0.0), 1.0, "{words:?}");
    }
    assert_eq!(rise_at(0.0, card(), block(), f32::NAN), 1.0, "a calm that is not a number");
    assert_eq!(rise_at(f32::NAN, card(), block(), 0.0), 1.0, "a place that is not a number");
    assert_eq!(rise_at(0.0, Rect::new(0.0, f32::NAN, 100.0, 100.0), block(), 0.0), 1.0);
    assert_eq!(rise_at(0.0, Rect::new(0.0, 0.0, 100.0, f32::INFINITY), block(), 0.0), 1.0);
    // The words said the wrong way round are the same words.
    assert_eq!(rise_at(250.0, card(), Some((536.0, 300.0)), 0.0), rise_at(250.0, card(), block(), 0.0));
    // Words that stand outside the card, or are no height at all, are still words that can be told.
    assert_eq!(rise_at(0.0, card(), Some((-5000.0, -4000.0)), 0.0), 0.0);
    assert_eq!(rise_at(400.0, card(), Some((400.0, 400.0)), 0.0), 1.0);
}

// ---- the plate ---------------------------------------------------------------------------------------------

#[test]
fn the_plate_of_the_empty_room_is_a_veil_round_the_block_and_the_scene_whole_over_it_under_it_and_beside_it() {
    let (card, plate) = (card(), made(block(), 0.0));
    assert_eq!(plate.veil.len(), plate.cols * plate.rows);
    // At the block, in the column, what the words bear: half of the scene shows, so half of the veil lies there.
    assert_eq!(alpha(&plate, card, 640.0, 400.0), 128);
    assert_eq!(alpha(&plate, card, 640.0, 300.0), 128);
    assert_eq!(alpha(&plate, card, 640.0, 530.0), 128);
    // Over it and under it the scene is whole, in the column too.
    for y in [-30.0, 0.0, 100.0, 150.0, 700.0, 790.0] {
        assert_eq!(alpha(&plate, card, 640.0, y), 0, "over or under the block at {y}");
    }
    // Beside the column the scene is whole at every height, the block's own included.
    for y in [-30.0, 300.0, 400.0, 790.0] {
        for x in [5.0, 100.0, 1180.0, 1275.0] {
            assert_eq!(alpha(&plate, card, x, y), 0, "beside the column at ({x}, {y})");
        }
    }
}

#[test]
fn the_plate_comes_in_smoothly_each_way_and_has_no_step_in_it() {
    let plate = made(block(), 0.0);
    // Down the middle of the column from the top to the middle of the block the veil only comes in, and from there to the foot it only goes.
    let middle: Vec<u8> = (0..plate.rows).map(|row| plate.veil[row * plate.cols + plate.cols / 2]).collect();
    let at = middle.iter().position(|alpha| *alpha == 128).expect("a row at the block");
    let last = middle.iter().rposition(|alpha| *alpha == 128).expect("a row at the block");
    assert!(middle[..=at].windows(2).all(|pair| pair[0] <= pair[1]), "{middle:?}");
    assert!(middle[last..].windows(2).all(|pair| pair[0] >= pair[1]), "{middle:?}");
    // And no sample is more than a few steps from its neighbour: a feather is more than ten samples, and the step of the alpha between two is under a tenth of the swing.
    let swing = 128.0f32;
    for row in 0..plate.rows {
        for column in 1..plate.cols {
            let (before, now) = (plate.veil[row * plate.cols + column - 1], plate.veil[row * plate.cols + column]);
            assert!((f32::from(before) - f32::from(now)).abs() <= swing * 0.2, "a step across at row {row}, column {column}: {before} then {now}");
        }
    }
    for column in 0..plate.cols {
        for row in 1..plate.rows {
            let (before, now) = (plate.veil[(row - 1) * plate.cols + column], plate.veil[row * plate.cols + column]);
            assert!((f32::from(before) - f32::from(now)).abs() <= swing * 0.2, "a step down at row {row}, column {column}: {before} then {now}");
        }
    }
}

#[test]
fn behind_a_conversation_the_plate_is_the_band_of_the_column_all_the_way_down() {
    let (card, plate) = (card(), made(block(), 1.0));
    for y in [-30.0, 0.0, 150.0, 400.0, 700.0, 790.0] {
        assert_eq!(alpha(&plate, card, 640.0, y), 128, "the column at {y}");
        assert_eq!(alpha(&plate, card, 5.0, y), 0, "the margin at {y}");
    }
    // Words that cannot be told are the same: the whole column is under the veil.
    assert_eq!(made(None, 0.0), plate);
    assert_eq!(made(Some((f32::NAN, 2.0)), 0.0), plate);
}

#[test]
fn a_plate_is_one_of_the_most_samples_for_a_card_of_any_size_and_none_for_a_card_with_no_size() {
    let sizes = |card: Rect| plate(card, card.w / 2.0, 780.0, 1.0, 0.5, block(), 0.0).map(|plate| (plate.cols, plate.rows, plate.veil.len()));
    assert_eq!(sizes(Rect::new(0.0, 0.0, 12.0, 6.0)), Some((2, 1, 2)));
    assert_eq!(sizes(Rect::new(0.0, 0.0, 0.5, 0.5)), Some((1, 1, 1)), "a hair of a card is one sample");
    let huge = sizes(Rect::new(0.0, 0.0, 200_000.0, 200_000.0)).expect("a plate for a huge card");
    assert_eq!((huge.0, huge.1, huge.2), (MOST_ACROSS, MOST_DOWN, MOST_ACROSS * MOST_DOWN));
    for none in [
        Rect::new(0.0, 0.0, 0.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Rect::new(0.0, 0.0, -100.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, -100.0),
        Rect::new(f32::NAN, 0.0, 100.0, 100.0),
        Rect::new(0.0, f32::NAN, 100.0, 100.0),
        Rect::new(0.0, 0.0, f32::INFINITY, 100.0),
        Rect::new(0.0, 0.0, 100.0, f32::INFINITY),
        Rect::new(0.0, 0.0, f32::NAN, f32::NAN),
    ] {
        assert_eq!(sizes(none), None, "{none:?}");
    }
}

#[test]
fn what_the_plate_is_asked_of_numbers_that_are_not_numbers_is_a_plate_with_veil_on_it_never_a_panic() {
    let card = card();
    let mut cases = Vec::new();
    for outside in [f32::NAN, f32::INFINITY, -1.0, 2.0] {
        cases.push(plate(card, 640.0, 780.0, outside, 0.5, block(), 0.0));
    }
    for under in [f32::NAN, f32::INFINITY, -1.0, 2.0] {
        cases.push(plate(card, 640.0, 780.0, 1.0, under, block(), 0.0));
    }
    for column in [f32::NAN, 0.0, -5.0, f32::INFINITY] {
        cases.push(plate(card, 640.0, column, 1.0, 0.5, block(), 0.0));
    }
    cases.push(plate(card, f32::NAN, 780.0, 1.0, 0.5, block(), 0.0));
    cases.push(plate(card, 640.0, 780.0, 1.0, 0.5, block(), f32::NAN));
    for case in cases {
        let plate = case.expect("a card with a size has a plate whatever the numbers are");
        assert_eq!(plate.veil.len(), plate.cols * plate.rows);
    }
    // A scene that is not a number of shown at all is a veil that is all there is.
    assert!(plate(card, 640.0, 780.0, f32::NAN, f32::NAN, block(), 1.0).expect("a plate").veil.iter().all(|alpha| *alpha == 255));
    // And one that shows whole everywhere has no veil on it.
    assert!(plate(card, 640.0, 780.0, 1.0, 1.0, block(), 0.0).expect("a plate").veil.iter().all(|alpha| *alpha == 0));
}

#[test]
fn a_narrow_pane_is_all_column_and_the_plate_is_the_block_across_the_whole_of_it() {
    let narrow = Rect::new(0.0, -36.0, 500.0, 836.0);
    let plate = plate(narrow, 250.0, 780.0, 1.0, 0.5, block(), 0.0).expect("a plate");
    for x in [2.0, 250.0, 498.0] {
        assert_eq!(alpha(&plate, narrow, x, 400.0), 128, "the column fills the pane at {x}");
        assert_eq!(alpha(&plate, narrow, x, 0.0), 0, "and the scene shows over the block at {x}");
    }
}

// ---- the picture of it -------------------------------------------------------------------------------------

#[test]
fn the_plate_is_given_to_the_window_as_blue_green_red_and_alpha_with_the_veil_as_alpha() {
    let plate = Plate { cols: 2, rows: 1, veil: vec![0, 200] };
    assert_eq!(plate.bgra([10, 20, 30]), vec![30, 20, 10, 0, 30, 20, 10, 200]);
    assert!(Plate { cols: 0, rows: 0, veil: Vec::new() }.bgra([1, 2, 3]).is_empty());
}
