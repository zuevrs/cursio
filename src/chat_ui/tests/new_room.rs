//! Where the field of an empty Thread stands (`newroom`): the rule that brings it down under a tall list of offers, and the words of the row.

use super::*;
use crate::chat_ui::newroom::{covers_head, folder_of, list_height, pad_for, shown_path, stand, Stand};

/// A list that has room over it does not touch the field: it stays in the middle, and the latch is not set.
#[test]
fn a_list_that_has_room_over_it_leaves_the_field_in_the_middle() {
    let mut dropped = false;
    assert_eq!(stand(&mut dropped, true, Some(262.0), Some(500.0), 0.0), Stand::Middle);
    assert!(!dropped, "nothing brought it down");
    assert_eq!(stand(&mut dropped, true, None, Some(300.0), 0.0), Stand::Middle, "no list, no drop, at any height");
}

/// The list of eight rows is 299 points and stands 8 points over the card of the field: it needs 307 points between the top of the pane and
/// the card to clear the head, and a card that is one point nearer the top brings the field down.
#[test]
fn a_list_that_reaches_over_the_head_brings_the_field_down() {
    let list = list_height(OFFERS_SHOWN, 0);
    // Mended to the new fact in b1663: the list was 262 with a line of 23 at its foot (4 + 1 + 18); the foot is the one line of keys of the design now, 27 points.
    // Mended again in b1808: a row more is in sight (`OFFERS_SHOWN` 8), 33 points more (its height and the hairline), so 299, and the card needs 307.
    assert_eq!(list, 299.0, "eight rows of {OFFER_ROW} and the line of keys at the foot");
    assert!(!covers_head(307.0, 0.0, list), "307 points: the list begins at the very top, and clears it");
    assert!(covers_head(306.0, 0.0, list), "one point less and it is over the head");
    let mut dropped = false;
    assert_eq!(stand(&mut dropped, true, Some(list), Some(250.0), 0.0), Stand::Foot);
    assert!(dropped, "and the latch says so");
    assert!(covers_head(307.0, 0.0, list + 1.0), "a list that is a point taller is over it again");
}

/// The working line that is over the card's edge lifts the list, and the list has that much less room.
#[test]
fn the_lift_of_the_working_line_is_taken_from_the_room_of_the_list() {
    assert!(!covers_head(274.0, 0.0, 262.0), "4 points to spare with nothing over the card");
    assert!(covers_head(274.0, CHIP / 2.0, 262.0), "and none with half the working line over it");
}

/// Once a list has brought the field down it stays there while the list is open, whatever the list's height does as the words change, and the
/// field is back in the middle in the frame after the list is gone.
#[test]
fn the_field_stays_down_while_the_list_is_open_and_is_back_when_it_is_shut() {
    let mut dropped = false;
    assert_eq!(stand(&mut dropped, true, Some(262.0), Some(250.0), 0.0), Stand::Foot);
    // The list is shorter now (one row is left of what was typed), which would not reach the head alone: the field does not go up for it.
    assert_eq!(stand(&mut dropped, true, Some(list_height(1, 0)), Some(250.0), 0.0), Stand::Foot);
    assert_eq!(stand(&mut dropped, true, Some(list_height(1, 0)), Some(600.0), 0.0), Stand::Foot, "nor does a measure that says there is room");
    assert_eq!(stand(&mut dropped, true, None, Some(600.0), 0.0), Stand::Middle, "the list is gone: the field is back");
    assert!(!dropped);
    assert_eq!(stand(&mut dropped, true, Some(list_height(1, 0)), Some(600.0), 0.0), Stand::Middle, "and the next list begins with a clean slate");
}

/// Before the field has stood in the middle there is no measure of where the list would stand, and a list that is not measured brings
/// nothing down: the field does not jump for a number that is not there.
#[test]
fn a_list_with_no_measure_behind_it_brings_nothing_down() {
    let mut dropped = false;
    assert_eq!(stand(&mut dropped, true, Some(262.0), None, 0.0), Stand::Middle);
    assert!(!dropped);
}

/// A Thread that has something in it is at the foot, as every Thread is, whatever list is open, and that resets the latch.
#[test]
fn a_thread_with_something_in_it_is_at_the_foot_and_forgets_the_latch() {
    let mut dropped = true;
    assert_eq!(stand(&mut dropped, false, Some(262.0), Some(250.0), 0.0), Stand::Foot);
    assert!(!dropped, "the first message ended the Thread's time in the middle");
    assert_eq!(stand(&mut dropped, false, None, None, 0.0), Stand::Foot);
}

/// The list's height is the one that the list is drawn at: a window test (`new_room.rs` of the window tests) draws one and compares.
#[test]
fn the_height_of_a_list_is_its_rows_and_its_heads() {
    // Mended to the new fact in b1663: the line at the foot is the one line of keys of the design (`keys_line::HEIGHT`), not a line of 4 + 1 + 18.
    assert_eq!(list_height(1, 0), 2.0 * S1 + OFFER_ROW + crate::design::keys_line::HEIGHT + 1.0);
    // A head over each part is a line and the point between: two parts of three rows each.
    assert_eq!(list_height(6, 2) - list_height(6, 0), 2.0 * (S1 + 1.0 + 18.0) + 2.0);
}

/// The folder as the head says it, and the name of the folder in the row.
#[test]
fn the_folder_in_the_row_is_the_last_word_of_the_path_the_head_shows() {
    assert_eq!(shown_path("/Users/a/projects/alpha", Some("/Users/a")), "~/projects/alpha");
    assert_eq!(shown_path("/Users/a", Some("/Users/a/")), "~");
    assert_eq!(shown_path("/private/Users/a/work", Some("/Users/a")), "~/work", "a link of the system's is named by where it goes");
    assert_eq!(shown_path("/Users/ab/work", Some("/Users/a")), "/Users/ab/work", "a folder of another person is not under this home");
    assert_eq!(shown_path("/srv/app", None), "/srv/app");
    assert_eq!(folder_of("~/projects/alpha"), "alpha");
    assert_eq!(folder_of("~"), "~", "the home folder has no name of its own");
    assert_eq!(folder_of("/"), "/");
    assert_eq!(folder_of("/srv/app/"), "app", "a path that ends in a slash");
}

/// The room over the block and the room under it are equal, so an odd number of points left over puts each on a half: the point that
/// `pad_for` asks for is one more under the block, and it is asked for until the room over the block is a whole number of points.
#[test]
fn a_point_is_added_under_the_block_while_the_room_over_it_is_on_a_half() {
    assert!(!pad_for(None, false), "no frame has measured the room yet: nothing is added for a measure that is not there");
    assert!(!pad_for(Some(150.0), false), "a whole number of points over the block: nothing to add");
    assert!(pad_for(Some(150.5), false), "a half over it: the point is added in the next frame");
    assert!(pad_for(Some(150.0), true), "and with the point in the room over the block is whole: the point stays");
    assert!(!pad_for(Some(150.5), true), "a point that makes it a half is the wrong one (the pane changed by a point): it goes");
    for left in 600..606 {
        let mut padded = false;
        for _ in 0..3 {
            let over = (left as f32 - f32::from(padded)) / 2.0;
            padded = pad_for(Some(over), padded);
        }
        let over = (left as f32 - f32::from(padded)) / 2.0;
        assert_eq!(over.fract(), 0.0, "{left} points left over are settled to {over} over the block");
    }
}
