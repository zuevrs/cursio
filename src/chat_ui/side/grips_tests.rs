//! The person's hand on the card of a side, as data (`build279_side_card_moves_and_resizes`): where a card stands once it was carried or sized, what a drag of the
//! head or of an edge makes of the record, and the clamps that keep the card in its pane. What the window does with a real drag is in `window_tests/side/hand.rs`.

use super::fit::LEAST;
use super::layout::{CARD_LEAST, CARD_MOST, Grip, Held, MARGIN, Place, Stand, carried, dragged, place, stand};
use crate::config::SideCardState;

const PANE: (f32, f32) = (1200.0, 800.0);

fn made(dx: f32, dy: f32, width: Option<f32>, height: Option<f32>) -> Option<SideCardState> {
    Some(SideCardState { dx, dy, width, height })
}

/// The card as the window lays it out for `made`, in a pane of `room` with no rows, as high as `high` was drawn: its box as (left, top, right, bottom).
fn boxed(room: (f32, f32), record: Option<SideCardState>, high: f32) -> (f32, f32, f32, f32) {
    let stood = stand(place(room, false), room, record.as_ref(), (0.0, high));
    let Place::Card { width, height } = stood.place else { panic!("a card in a pane of {room:?}") };
    let (left, top) = (room.0 - stood.right - width, stood.top);
    (left, top, left + width, top + height.unwrap_or(high))
}

fn held(grip: Grip, from: (f32, f32), size: (f32, f32), carried: (f32, f32), before: Option<SideCardState>) -> Held {
    Held { grip, from, size, carried, before }
}

#[test]
fn a_card_that_nobody_took_stands_where_it_comes() {
    for rows in [false, true] {
        let came = place(PANE, rows);
        let expected = Stand { place: came, right: MARGIN, top: MARGIN, given: None };
        assert_eq!(stand(came, PANE, None, (0.0, 0.0)), expected, "rows {rows}");
        assert_eq!(stand(came, PANE, None, (440.0, 300.0)), expected, "rows {rows}: what was drawn changes nothing for a card nobody took");
        // A record that says nothing is the same card.
        assert_eq!(stand(came, PANE, Some(&SideCardState::default()), (440.0, 300.0)), expected, "rows {rows}");
    }
}

#[test]
fn a_card_that_was_carried_stands_that_far_from_the_right_margin_and_the_top_margin() {
    let record = made(-100.0, 40.0, None, None);
    let stood = stand(place(PANE, false), PANE, record.as_ref(), (CARD_MOST, 250.0));
    assert_eq!((stood.right, stood.top), (MARGIN + 100.0, MARGIN + 40.0));
    assert_eq!(stood.place, place(PANE, false), "carried, it is as wide as it came and as high as its head and its field");
    assert_eq!(stood.given, None);
}

#[test]
fn a_card_is_never_carried_past_the_margins_of_its_pane() {
    let size = (CARD_MOST, 250.0);
    // Far to the left: its left edge is at the left margin.
    let far = stand(place(PANE, false), PANE, made(-5000.0, 0.0, None, None).as_ref(), size);
    assert_eq!(PANE.0 - far.right - CARD_MOST, MARGIN, "{far:?}");
    // To the right, and up, there is nothing past the margin: the card is where it comes.
    let beyond = stand(place(PANE, false), PANE, made(300.0, -50.0, None, None).as_ref(), size);
    assert_eq!((beyond.right, beyond.top), (MARGIN, MARGIN));
    // Far down: its foot is at the margin over the foot of the pane.
    let low = stand(place(PANE, false), PANE, made(0.0, 5000.0, None, None).as_ref(), size);
    assert_eq!(low.top + 250.0, PANE.1 - MARGIN, "{low:?}");
    // A number that is not one (a hand wrote it) carries nothing.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let odd = stand(place(PANE, false), PANE, made(bad, bad, None, None).as_ref(), size);
        assert!(odd.right.is_finite() && odd.top.is_finite(), "{bad}: {odd:?}");
        assert!(odd.right >= MARGIN && odd.top >= MARGIN && PANE.0 - odd.right - CARD_MOST >= MARGIN - 0.001, "{bad}: {odd:?}");
    }
}

#[test]
fn a_width_that_the_hand_made_is_held_between_the_least_a_card_is_wide_and_the_room() {
    let wide = |record: Option<SideCardState>, room: (f32, f32)| match stand(place(room, false), room, record.as_ref(), (0.0, 0.0)).place {
        Place::Card { width, .. } => width,
        other => panic!("a card in {room:?}: {other:?}"),
    };
    // More than the card comes with, which is its most: the hand may go on up to the pane less its margins.
    assert_eq!(wide(made(0.0, 0.0, Some(700.0), None), PANE), 700.0);
    assert_eq!(wide(made(0.0, 0.0, Some(5000.0), None), PANE), PANE.0 - 2.0 * MARGIN, "the room is the pane less its margin at each side");
    assert_eq!(wide(made(0.0, 0.0, Some(100.0), None), PANE), CARD_LEAST);
    assert_eq!(wide(made(0.0, 0.0, Some(f32::NAN), None), PANE), CARD_MOST, "a width that is not a number is the width the card comes with");
    // In the narrowest pane that has a card the room is 456, and a width is held to it.
    assert_eq!(wide(made(0.0, 0.0, Some(5000.0), None), (480.0, 700.0)), 456.0);
    // A card nobody sized is as wide as it came.
    assert_eq!(wide(None, PANE), CARD_MOST);
    assert_eq!(wide(made(-20.0, 5.0, None, None), (860.0, 700.0)), 860.0 * 0.46);
}

#[test]
fn a_height_that_the_hand_made_is_the_cards_height_between_the_least_and_the_room_with_rows_or_without() {
    for rows in [false, true] {
        let tall = |height: f32| stand(place(PANE, rows), PANE, made(0.0, 0.0, None, Some(height)).as_ref(), (0.0, 0.0));
        let at = tall(400.0);
        assert_eq!((at.given, at.place), (Some(400.0), Place::Card { width: CARD_MOST, height: Some(400.0) }), "rows {rows}");
        assert_eq!(tall(9000.0).given, Some(PANE.1 - 2.0 * MARGIN), "rows {rows}: the room is the pane less its margin over and under");
        assert_eq!(tall(50.0).given, Some(LEAST), "rows {rows}: the head, a row and the field are in it");
        assert_eq!(tall(f32::NAN).given, None, "rows {rows}: a height that is not a number is the height the card comes with");
    }
    // A pane that is lower than the least has the room it has, which is less, and nothing panics.
    let low = stand(place((600.0, 150.0), false), (600.0, 150.0), made(0.0, 0.0, None, Some(500.0)).as_ref(), (0.0, 0.0));
    assert_eq!(low.given, Some(150.0 - 2.0 * MARGIN));
}

#[test]
fn a_card_with_rows_is_no_taller_than_the_room_under_its_top() {
    let pane = (860.0, 700.0);
    let Place::Card { height: Some(room), .. } = place(pane, true) else { panic!("a card with rows has a room") };
    let at_rest = stand(place(pane, true), pane, None, (396.0, 300.0));
    assert_eq!(at_rest.place, place(pane, true), "not carried, the room is the one it came with");
    let low = stand(place(pane, true), pane, made(0.0, 300.0, None, None).as_ref(), (396.0, 300.0));
    let Place::Card { height: Some(under), .. } = low.place else { panic!("a card with rows has a room") };
    assert_eq!(under, pane.1 - 2.0 * MARGIN - 300.0, "from its top to the margin over the foot of the pane");
    assert!(under < room, "{under} of {room}");
    // Carried so low that nothing is left, it still has a point of room and never a negative height.
    let lowest = stand(place(pane, true), pane, made(0.0, 9000.0, None, None).as_ref(), (396.0, 0.0));
    let Place::Card { height: Some(least), .. } = lowest.place else { panic!("a card with rows has a room") };
    assert!(least >= 1.0, "{least}");
}

#[test]
fn a_card_that_was_made_taller_is_carried_down_as_far_as_its_height_lets_it() {
    let record = made(0.0, 5000.0, None, Some(400.0));
    let stood = stand(place(PANE, false), PANE, record.as_ref(), (CARD_MOST, 0.0));
    assert_eq!(stood.top + 400.0, PANE.1 - MARGIN, "the height that was made, not the height that was drawn, is what holds it: {stood:?}");
    // A card as big as the room has none to be carried in.
    let whole = stand(place(PANE, false), PANE, made(-5000.0, 5000.0, Some(5000.0), Some(5000.0)).as_ref(), (0.0, 0.0));
    assert_eq!((whole.right, whole.top), (MARGIN, MARGIN), "{whole:?}");
}

#[test]
fn a_sheet_is_not_carried_and_not_sized() {
    let pane = (400.0, 700.0);
    let sheet = place(pane, false);
    assert!(matches!(sheet, Place::Sheet { .. }));
    let record = made(-100.0, 40.0, Some(500.0), Some(300.0));
    assert_eq!(stand(sheet, pane, record.as_ref(), (376.0, 200.0)), Stand { place: sheet, right: MARGIN, top: MARGIN, given: None });
}

#[test]
fn a_pane_that_is_made_small_holds_the_card_back_and_one_made_big_gives_it_back_where_it_was_put() {
    let record = made(-500.0, 120.0, Some(600.0), Some(420.0));
    let big = boxed((1400.0, 900.0), record, 420.0);
    let small = boxed((700.0, 500.0), record, 420.0);
    let again = boxed((1400.0, 900.0), record, 420.0);
    assert_eq!(big, again, "the record was never written over: the card is back where it was put");
    // Held back inside the small pane, all of it, within the margin.
    assert!(small.0 >= MARGIN - 0.001 && small.1 >= MARGIN - 0.001 && small.2 <= 700.0 - MARGIN + 0.001 && small.3 <= 500.0 - MARGIN + 0.001, "{small:?}");
    // Where it was put in the big one: 500 from the right margin, 120 from the top, 600 wide and 420 high.
    assert_eq!(big, (1400.0 - MARGIN + -500.0 - 600.0, MARGIN + 120.0, 1400.0 - MARGIN - 500.0, MARGIN + 120.0 + 420.0));
}

#[test]
fn the_pane_that_is_not_measured_yet_is_a_roomy_one_for_the_hand_too() {
    let came = place((0.0, 0.0), false);
    let stood = stand(came, (0.0, 0.0), made(-100.0, 30.0, Some(500.0), Some(300.0)).as_ref(), (0.0, 0.0));
    assert_eq!((stood.right, stood.top, stood.given), (MARGIN + 100.0, MARGIN + 30.0, Some(300.0)));
    assert_eq!(stood.place, Place::Card { width: 500.0, height: Some(300.0) });
    assert_eq!(carried((0.0, 0.0), made(-100.0, 30.0, None, None).as_ref(), (440.0, 200.0)), (-100.0, 30.0));
}

#[test]
fn the_head_carries_the_card_by_the_pointer_and_never_past_the_pane() {
    let size = (CARD_MOST, 300.0);
    let from = (900.0, 100.0);
    let take = |to: (f32, f32)| dragged(PANE, &held(Grip::Head, from, size, (0.0, 0.0), None), to);
    assert_eq!(take((800.0, 150.0)), made(-100.0, 50.0, None, None), "left by 100 and down by 50: the card goes where the pointer went");
    // Past the left margin: the card stops at it, its left edge 12 from the pane's.
    assert_eq!(take((-5000.0, 100.0)), made(-(PANE.0 - 2.0 * MARGIN - CARD_MOST), 0.0, None, None));
    // Past the foot: the card's foot is at the margin.
    assert_eq!(take((900.0, 9000.0)), made(0.0, PANE.1 - 2.0 * MARGIN - 300.0, None, None));
    // To the right of where it came and above it there is no room: the card is as it came, and a card as it came has no record.
    assert_eq!(take((3000.0, -3000.0)), None);
    assert_eq!(take(from), None, "nothing moved");
}

#[test]
fn the_head_keeps_the_size_that_the_hand_gave_and_carries_from_where_the_card_is_drawn() {
    let before = made(-40.0, 10.0, Some(500.0), Some(380.0));
    let start = held(Grip::Head, (700.0, 60.0), (500.0, 380.0), (-40.0, 10.0), before);
    assert_eq!(dragged(PANE, &start, (650.0, 100.0)), made(-90.0, 50.0, Some(500.0), Some(380.0)));
    // A record from a bigger pane that the pane could not hold: the card is drawn held back, the press measures from there, and the first move does not jump.
    let narrow = (700.0, 600.0);
    let stale = made(-900.0, 0.0, None, None);
    let at = carried(narrow, stale.as_ref(), (CARD_MOST, 300.0));
    assert_eq!(at, (-(700.0 - 2.0 * MARGIN - CARD_MOST), 0.0));
    let start = held(Grip::Head, (300.0, 40.0), (CARD_MOST, 300.0), at, stale);
    assert_eq!(dragged(narrow, &start, (310.0, 40.0)), made(at.0 + 10.0, 0.0, None, None));
}

#[test]
fn the_left_edge_makes_the_card_wider_to_the_left_and_keeps_its_right_edge() {
    let before = made(-60.0, 20.0, None, None);
    let take = |to: (f32, f32)| dragged(PANE, &held(Grip::Left, (700.0, 300.0), (CARD_MOST, 300.0), (-60.0, 20.0), before), to);
    // The pointer 100 to the left: 100 wider; where the card stands from the right margin does not change, so only its left edge moved.
    assert_eq!(take((600.0, 300.0)), made(-60.0, 20.0, Some(CARD_MOST + 100.0), None));
    // The most is the room to the left of the card's right edge, which is the pane less the margins less how far the card was carried.
    assert_eq!(take((-5000.0, 300.0)), made(-60.0, 20.0, Some(PANE.0 - 2.0 * MARGIN - 60.0), None));
    // The least is what a card needs to be read.
    assert_eq!(take((5000.0, 300.0)), made(-60.0, 20.0, Some(CARD_LEAST), None));
    // The height is not the left edge's to change.
    let tall = made(-60.0, 20.0, None, Some(350.0));
    assert_eq!(dragged(PANE, &held(Grip::Left, (700.0, 300.0), (CARD_MOST, 350.0), (-60.0, 20.0), tall), (650.0, 900.0)), made(-60.0, 20.0, Some(CARD_MOST + 50.0), Some(350.0)));
}

#[test]
fn the_bottom_edge_makes_the_card_taller_and_keeps_its_top() {
    let before = made(0.0, 50.0, Some(500.0), None);
    let take = |to: (f32, f32)| dragged(PANE, &held(Grip::Bottom, (900.0, 400.0), (500.0, 300.0), (0.0, 50.0), before), to);
    assert_eq!(take((100.0, 500.0)), made(0.0, 50.0, Some(500.0), Some(400.0)), "100 lower, 100 taller; the side of the pointer does not matter");
    assert_eq!(take((900.0, 9000.0)), made(0.0, 50.0, Some(500.0), Some(PANE.1 - 2.0 * MARGIN - 50.0)), "the most reaches the margin over the foot of the pane");
    assert_eq!(take((900.0, -9000.0)), made(0.0, 50.0, Some(500.0), Some(LEAST)), "the least has the head, a row and the field in it");
}

#[test]
fn the_corner_makes_the_card_wider_and_taller_at_once() {
    let take = |to: (f32, f32)| dragged(PANE, &held(Grip::Corner, (700.0, 400.0), (CARD_MOST, 300.0), (0.0, 0.0), None), to);
    assert_eq!(take((620.0, 450.0)), made(0.0, 0.0, Some(CARD_MOST + 80.0), Some(350.0)));
    assert_eq!(take((-9000.0, 9000.0)), made(0.0, 0.0, Some(PANE.0 - 2.0 * MARGIN), Some(PANE.1 - 2.0 * MARGIN)));
    assert_eq!(take((9000.0, -9000.0)), made(0.0, 0.0, Some(CARD_LEAST), Some(LEAST)));
}

#[test]
fn a_pane_that_is_too_small_for_the_least_gives_the_card_the_room_it_has_and_nothing_panics() {
    for room in [(480.0, 150.0), (480.0, 60.0), (500.0, 700.0), (1.0, 1.0), (0.0, 0.0)] {
        for grip in [Grip::Head, Grip::Left, Grip::Bottom, Grip::Corner] {
            for to in [(-9000.0, -9000.0), (0.0, 0.0), (9000.0, 9000.0), (f32::NAN, 5.0)] {
                let start = held(grip, (400.0, 100.0), (CARD_LEAST, LEAST), (0.0, 0.0), None);
                let _ = dragged(room, &start, to);
            }
        }
        let record = made(-9000.0, 9000.0, Some(9000.0), Some(9000.0));
        let stood = stand(place(room, true), room, record.as_ref(), (0.0, 0.0));
        assert!(stood.right.is_finite() && stood.top.is_finite(), "{room:?}: {stood:?}");
    }
}

/// A walk of the pointer that never repeats itself, made of nothing but arithmetic (no clock, no random number of the system).
fn walk(seed: u32, steps: usize) -> Vec<(f32, f32)> {
    let mut state = seed.max(1);
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state % 3000) as f32 - 1000.0
    };
    (0..steps).map(|_| (next(), next())).collect()
}

#[test]
fn whatever_the_hand_does_the_card_stays_inside_the_margins_of_its_pane() {
    for room in [(480.0, 600.0), (700.0, 500.0), (860.0, 700.0), (1200.0, 800.0), (2600.0, 1500.0)] {
        let (field_width, field_height) = (room.0 - 2.0 * MARGIN, room.1 - 2.0 * MARGIN);
        let mut record: Option<SideCardState> = None;
        let mut size = match place(room, false) {
            Place::Card { width, .. } => (width, LEAST),
            other => panic!("a card in {room:?}: {other:?}"),
        };
        for (step, (x, y)) in walk(room.0 as u32 ^ 0x9e37, 120).into_iter().enumerate() {
            let grip = [Grip::Head, Grip::Left, Grip::Bottom, Grip::Corner][step % 4];
            let at = carried(room, record.as_ref(), size);
            let start = held(grip, (room.0 / 2.0, room.1 / 2.0), size, at, record);
            record = dragged(room, &start, (x, y));
            // What is drawn for the record: the card's box, inside the pane less its margin, and no smaller than the least.
            let stood = stand(place(room, false), room, record.as_ref(), size);
            let Place::Card { width, height } = stood.place else { panic!("a card") };
            let high = height.unwrap_or(size.1);
            let (left, top) = (room.0 - stood.right - width, stood.top);
            let said = format!("{room:?} step {step} {grip:?} to ({x}, {y}): {record:?} -> {stood:?}");
            assert!(left >= MARGIN - 0.01 && top >= MARGIN - 0.01, "{said}");
            assert!(left + width <= room.0 - MARGIN + 0.01 && top + high <= room.1 - MARGIN + 0.01, "{said}");
            assert!(width >= CARD_LEAST.min(field_width) - 0.01 && width <= field_width + 0.01, "{said}");
            assert!(high >= LEAST.min(field_height) - 0.01 && high <= field_height + 0.01, "{said}");
            size = (width, high);
        }
    }
}
