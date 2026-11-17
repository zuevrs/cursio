//! The way back to the end of the Thread is a quiet round arrow (the owner's A959, design66 `P5_A`; Cursor's): 24 round, no fill, a ring of one point of the ink at 12 per cent, the arrow in the
//! dim ink, in the middle of the list with its bottom edge where the pill's was, and no word on it (`Latest` and `N new` are gone). What has come while the reader was above the end is a count on
//! its top right corner: 14 high, the accent under digits of 9 points. Under the pointer it is washed with the ink at 8 per cent, and a rest on it says what it is and the key of the table.

use super::foot_chip_kind::fills_in;
use super::menus_and_slash::rested;
use super::message_time::{middle, move_to};
use super::scroll_scan::*;
use super::*;
use std::collections::BTreeMap;

const PANE: (f32, f32) = (860.0, 520.0);

type Box4 = (f32, f32, f32, f32);

fn opened_above(cx: &mut TestAppContext) -> Opened {
    let scene = Scene { name: "way_to_the_end", history: finished(14), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, PANE);
    opened.put(cx, Start::Above(60.0));
    opened
}

fn drawn(cx: &mut TestAppContext, opened: &Opened) -> BTreeMap<String, Box4> {
    cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open")
}

fn at(boxes: &BTreeMap<String, Box4>, name: &str) -> Box4 {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// The round button itself: what a script knows as `chat-latest` is the box inside its ring of one point (the content box), so the button is that box and the ring around it.
fn outer(inside: Box4) -> Box4 {
    (inside.0 - 1.0, inside.1 - 1.0, inside.2 + 2.0, inside.3 + 2.0)
}

/// The border of each quad that lies wholly in `of`, as (width in points, colour): what a ring is.
fn rings_in(window: &Window, of: Box4) -> Vec<(f32, gpui_kit::Hsla)> {
    let scale = window.scale_factor();
    let points = |value: gpui_kit::ScaledPixels| f64::from(value) as f32 / scale;
    window
        .painted_quads()
        .iter()
        .filter_map(|quad| {
            let (left, top) = (points(quad.bounds.origin.x), points(quad.bounds.origin.y));
            let (width, height) = (points(quad.bounds.size.width), points(quad.bounds.size.height));
            let inside = left >= of.0 - 0.5 && top >= of.1 - 0.5 && left + width <= of.0 + of.2 + 0.5 && top + height <= of.1 + of.3 + 0.5;
            let thick = points(quad.border_widths.top);
            (inside && thick > 0.0).then_some((thick, quad.border_color))
        })
        .collect()
}

#[gpui_kit::test]
fn the_way_to_the_end_is_a_round_arrow_of_24_with_a_ring_and_no_fill_and_no_word_in_the_middle_where_the_pill_stood(cx: &mut TestAppContext) {
    let opened = opened_above(cx);
    let up = drawn(cx, &opened);
    let (list, way) = (opened.read(cx), outer(at(&up, "chat-latest")));
    assert!((way.2 - 24.0).abs() <= 0.5 && (way.3 - 24.0).abs() <= 0.5, "the way to the end is a round button of 24, with no word to make it wider: {way:?}");
    let middle_of_list = list.left + list.width / 2.0;
    assert!((way.0 + way.2 / 2.0 - middle_of_list).abs() <= 1.5, "it stands in the middle of the list: {way:?} in a list at {} that is {} wide", list.left, list.width);
    // The bottom edge is where the pill's was: a rem and the margin of the pill above the foot of the list.
    assert!(((list.bottom - (way.1 + way.3)) - (16.0 + S2)).abs() <= 1.5, "its bottom edge is {} above the foot of the list: {way:?} in a list that ends at {}", list.bottom - (way.1 + way.3), list.bottom);
    assert!(!up.contains_key("chat-latest-count"), "nothing has come: no count on it: {:?}", names_with(&up, "chat-latest"));
    let theme = opened.view.read_with(cx, |view, _| view.theme);
    cx.update_window(opened.handle, |_, window, _| {
        assert!(fills_in(window, way).is_empty(), "no fill at rest: {:?}", fills_in(window, way));
        let rings = rings_in(window, way);
        let ring = rings.iter().find(|(thick, _)| (thick - 1.0).abs() <= 0.1).unwrap_or_else(|| panic!("a ring of one point is drawn in its box: {rings:?}"));
        assert!((ring.1.a - 0.12).abs() <= 0.01, "the ring is the ink at 12 per cent, not {}", ring.1.a);
        assert_eq!((ring.1.h, ring.1.s, ring.1.l), (theme.text.h, theme.text.s, theme.text.l), "and the ink is the text's own colour");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_has_come_while_the_reader_was_above_is_a_count_on_the_top_right_corner_in_the_accent(cx: &mut TestAppContext) {
    let opened = opened_above(cx);
    opened.view.update(cx, |view, cx| {
        view.unread = 3;
        cx.notify();
    });
    opened.settle(cx, 100);
    let up = drawn(cx, &opened);
    let (way, count) = (outer(at(&up, "chat-latest")), at(&up, "chat-latest-count"));
    assert!(up.contains_key("chat-latest-3"), "the way to the end is told how many are new: {:?}", names_with(&up, "chat-latest"));
    assert!((count.3 - 14.0).abs() <= 0.5 && count.2 >= 14.0 - 0.5, "the count is 14 high and at least as wide: {count:?}");
    assert!(count.0 + count.2 > way.0 + way.2 && count.1 < way.1, "it stands on the top right corner of the button: {count:?} on {way:?}");
    assert!((way.2 - 24.0).abs() <= 0.5, "and the button is as wide as it was with no count: {way:?}");
    let theme = opened.view.read_with(cx, |view, _| view.theme);
    cx.update_window(opened.handle, |_, window, _| {
        let fills = fills_in(window, count);
        assert_eq!(fills, vec![theme.accent.a], "the count is on the accent: {fills:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_way_to_the_end_is_washed_with_the_ink_at_8_per_cent_under_the_pointer_and_a_rest_on_it_says_what_it_is(cx: &mut TestAppContext) {
    let opened = opened_above(cx);
    let way = outer(at(&drawn(cx, &opened), "chat-latest"));
    let (x, y) = middle(way);
    move_to(cx, opened.handle, x, y);
    cx.update_window(opened.handle, |_, window, _| {
        let fills = fills_in(window, way);
        assert_eq!(fills.len(), 1, "one wash under the pointer: {fills:?}");
        assert!((fills[0] - 0.08).abs() <= 0.005, "of the ink at 8 per cent, not {}", fills[0]);
    })
    .unwrap();
    rested(cx);
    let tipped = drawn(cx, &opened);
    assert!(tipped.contains_key("tooltip"), "a pointer at rest on it is told what it is and its key: {:?}", names_with(&tipped, ""));
    move_to(cx, opened.handle, 1.0, 1.0);
}
