//! Where the page goes for a row that a door names, as numbers and without a window (fix118 s1): `lit_row::aim` against what the frame before knew.
//! Every number is in points. The window of the page is 528 high and starts at 130 (the body of a 900 by 700 window, as `thought_switch_gui.sh`
//! reads it), and the head of the group that holds the row is laid out at 300 with the page not scrolled.

use super::*;
use gpui_kit::{Bounds, point, size};
use lit_row::{Aim, LEAD, Seen, Stand, aim, in_sight, own_box};

fn seen(group: f32, most: f32) -> Seen {
    Seen { top: 130.0, height: 528.0, most, group: Some(group) }
}

fn row(top: f32, height: f32) -> Option<Stand> {
    Some(Stand { top, height })
}

#[test]
fn a_row_that_is_not_known_yet_is_gone_to_by_the_head_of_its_group_as_the_first_frame_of_a_page_does() {
    assert_eq!(aim(seen(300.0, 1000.0), None, LEAD), Aim::Group);
}

#[test]
fn a_row_that_the_head_of_its_group_shows_whole_is_left_to_the_head_so_that_what_worked_does_not_move() {
    // The head goes to the top of the window: the page is taken down by 170, the row at 320 is drawn at 150 and ends at 209.
    assert_eq!(aim(seen(300.0, 1000.0), row(320.0, 59.0), LEAD), Aim::Group);
    // The last row that ends at the foot of the window is still whole: 130 + 528 = 658.
    assert_eq!(aim(seen(300.0, 1000.0), row(300.0 + 528.0 - 59.0, 59.0), LEAD), Aim::Group);
}

#[test]
fn a_row_far_down_a_group_that_is_longer_than_the_window_is_gone_to_itself_a_little_under_the_top_of_the_window() {
    // `Show thinking` in `More`: the head of the group is at 300 and the row at 1000, which the head leaves at 830, under the fold at 658.
    assert_eq!(aim(seen(300.0, 1500.0), row(1000.0, 59.0), LEAD), Aim::Offset(130.0 + LEAD - 1000.0));
}

#[test]
fn a_row_that_the_fold_cuts_is_not_in_sight_and_is_gone_to_itself() {
    // Drawn at 630 and ending at 689, with the window ending at 658.
    assert_eq!(aim(seen(300.0, 1500.0), row(800.0, 59.0), LEAD), Aim::Offset(130.0 + LEAD - 800.0));
}

#[test]
fn a_row_over_the_top_of_the_window_is_gone_to_itself_too() {
    // A frame that was drawn with the page taken down further than the head of the group: the row stands over the head.
    assert_eq!(aim(seen(300.0, 1500.0), row(250.0, 59.0), LEAD), Aim::Offset(130.0 + LEAD - 250.0));
}

#[test]
fn the_page_is_never_taken_past_what_it_can_go_nor_above_its_own_start() {
    assert_eq!(aim(seen(300.0, 300.0), row(1000.0, 59.0), LEAD), Aim::Offset(-300.0), "not past the end");
    // A row near the start of the page: the head is at 100, over the window, so the page cannot be taken up to it.
    let near = Seen { top: 130.0, height: 528.0, most: 900.0, group: Some(100.0) };
    assert_eq!(aim(near, row(100.0, 59.0), LEAD), Aim::Offset(0.0), "not above the start");
}

#[test]
fn a_row_taller_than_the_window_is_in_sight_from_its_top_and_the_head_keeps_it_there() {
    // 700 high in a window of 528: the head shows its top at the top of the window, which is all that can be shown.
    assert_eq!(aim(seen(300.0, 1500.0), row(300.0, 700.0), LEAD), Aim::Group);
    // The same row that the head leaves under the fold is gone to itself.
    assert_eq!(aim(seen(300.0, 1500.0), row(1100.0, 700.0), LEAD), Aim::Offset(130.0 + LEAD - 1100.0));
}

#[test]
fn a_row_that_fits_the_window_with_less_than_the_lead_to_spare_stands_so_that_its_foot_is_in_sight_too() {
    // His A1085j: a frame of 415 in a body of 435 (the page of an agent in a window of 900 by 700 with the room of the wider sheet) stood the lead of 24 under the top, and its foot 4 points
    // under the foot of the window. 113 to spare in the window of these tests: the lead, as always.
    assert_eq!(aim(seen(300.0, 1500.0), row(1000.0, 415.0), LEAD), Aim::Offset(130.0 + LEAD - 1000.0));
    // 8 to spare: 8 under the top, and the foot at the foot of the window.
    assert_eq!(aim(seen(300.0, 1500.0), row(1000.0, 520.0), LEAD), Aim::Offset(130.0 + 8.0 - 1000.0));
    // A row as high as the window is flush with its top.
    assert_eq!(aim(seen(300.0, 1500.0), row(1000.0, 528.0), LEAD), Aim::Offset(130.0 - 1000.0));
    // The case itself, which the walk over every row found: the whole frame is in sight where the page puts it.
    let body = Seen { top: 237.0, height: 435.0, most: 2000.0, group: Some(900.0) };
    let Aim::Offset(offset) = aim(body, row(1500.0, 415.0), LEAD) else { panic!("the head of the group does not show the frame, so the page is set to it") };
    assert!(in_sight(1500.0 + offset, 415.0, 237.0, 435.0), "the whole frame is in sight: the page is set to {offset}");
}

#[test]
fn a_group_that_the_page_does_not_have_is_no_reason_to_keep_the_head() {
    let lost = Seen { group: None, ..seen(0.0, 1000.0) };
    assert_eq!(aim(lost, row(400.0, 59.0), LEAD), Aim::Offset(130.0 + LEAD - 400.0));
}

#[test]
fn the_room_over_the_row_is_what_it_is_given_so_that_the_scale_of_the_chrome_moves_it_with_the_rest() {
    assert_eq!(LEAD, crate::controls::XL, "a little under the top: the room of a card");
    assert_eq!(aim(seen(300.0, 1500.0), row(1000.0, 59.0), 36.0), Aim::Offset(130.0 + 36.0 - 1000.0));
}

#[test]
fn what_is_in_sight_is_the_whole_row_to_the_half_point_the_layout_rounds_to_or_the_top_of_a_row_that_cannot_be_whole() {
    assert!(in_sight(130.0, 59.0, 130.0, 528.0), "flush at the top");
    assert!(in_sight(599.0, 59.0, 130.0, 528.0), "flush at the foot");
    assert!(in_sight(129.5, 59.0, 130.0, 528.0) && in_sight(599.5, 59.0, 130.0, 528.0), "half a point of rounding is let be");
    assert!(!in_sight(128.0, 59.0, 130.0, 528.0), "cut at the top");
    assert!(!in_sight(601.0, 59.0, 130.0, 528.0), "cut at the foot");
    assert!(in_sight(130.0, 700.0, 130.0, 528.0) && in_sight(600.0, 700.0, 130.0, 528.0), "a tall row from its top, while the top is in the window");
    assert!(!in_sight(660.0, 700.0, 130.0, 528.0) && !in_sight(100.0, 700.0, 130.0, 528.0), "and not when the top is out of it");
}

#[test]
fn a_row_stands_in_what_the_page_lays_out_without_the_scroll_and_a_light_is_its_row_less_the_bleed() {
    let drawn = Bounds::new(point(gpui_kit::px(272.0), gpui_kit::px(200.0)), size(gpui_kit::px(492.0), gpui_kit::px(59.0)));
    // Taken down by 300, so that it is drawn at 200, the page lays it out at 500.
    assert_eq!(Stand::of(drawn, -300.0), Stand { top: 500.0, height: 59.0 });
    assert_eq!(Stand::of(drawn, 0.0), Stand { top: 200.0, height: 59.0 });
    let light = Bounds::new(point(gpui_kit::px(264.0), gpui_kit::px(192.0)), size(gpui_kit::px(508.0), gpui_kit::px(75.0)));
    let own = own_box(light, 8.0);
    assert_eq!((f32::from(own.origin.x), f32::from(own.origin.y), f32::from(own.size.width), f32::from(own.size.height)), (272.0, 200.0, 492.0, 59.0));
    let thin = own_box(Bounds::new(point(gpui_kit::px(0.0), gpui_kit::px(0.0)), size(gpui_kit::px(6.0), gpui_kit::px(6.0))), 8.0);
    assert_eq!((f32::from(thin.size.width), f32::from(thin.size.height)), (0.0, 0.0), "a light that is thinner than its bleed is no box, and never a negative one");
}
