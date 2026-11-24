//! How far the rows of a pane are moved down for the anchor it has (`anchor_drop`, b3505): none for `top`, which leaves the spare height under the last row as it always was, and for `bottom` all
//! the height that the whole rows leave, taken down to a whole device pixel. What the window does with the number is held by the window test of `cursor_kit/window_tests/anchor_walk.rs`.

use super::*;

#[test]
fn top_moves_nothing_whatever_the_pane() {
    for (height, rows) in [(100.0, 6), (101.3, 6), (96.0, 6), (10.0, 1), (0.0, 2)] {
        for scale in [1.0, 2.0] {
            assert_eq!(anchor_drop(GridAnchor::Top, height, rows, 16.0, scale), 0.0, "{height} high, {rows} rows, {scale} to a point");
        }
    }
}

#[test]
fn bottom_takes_the_spare_height_down_to_a_whole_device_pixel_and_a_pane_of_whole_rows_has_none() {
    // Six rows of 16 points leave 4 of 100; at two device pixels to a point that is eight of them.
    assert_eq!(anchor_drop(GridAnchor::Bottom, 100.0, 6, 16.0, 2.0), 4.0);
    // 5.3 points are left of 101.3: ten whole pixels of the 10.6 at two to a point, and five at one to a point.
    assert_eq!(anchor_drop(GridAnchor::Bottom, 101.3, 6, 16.0, 2.0), 5.0);
    assert_eq!(anchor_drop(GridAnchor::Bottom, 101.3, 6, 16.0, 1.0), 5.0);
    assert_eq!(anchor_drop(GridAnchor::Bottom, 96.0, 6, 16.0, 2.0), 0.0, "whole rows leave nothing to take");
}

#[test]
fn a_pane_with_no_room_for_its_rows_is_not_moved_at_all() {
    // A pane that is held at its least size has less room than its rows: the spare height is none then, and never a number below nought.
    assert_eq!(anchor_drop(GridAnchor::Bottom, 10.0, 2, 16.0, 2.0), 0.0);
    assert_eq!(anchor_drop(GridAnchor::Bottom, 0.0, 1, 16.0, 2.0), 0.0);
}

#[test]
fn what_is_taken_down_is_never_more_than_the_pane_has_and_leaves_less_than_a_device_pixel_under_the_last_row() {
    for scale in [1.0f32, 2.0, 3.0] {
        for cell in [13.0f32, 16.5, 17.0, 19.25] {
            let mut height = 40.0f32;
            while height < 400.0 {
                let rows = ((height / cell).floor() as usize).max(1);
                let down = anchor_drop(GridAnchor::Bottom, height, rows, cell, scale);
                let foot = down + rows as f32 * cell;
                assert!(down >= 0.0, "{height} high, {rows} rows of {cell}, {scale} to a point: {down}");
                assert!(foot <= height + 1e-3, "the rows are inside the pane: {height} high, {rows} rows of {cell}, {scale} to a point: foot at {foot}");
                assert!(height - foot < 1.0 / scale + 1e-3, "less than a device pixel is left under the last row: {height} high, {rows} rows of {cell}, {scale} to a point: foot at {foot}");
                height += 0.7;
            }
        }
    }
}
