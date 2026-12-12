//! What of the Thread's list is painted where the pane is see-through: the list's own box, less what lies under the card that sticks at the top and less what lies over the clear ground that the way
//! back to the latest stands on (`cursor::shown_rows`). It is a plain function of three numbers because it is decided ONCE, for the whole list at the place where the list is painted, and not in
//! each row: a renderer that keeps the rows as they were painted and moves them when the list scrolls (GPUI Fast) takes a cut that a row made for itself along with the row, and a row painted into
//! its layer is not cut at the pane's edge at all.

use crate::chat_ui::cursor::shown_rows;
use gpui_kit::{Bounds, Pixels, point, px};

/// A list 400 wide and 500 high whose top is at 100.
fn list() -> Bounds<Pixels> {
    Bounds::from_corners(point(px(10.0), px(100.0)), point(px(410.0), px(600.0)))
}

/// The top and the bottom of what is painted of the list, in points, for a stand whose foot is at `stand` (none: nothing sticks) and a way back whose ground is `rise` points tall.
fn painted(stand: Option<f32>, rise: f32) -> (f32, f32) {
    let kept = shown_rows(list(), stand.map(px), px(rise));
    (f32::from(kept.top()), f32::from(kept.bottom()))
}

#[test]
fn the_list_is_painted_from_the_foot_of_the_stand_down_to_over_the_ground_of_the_way_back() {
    assert_eq!(painted(None, 0.0), (100.0, 600.0), "nothing sticks and the way back is down: the whole list");
    assert_eq!(painted(Some(160.0), 0.0), (160.0, 600.0), "a stand that ends at 160 takes the rows from there up");
    assert_eq!(painted(None, 58.0), (100.0, 542.0), "the way back takes its ground off the foot of the list");
    assert_eq!(painted(Some(160.0), 58.0), (160.0, 542.0), "both at once, each at its own edge");
    assert_eq!(painted(Some(100.0), 0.0), (100.0, 600.0), "a stand with no height takes nothing");
    assert_eq!(painted(Some(40.0), 0.0), (100.0, 600.0), "a foot that is over the top of the list takes nothing of it");
}

#[test]
fn the_box_that_is_painted_never_turns_over_and_the_sides_of_the_list_are_not_touched() {
    assert_eq!(painted(Some(590.0), 58.0), (542.0, 542.0), "a stand that reaches lower than the ground begins leaves none of the list between them");
    assert_eq!(painted(None, 900.0), (100.0, 100.0), "a ground taller than the list leaves none of it");
    assert_eq!(painted(Some(700.0), 0.0), (600.0, 600.0), "a stand lower than the list covers all of it");
    let kept = shown_rows(list(), Some(px(160.0)), px(58.0));
    assert_eq!((f32::from(kept.left()), f32::from(kept.right())), (10.0, 410.0), "the cut is made at the top and the foot of the list and nowhere at its sides");
}
