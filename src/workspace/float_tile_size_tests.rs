//! The size a float has when it comes out of its tile: the tile's own, held between the least and the most that a float is (`float/model.rs`, `size_of_tile`), read from the layout
//! of the tab in front when the pane pops out. The numbers of the holding, then GPUI's test window and the real `pop_out`.

use super::float::model::{self, MAX_H_SHARE, MAX_W_SHARE, MIN_H, MIN_W, size_in, size_of_tile};
use super::float_window_tests::{open, run};
use crate::layout::Rect;
use gpui_kit::TestAppContext;

fn area() -> Rect {
    Rect::new(0.0, 40.0, 1000.0, 700.0)
}

#[test]
fn a_float_that_comes_out_of_a_tile_is_that_tile_held_between_the_least_and_the_most() {
    let in_points = |tile: Rect| size_in(area(), Some(size_of_tile(area(), tile)));
    let is = |got: (f32, f32), want: (f32, f32)| (got.0 - want.0).abs() < 0.01 && (got.1 - want.1).abs() < 0.01;
    // A tile between the least and the most is the float's own size.
    let made = in_points(Rect::new(0.0, 40.0, 400.0, 300.0));
    assert!(is(made, (400.0, 300.0)), "{made:?}");
    // A tall tile is as wide as it is and as tall as a float may be; a wide one is the other way round.
    let tall = in_points(Rect::new(0.0, 40.0, 300.0, 700.0));
    assert!(is(tall, (300.0, area().h * MAX_H_SHARE)), "{tall:?}");
    let wide = in_points(Rect::new(0.0, 40.0, 1000.0, 200.0));
    assert!(is(wide, (area().w * MAX_W_SHARE, 200.0)), "{wide:?}");
    // A tile smaller than the least is made the least.
    let small = in_points(Rect::new(0.0, 40.0, 100.0, 60.0));
    assert!(is(small, (MIN_W, MIN_H)), "{small:?}");
    // The shares are what a saved size may be, even for a tile as big as the tab, and a tab with no room is not divided by nothing.
    let whole = size_of_tile(area(), area());
    assert!((0.05..=MAX_W_SHARE).contains(&whole.w) && (0.05..=MAX_H_SHARE).contains(&whole.h), "{whole:?}");
    let none = size_of_tile(Rect::new(0.0, 0.0, 0.0, 0.0), Rect::new(0.0, 0.0, 0.0, 0.0));
    assert!(none.w.is_finite() && none.h.is_finite(), "{none:?}");
}

#[gpui_kit::test]
fn a_pane_pops_out_at_the_size_of_its_tile_held_between_the_least_and_the_most_a_float_may_have(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let (tile, area) = run(cx, handle, &view, |ws, _, _| {
        (ws.layout.rect_of(2).expect("pane 2 is laid out"), super::drop_preview::area_of(&ws.layout).expect("the panes have a room"))
    });
    run(cx, handle, &view, |ws, window, cx| {
        ws.tabs[0].focused = 2;
        assert!(ws.pop_out(2, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        let float = ws.float.get(ws.tabs[0].id, 2).expect("pane 2 floats");
        let size = float.size.expect("it keeps the size of its tile and not the size of a float that was never sized");
        assert_eq!(size, model::size_of_tile(area, tile));
        assert!(size.w <= MAX_W_SHARE && size.h <= MAX_H_SHARE, "{size:?}: a saved size may be no more");
        // As wide and as tall as the tile, no less than the least and no more than the most.
        let (w, h) = model::size_in(area, float.size);
        let (want_w, want_h) = (tile.w.max(MIN_W).min(area.w * MAX_W_SHARE), tile.h.max(MIN_H).min(area.h * MAX_H_SHARE));
        assert!((w - want_w).abs() < 0.5 && (h - want_h).abs() < 0.5, "({w}, {h}) from a tile of {tile:?} in {area:?}, wanted ({want_w}, {want_h})");
    });
}

#[gpui_kit::test]
fn a_pane_of_a_tab_behind_pops_out_with_no_size_of_its_own_and_so_at_the_size_of_a_float_never_sized(cx: &mut TestAppContext) {
    // The layout is the tab in front's: the box of a tile of another tab is not known, so the float has none to take its size from.
    let (_guard, handle, view) = open(cx, &[&[1, 2], &[4, 5]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert_eq!(ws.float_size_of_tile(5), None, "pane 5 is not laid out: its tab is behind");
        assert!(ws.pop_out(5, window, cx));
        let tab = ws.tabs[1].id;
        assert_eq!(ws.float.get(tab, 5).expect("pane 5 floats").size, None);
    });
}
