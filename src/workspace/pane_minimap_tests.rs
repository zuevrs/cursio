//! The picture of where a pane stands among the others of its tab (`pane_minimap.rs`, Rex Beta's `PaneMinimap`): its geometry as a plain function of the places the window gives the panes,
//! and the card of a head's tile in a window of GPUI's test platform. What the card looks like is not pinned here: the tests say which panes get a picture, where the tiles
//! stand to one another and that the card comes with the pointer's rest on the tile.

use super::chrome_window_tests::scene;
use super::pane_minimap::{picture, HIGHEST, INSET, LOWEST, WIDTH};
use crate::probe;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

fn place(pane: PaneId, x: f32, y: f32, w: f32, h: f32) -> (PaneId, Rect) {
    (pane, Rect::new(x, y, w, h))
}

#[test]
fn a_tab_of_one_pane_has_no_picture_and_neither_has_a_pane_that_is_in_no_tree() {
    assert_eq!(picture(&[place(1, 0.0, 0.0, 800.0, 600.0)], 1), None, "there is nothing to compare the only pane with");
    let two = [place(1, 0.0, 0.0, 396.0, 600.0), place(2, 404.0, 0.0, 396.0, 600.0)];
    assert!(picture(&two, 1).is_some() && picture(&two, 2).is_some());
    assert_eq!(picture(&two, 3), None, "a pane that is not among the places (a floating one) has no place to be shown at");
    assert_eq!(picture(&[], 1), None);
    assert_eq!(picture(&[place(1, 0.0, 0.0, 0.0, 0.0), place(2, 0.0, 0.0, 0.0, 0.0)], 1), None, "places with no room make no picture");
}

#[test]
fn two_panes_side_by_side_are_two_tiles_in_one_row_that_fill_the_width_of_the_picture() {
    let two = [place(1, 0.0, 0.0, 396.0, 600.0), place(2, 404.0, 0.0, 396.0, 600.0)];
    let map = picture(&two, 1).expect("a picture");
    assert_eq!(map.size.0, WIDTH, "the picture is as wide as the card says");
    assert!((map.size.1 - 600.0 * WIDTH / 800.0).abs() < 0.01, "and as high as the tab is, in proportion: {:?}", map.size);
    let (first, second) = (map.tiles[0].at, map.tiles[1].at);
    assert_eq!((map.tiles[0].pane, map.tiles[1].pane), (1, 2), "the tiles come in the order the panes were given");
    assert!(first.x <= INSET + 0.001 && (second.right() - (WIDTH - INSET)).abs() < 0.01, "the row fills the picture to the inset: {first:?} {second:?}");
    assert!(first.right() < second.x, "two panes that touch are two tiles with room between them: {first:?} {second:?}");
    assert!((first.y - second.y).abs() < 0.001 && (first.h - second.h).abs() < 0.001, "side by side they are as high as each other: {first:?} {second:?}");
    assert!(first.w > second.w - 0.5 && first.w < second.w + 0.5, "halves are halves: {first:?} {second:?}");
}

#[test]
fn a_tab_of_four_panes_is_four_tiles_that_do_not_overlap_and_that_keep_their_order() {
    let four = [place(1, 0.0, 0.0, 396.0, 296.0), place(2, 404.0, 0.0, 396.0, 296.0), place(3, 0.0, 304.0, 396.0, 296.0), place(4, 404.0, 304.0, 396.0, 296.0)];
    let map = picture(&four, 4).expect("a picture");
    assert_eq!(map.tiles.iter().map(|tile| tile.pane).collect::<Vec<_>>(), vec![1, 2, 3, 4]);
    for (a, left) in map.tiles.iter().enumerate() {
        for right in &map.tiles[a + 1..] {
            let apart = left.at.right() <= right.at.x || right.at.right() <= left.at.x || left.at.bottom() <= right.at.y || right.at.bottom() <= left.at.y;
            assert!(apart, "the tiles of {} and {} do not overlap: {:?} {:?}", left.pane, right.pane, left.at, right.at);
        }
    }
    let (one, two, three) = (map.tiles[0].at, map.tiles[1].at, map.tiles[2].at);
    assert!(one.x < two.x && one.y < three.y, "the first is at the top left, the second to its right and the third under it");
}

#[test]
fn a_tab_that_is_very_wide_or_very_tall_makes_a_picture_that_is_neither_a_hair_nor_a_column() {
    let wide = [place(1, 0.0, 0.0, 3000.0, 100.0), place(2, 0.0, 108.0, 3000.0, 100.0)];
    let flat = picture(&wide, 1).expect("a picture").size;
    assert_eq!(flat.0, WIDTH);
    assert_eq!(flat.1, LOWEST, "a tab far wider than it is high is a picture as low as the least, which is still one: {flat:?}");
    const { assert!(LOWEST < WIDTH, "and the least is lower than the picture is wide") };
    let tall = [place(1, 0.0, 0.0, 100.0, 3000.0), place(2, 108.0, 0.0, 100.0, 3000.0)];
    let thin = picture(&tall, 1).expect("a picture").size;
    assert_eq!(thin.1, HIGHEST, "a tab far higher than it is wide is a picture as high as the most: {thin:?}");
    const { assert!(HIGHEST > WIDTH, "and the most is higher than the picture is wide") };
}

#[test]
fn a_pane_that_has_almost_no_room_still_has_a_tile_of_a_point_or_more_each_way() {
    let crowded = [place(1, 0.0, 0.0, 5.0, 600.0), place(2, 13.0, 0.0, 787.0, 600.0)];
    let map = picture(&crowded, 1).expect("a picture");
    assert!(map.tiles[0].at.w >= 0.999 && map.tiles[0].at.h >= 0.999, "{:?}", map.tiles[0]);
}

/// The pointer is at this point of the window, as a hand puts it.
fn move_to(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The tile of the pane's head is rested on for longer than a tooltip waits (the other window tests of tooltips wait as long), and the frame after it is drawn.
fn rest_on_the_tile_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) {
    let (x, y) = probe::centre(&format!("pane-head-tile-{pane}")).unwrap_or_else(|| panic!("the tile of {pane} is not in the window; seen:\n{}", probe::all()));
    move_to(cx, handle, (x, y));
    let time = Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

#[gpui_kit::test]
fn the_tile_of_a_head_shows_where_its_pane_stands_after_a_rest(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    rest_on_the_tile_of(cx, handle, 92);
    assert!(probe::drawn_of("tooltip").is_some(), "the card comes after the pointer rests on the tile");
    assert!(probe::drawn_of("pane-minimap-92").is_some(), "with the picture of the tab in it, for the pane that the tile is of");
}

#[gpui_kit::test]
fn a_pane_alone_in_its_tab_shows_no_picture_from_its_tile(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = scene(cx, 800.0, &[94], None, None);
    rest_on_the_tile_of(cx, handle, 94);
    assert!(probe::drawn_of("pane-minimap-94").is_none(), "a pane that is alone in its tab has nothing to be shown among");
}
