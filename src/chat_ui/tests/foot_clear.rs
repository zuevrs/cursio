//! Where a tray stands over the Thread's live line (`foot_chips::clear_over`): it keeps its place over the pills unless its lower edge would cut the line in two, and then it stands over
//! the line. Pure: the boxes are the ones that the last frame drew.

use crate::chat_ui::foot_chips::{clear_over, POD, STRIP};
use gpui_kit::{point, px, size, Bounds, Pixels};

/// The box of something `height` high that starts `top` points down the window.
fn at(top: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(40.0), px(top)), size(px(600.0), px(height)))
}

/// The row of pills as the last frame drew it.
fn row_at(top: f32) -> Bounds<Pixels> {
    at(top, POD)
}

#[test]
fn a_tray_keeps_its_place_where_there_is_no_line_and_where_the_row_was_not_drawn_yet() {
    assert_eq!(clear_over(None, Some(row_at(700.0))), 0.0);
    assert_eq!(clear_over(Some(at(676.0, 24.0)), None), 0.0);
    assert_eq!(clear_over(None, None), 0.0);
}

#[test]
fn a_tray_keeps_its_place_where_the_line_is_far_over_the_pills_as_in_a_thread_shorter_than_its_window() {
    let row = row_at(700.0);
    for line_top in [100.0, 480.0, 600.0] {
        assert_eq!(clear_over(Some(at(line_top, 24.0)), Some(row)), 0.0, "a line at {line_top} is over the tray, which covers it as it covers a row");
    }
    // A line that ends exactly on the tray's lower edge is not cut by it.
    let edge = 700.0 - (STRIP - POD);
    assert_eq!(clear_over(Some(at(edge - 24.0, 24.0)), Some(row)), 0.0);
}

#[test]
fn a_tray_goes_up_over_the_line_where_its_lower_edge_would_cut_it_and_stays_clear_of_it() {
    let air = STRIP - POD;
    let row = row_at(700.0);
    let edge = 700.0 - air;
    // The line right over the pills, as in a Thread that reaches the field: its box ends where the row begins, or the edge falls a point inside its bottom.
    for line_top in [676.0, 680.0, edge - 23.0] {
        let lift = clear_over(Some(at(line_top, 24.0)), Some(row));
        assert!(lift > 0.0, "the edge at {edge} cuts a line that starts at {line_top}: {lift}");
        // After the lift the tray's lower edge is above the line by the air that a tray keeps over its pills.
        assert!((edge - lift) <= line_top - air + 0.01, "the tray is over the line, clear of it: edge {edge}, lift {lift}, line {line_top}");
    }
}
