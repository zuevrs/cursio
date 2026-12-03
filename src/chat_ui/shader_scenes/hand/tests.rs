//! The pointer table of a scene program: what a contact is told of itself from frame to frame.

use super::*;

fn contact(id: u32, x: f32, y: f32, down: bool) -> Contact {
    Contact { id, at: [x, y], down, over: 0.0 }
}

#[test]
fn a_new_contact_is_where_it_is_with_no_age_and_has_not_moved() {
    let mut hand = Hand::default();
    assert_eq!(hand.slots(0.0).0, 0, "nothing before the first contact");
    hand.step(2.0, &[contact(7, 100.0, 50.0, false)]);
    let (count, slots) = hand.slots(2.0);
    assert_eq!(count, 1);
    assert_eq!(slots[0], [100.0, 50.0, 100.0, 50.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0], "at and was are the same, no age, not gone");
}

#[test]
fn where_a_contact_was_is_where_it_stood_at_the_end_of_the_frame_before() {
    let mut hand = Hand::default();
    hand.step(0.0, &[contact(1, 10.0, 10.0, false)]);
    hand.after_frame();
    hand.step(0.1, &[contact(1, 40.0, 30.0, true)]);
    let (_, slots) = hand.slots(0.1);
    assert_eq!(slots[0][..4], [40.0, 30.0, 10.0, 10.0], "now and a frame ago");
    assert_eq!(slots[0][4], 1.0, "pressed");
    assert!((slots[0][6] - 0.1).abs() < 1e-6, "it has been there a tenth of a second");
}

#[test]
fn how_much_a_contact_stands_over_the_reading_column_is_kept_between_nought_and_one() {
    let mut hand = Hand::default();
    hand.step(0.0, &[Contact { id: 1, at: [0.0, 0.0], down: false, over: 3.0 }]);
    assert_eq!(hand.slots(0.0).1[0][5], 1.0);
    hand.step(0.1, &[Contact { id: 1, at: [0.0, 0.0], down: false, over: 0.25 }]);
    assert_eq!(hand.slots(0.1).1[0][5], 0.25);
}

#[test]
fn a_contact_that_left_stays_a_second_counting_how_long_ago_and_then_is_gone() {
    let mut hand = Hand::default();
    hand.step(0.0, &[contact(1, 5.0, 5.0, true)]);
    hand.step(1.0, &[]);
    let (count, slots) = hand.slots(1.2);
    assert_eq!(count, 1, "still in the table");
    assert!((slots[0][7] - 0.2).abs() < 1e-6, "left two tenths of a second ago");
    assert_eq!(slots[0][8], 1.0);
    hand.step(1.9, &[]);
    assert_eq!(hand.slots(1.9).0, 1, "nine tenths on: still fading");
    hand.step(2.1, &[]);
    assert_eq!(hand.slots(2.1).0, 0, "more than a second on: gone from the table");
}

#[test]
fn a_contact_that_comes_back_while_its_mark_fades_is_a_new_one() {
    let mut hand = Hand::default();
    hand.step(0.0, &[contact(1, 5.0, 5.0, false)]);
    hand.step(1.0, &[]);
    hand.step(1.2, &[contact(1, 60.0, 60.0, false)]);
    let (count, slots) = hand.slots(1.2);
    assert_eq!(count, 2, "the one that left and the one that came");
    assert!(slots[0][7] > 0.0, "the first is leaving");
    assert_eq!((slots[1][..2].to_vec(), slots[1][6], slots[1][7]), (vec![60.0, 60.0], 0.0, 0.0), "the second is new: no age yet, not gone");
}

#[test]
fn a_fifth_contact_takes_the_place_of_the_oldest() {
    let mut hand = Hand::default();
    let many: Vec<Contact> = (0..5).map(|id| contact(id, id as f32 * 10.0, 0.0, false)).collect();
    hand.step(0.0, &many[..4]);
    hand.step(0.1, &many);
    let (count, slots) = hand.slots(0.1);
    assert_eq!(count, SLOTS as u32);
    let xs: Vec<f32> = slots.iter().map(|slot| slot[0]).collect();
    assert_eq!(xs, [10.0, 20.0, 30.0, 40.0], "contact 0 made room for contact 4");
}

#[test]
fn a_pointer_is_over_the_column_in_the_middle_of_a_room_and_in_the_margin_at_the_side() {
    // A room 1200 wide with a column of 720 in the middle: the margins are 240 wide each.
    assert_eq!(over_column(600.0, 1200.0, 720.0), 1.0, "the middle");
    assert_eq!(over_column(40.0, 1200.0, 720.0), 0.0, "the left margin");
    assert_eq!(over_column(1180.0, 1200.0, 720.0), 0.0, "the right margin");
    assert!((over_column(240.0, 1200.0, 720.0) - 0.5).abs() < 1e-6, "half over at the column's own edge");
    assert_eq!(over_column(240.0, 1200.0, 720.0), over_column(960.0, 1200.0, 720.0), "the two edges are the same");
}

#[test]
fn the_pointer_comes_over_the_column_by_degrees_across_the_feather_and_never_outside_nought_to_one() {
    let samples: Vec<f32> = (0..=48).map(|step| over_column(216.0 + step as f32, 1200.0, 720.0)).collect();
    assert!(samples.windows(2).all(|pair| pair[1] >= pair[0]), "it only grows going into the column");
    assert!(samples.iter().all(|share| (0.0..=1.0).contains(share)));
    assert_eq!((samples[0], samples[48]), (0.0, 1.0));
    assert_eq!(over_column(f32::NAN, 1200.0, 720.0), 1.0, "a place that is not a number is taken as over the words, where nothing is stirred");
}

#[test]
fn a_room_with_no_margins_is_all_column() {
    assert_eq!(over_column(10.0, 700.0, 720.0), 1.0);
    assert_eq!(over_column(10.0, 720.0, 720.0), 1.0);
}
