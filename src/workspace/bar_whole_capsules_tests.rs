//! A capsule of the bar's right end that has no room is dropped WHOLE and is never cut by the window's edge (b4649: in the pictures of a bar in a window under the least the capsule of the menu stood
//! half out of the window). Logic only, in windows of GPUI's test platform with stand-in panes: which capsules are in the bar's row, and whether each of those lies inside the window; never how big
//! anything is. What the window's least is (560, `window_min_size` in `app.rs`) is not decided here.

use super::sidebar_hide_tests::resize_to;
use super::strip_bottom_tests::{all_boxes, frames, strip_scene};
use crate::config::{StripAt, TabsHide, TabsLayout};
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The two capsules of the bar's right end, the one with the search and the plus first and the one with the one menu last.
const CAPSULES: [&str; 2] = ["bar-capsule-actions", "bar-capsule-window"];
/// How far the rounding of a layout to whole points may move an edge.
const ROUNDING: f32 = 0.6;

/// The capsules that stand in the bar's row, as `(name, x, width)`. A capsule that did not fit stands in a second line of its row, below the menu's own box and out of sight, so the row is the
/// menu's: a capsule whose top is a whole box under it is not in the row.
fn in_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<(&'static str, f32, f32)> {
    let boxes = all_boxes(cx, handle);
    let Some([_, row_y, _, row_h]) = boxes.get("bar-more").copied() else {
        panic!("the one menu is not drawn; what is: {:?}", boxes.keys().collect::<Vec<_>>());
    };
    CAPSULES.iter().filter_map(|name| boxes.get(*name).map(|[x, y, w, _]| (*name, *x, *y, *w))).filter(|(_, _, y, _)| *y - row_y < row_h).map(|(name, x, _, w)| (name, x, w)).collect()
}

#[gpui_kit::test]
fn a_capsule_in_the_row_is_whole_in_the_window_at_every_width_and_the_one_menu_is_never_the_one_dropped(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = strip_scene(cx, 1280.0, 1, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    let mut widths: Vec<f32> = (260..=900).step_by(10).map(|width| width as f32).collect();
    widths.reverse();
    for width in widths {
        resize_to(cx, handle, width);
        frames(cx, handle);
        let row = in_the_row(cx, handle);
        let cut: Vec<String> =
            row.iter().filter(|(_, x, w)| *x < -ROUNDING || x + w > width + ROUNDING).map(|(name, x, w)| format!("{name} at {x} and {w} wide")).collect();
        assert!(cut.is_empty(), "a window of {width}: a capsule of the row is cut by the window's edge: {cut:?}");
        assert!(row.iter().any(|(name, _, _)| *name == "bar-capsule-window"), "a window of {width}: the capsule that has the one menu is the last to go, and it stays: {row:?}");
    }
}

#[gpui_kit::test]
fn the_tabs_do_not_take_a_capsule_from_a_row_that_has_room_for_both(cx: &mut TestAppContext) {
    // The first draft of the wrap let the two capsules share the loss with the tabs, and at 700 points with two tabs (the window `bar_capsules_tests` draws) the search's capsule went to the
    // second line though the row had room: the capsules give up room after everything else in the bar has (`bar.rs`, the shrink factor).
    let scene = super::strip_mark_tests::open(cx, 700.0, false);
    frames(cx, scene.handle);
    let row = in_the_row(cx, scene.handle);
    assert_eq!(row.len(), 2, "a window of 700 with two tabs has both capsules in its row: {row:?}");
}

#[gpui_kit::test]
fn a_row_that_fits_keeps_both_capsules_and_a_row_that_does_not_drops_the_one_before_the_menu(cx: &mut TestAppContext) {
    let (_held, handle, _workspace) = strip_scene(cx, 1280.0, 1, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    let wide = in_the_row(cx, handle);
    assert_eq!(wide.len(), 2, "a wide window has both capsules in its row: {wide:?}");
    // The actions' capsule stands left of the menu's, as it always did.
    assert!(wide[0].1 < wide[1].1, "the search and the plus stand before the one menu: {wide:?}");
    // In a window with room for the menu's capsule alone, the capsule before it is the one that goes, whole; whether a window of the test platform comes to such a width is the layout's own business.
    for width in (260..=420).step_by(10) {
        resize_to(cx, handle, width as f32);
        frames(cx, handle);
        let row = in_the_row(cx, handle);
        if row.len() == 1 {
            assert_eq!(row[0].0, "bar-capsule-window", "a window of {width}: what stays is the menu's capsule");
        }
    }
    // Wide again: both are back, with nothing left of the drop.
    resize_to(cx, handle, 1280.0);
    frames(cx, handle);
    assert_eq!(in_the_row(cx, handle).len(), 2, "wide again, both capsules stand in the row");
}
