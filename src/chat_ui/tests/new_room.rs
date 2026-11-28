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

/// The list of eight rows stands 8 points over the card of the field: it needs its own height and those 8 points between the top of the pane and
/// the card to clear the head, and a card that is one point nearer the top brings the field down. (The rule is told in the list's own height, `list_height`: the pin of that
/// number, 299 points while the list had a line of keys at its foot, is deleted with the line: it fixed the look of the list and not a behaviour.)
#[test]
fn a_list_that_reaches_over_the_head_brings_the_field_down() {
    let list = list_height(OFFERS_SHOWN, 0);
    let clear = list + S2;
    assert!(!covers_head(clear, 0.0, list), "the list begins at the very top, and clears it");
    assert!(covers_head(clear - 1.0, 0.0, list), "one point less and it is over the head");
    let mut dropped = false;
    assert_eq!(stand(&mut dropped, true, Some(list), Some(clear - 1.0), 0.0), Stand::Foot);
    assert!(dropped, "and the latch says so");
    assert!(covers_head(clear, 0.0, list + 1.0), "a list that is a point taller is over it again");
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

/// The list's height is the one that the list is drawn at: a window test (`new_room.rs` of the window tests) draws one and compares. (Deleted with the list's keys line: the
/// test `the_height_of_a_list_is_its_rows_and_its_heads` pinned the two numbers of the old list, a row and its line of keys, which fixed the look and not a behaviour.)
#[test]
fn a_taller_list_asks_for_more_room_for_a_row_a_head_and_the_row_of_its_manage_link() {
    use crate::chat_ui::view_offers::popover_height;
    assert!(list_height(2, 0) > list_height(1, 0), "a row asks for room");
    assert!(list_height(6, 2) > list_height(6, 0), "so does a head over a part of it");
    assert!(popover_height(3, 0, true) > popover_height(3, 0, false), "and the row that the `/` list ends in");
    assert_eq!(list_height(3, 1), popover_height(3, 1, false), "the list as the field asks for it is the list as it is drawn when no link ends it");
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
    assert!(!pad_for(None, false, 0.0), "no frame has measured the room yet: nothing is added for a measure that is not there");
    assert!(!pad_for(Some(150.0), false, 0.0), "a whole number of points over the block: nothing to add");
    assert!(pad_for(Some(150.5), false, 0.0), "a half over it: the point is added in the next frame");
    assert!(pad_for(Some(150.0), true, 0.0), "and with the point in the room over the block is whole: the point stays");
    assert!(!pad_for(Some(150.5), true, 0.0), "a point that makes it a half is the wrong one (the pane changed by a point): it goes");
    for left in 600..606 {
        let mut padded = false;
        for _ in 0..3 {
            let over = (left as f32 - f32::from(padded)) / 2.0;
            padded = pad_for(Some(over), padded, 0.0);
        }
        let over = (left as f32 - f32::from(padded)) / 2.0;
        assert_eq!(over.fract(), 0.0, "{left} points left over are settled to {over} over the block");
    }
}

/// A strip that comes to the card puts its lift over it in one frame, so what is left of the pane is that much less than the last frame measured, and with a lift that is an odd
/// number (27 here; `foot_chips::STRIP` is 28 today) the point under the block is the other one in that very frame: it is told from the change of the lift and not left to the
/// frame after, which has the measure of the strip.
#[test]
fn the_point_under_the_block_is_told_for_the_frame_in_which_a_strip_comes_or_goes_and_not_for_the_one_before_it() {
    // 300 points were left and the point was not there: even. The strip comes, 27 more of the block, and 273 are left: odd, so the point is wanted at once.
    assert!(pad_for(Some(150.0), false, 27.0), "a strip that comes puts an odd number of points over the card: the point is wanted in the first frame of it");
    // The point was there (301 were left, whole halves of 150): the strip makes it 274, which is even, and the point goes.
    assert!(!pad_for(Some(150.0), true, 27.0), "with the point in, the same strip leaves an even room: the point goes in the first frame");
    // The strip goes: the 27 points are given back to the room, and what was odd is even again, and what was even is odd.
    assert!(pad_for(Some(150.0), false, -27.0), "a strip that goes turns the parity as well: 300 left, 327 after it");
    assert!(!pad_for(Some(150.0), true, -27.0), "and the point that was in goes with it: 301 left, 328 after it");
    // A lift that is even (the 28 that a strip has) leaves the parity where the last frame measured it, and so does no change of the lift at all.
    assert!(!pad_for(Some(150.0), false, 28.0) && pad_for(Some(150.5), false, 28.0));
    assert!(!pad_for(Some(150.0), false, 0.0) && pad_for(Some(150.5), false, 0.0));
    // Whatever was left of the pane, and whatever the block grew by, the frame that has the change in it has whole halves over the block and under it.
    for (left, grown) in [(600, 27.0f32), (601, 27.0), (600, -27.0), (601, -27.0), (602, 28.0), (601, 0.0)] {
        let was = left as f32;
        // The frame before the change: `left` points left of the pane, with the point where `pad_for` puts it for a block that did not change.
        let padded = pad_for(Some(was / 2.0), false, 0.0);
        let before = (was - f32::from(padded)) / 2.0;
        let now = pad_for(Some(before), padded, grown);
        let over = (was - grown - f32::from(now)) / 2.0;
        assert_eq!(over.fract(), 0.0, "{left} points left, the block {grown} higher: {over} over it in the first frame of the change");
    }
}
