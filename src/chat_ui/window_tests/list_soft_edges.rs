//! The soft edges of the Thread's list (F04 of the study of the Thread's feel, b2018): where the pane is solid enough to be painted in its own colour, the rows go from whole
//! to gone over `FADE` points at the top and at the foot of the list, at an edge that has more of the list behind it, instead of being cut at a line; at rest the last row
//! stands that far above the foot, so that the band never lies on it. Where the pane is see-through (the glass and every plain look) nothing is painted, and a band is a
//! picture only: a press on it is a press on the row under it (pinned by how the band is made: it has no hitbox and no listener). Each band is known by a name
//! (`chat-soft-top`, `chat-soft-bottom`), and the boxes are pinned at three widths.

use super::scroll_scan::*;
use super::*;
use crate::chat_ui::scroller::FADE;
use std::collections::BTreeMap;

/// The window's height: shorter than the conversation at every width that is tried.
const HEIGHT: f32 = 520.0;
/// The strip at the right edge of the list that the bands leave to the scrollbar.
const SCROLLBAR: f32 = 12.0;

/// A look whose card is wholly its own colour: the pane is solid.
fn solid_card() -> Theme {
    let theme = Theme::new(Appearance::Dark);
    Theme { card: gpui_kit::Hsla { a: 1.0, ..theme.card }, ..theme }
}

/// A long conversation in a window of the look `theme`.
fn opened_with(cx: &mut TestAppContext, theme: Theme) -> Opened {
    let scene = Scene { name: "list_soft_edges", history: finished(10), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, (700.0, HEIGHT));
    cx.update_window(opened.handle, |_, _, cx| opened.view.update(cx, |view, cx| view.set_theme(theme, cx))).expect("the window is open");
    opened.settle(cx, 300);
    opened
}

/// The window `width` wide, and what eases in settled.
fn at_width(cx: &mut TestAppContext, opened: &Opened, width: f32) {
    cx.update_window(opened.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(HEIGHT)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    opened.settle(cx, 300);
}

fn drawn(cx: &mut TestAppContext, opened: &Opened) -> BTreeMap<String, (f32, f32, f32, f32)> {
    cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open")
}

/// One band's box against the list's: as wide as the list but for the strip of the scrollbar, `FADE` high, at the top edge of the list or at its foot.
fn assert_band(what: &str, band: (f32, f32, f32, f32), list: &Snap, top: bool) {
    assert!((band.0 - list.left).abs() <= 0.5 && (band.2 - (list.width - SCROLLBAR)).abs() <= 0.5, "{what}: all the width of the list but the strip of the scrollbar: {band:?} in a list {} wide at {}", list.width, list.left);
    assert!((band.3 - FADE).abs() <= 0.5, "{what}: {FADE} points high: {band:?}");
    let edge = if top { band.1 - list.top } else { band.1 + band.3 - list.bottom };
    assert!(edge.abs() <= 0.5, "{what}: on the list's own edge ({} of the box {}..{}): {band:?}", if top { "top" } else { "foot" }, list.top, list.bottom);
}

#[gpui_kit::test]
fn on_a_solid_pane_the_list_dissolves_over_24_points_at_each_edge_that_has_more_behind_it_at_300_700_and_1200_points(cx: &mut TestAppContext) {
    let theme = solid_card();
    assert!(!theme.pane_is_see_through(), "the look of this test is a solid pane");
    let opened = opened_with(cx, theme);
    for width in [300.0, 700.0, 1200.0] {
        at_width(cx, &opened, width);

        // At the end of the Thread there is more above and nothing below: the top dissolves, the foot is whole, and the last row stands over where a band would be.
        opened.put(cx, Start::End);
        let (list, boxes) = (opened.read(cx), drawn(cx, &opened));
        let top = boxes.get("chat-soft-top").copied().unwrap_or_else(|| panic!("{width}: at the end the top dissolves: {:?}", names_with(&boxes, "chat-")));
        assert_band(&format!("{width} at the end"), top, &list, true);
        assert!(!boxes.contains_key("chat-soft-bottom"), "{width}: nothing is below the end, so nothing dissolves at the foot");
        let last = list.rows.iter().map(|(_, _, bottom)| *bottom).fold(f32::MIN, f32::max);
        assert!(last <= list.bottom - FADE + 0.5, "{width}: at rest the last row ends at {last}, over the {} where the foot's band would begin", list.bottom - FADE);

        // A reader above the end has more below as well: both edges dissolve.
        opened.put(cx, Start::Above(80.0));
        let (list, boxes) = (opened.read(cx), drawn(cx, &opened));
        let top = boxes.get("chat-soft-top").copied().unwrap_or_else(|| panic!("{width}: above the end the top dissolves: {:?}", names_with(&boxes, "chat-")));
        let foot = boxes.get("chat-soft-bottom").copied().unwrap_or_else(|| panic!("{width}: above the end the foot dissolves: {:?}", names_with(&boxes, "chat-")));
        assert_band(&format!("{width} above the end"), top, &list, true);
        assert_band(&format!("{width} above the end"), foot, &list, false);

        // At the very top of the Thread nothing is above it: only the foot dissolves.
        opened.put(cx, Start::Above(1.0e6));
        let (list, boxes) = (opened.read(cx), drawn(cx, &opened));
        assert!(!boxes.contains_key("chat-soft-top"), "{width}: nothing is above the first row, so nothing dissolves at the top: {:?}", names_with(&boxes, "chat-soft"));
        let foot = boxes.get("chat-soft-bottom").copied().unwrap_or_else(|| panic!("{width}: at the top the foot dissolves: {:?}", names_with(&boxes, "chat-")));
        assert_band(&format!("{width} at the top"), foot, &list, false);
    }
}

#[gpui_kit::test]
fn on_a_see_through_pane_no_edge_is_painted_at_any_place_of_the_list(cx: &mut TestAppContext) {
    let theme = Theme::new(Appearance::Dark);
    assert!(theme.pane_is_see_through(), "a plain look is see-through: nothing of the Thread's own can be painted in the colour of such a pane");
    let opened = opened_with(cx, theme);
    for (place, start) in [("the end", Start::End), ("above the end", Start::Above(80.0)), ("the top", Start::Above(1.0e6))] {
        opened.put(cx, start);
        let boxes = drawn(cx, &opened);
        assert!(names_with(&boxes, "chat-soft").is_empty(), "{place}: a see-through pane draws no band: {:?}", names_with(&boxes, "chat-soft"));
    }
}

#[test]
fn the_soft_edge_is_a_picture_that_holds_no_hitbox_and_hears_nothing() {
    // The press itself was tried in a window test at the foot, where it cannot be seen: while the band is drawn the Thread's own foot (`chat-fade-ground`, `ZONE` points of bare
    // ground that blocks the pointer and lets the wheel through) stands over the whole of it and takes that press, which the older `thread_foot` tests pin. So what is pinned here
    // is how the band is made, and it is the same at the top: an element with no id, no listener and no `occlude`, which the library gives no hitbox, so a press, a drag, a
    // selection and the wheel reach the row under it.
    let source = include_str!("../scroller.rs");
    let from = source.find("\nfn soft_edge(").expect("the band is made by `soft_edge` in scroller.rs");
    let body = &source[from..];
    let body = &body[..body.find("\n}\n").expect("the function ends at a closing brace on a line of its own")];
    for word in [".id(", "occlude", "block_mouse", "on_click", "on_mouse", "on_scroll", "on_drag", "hover", "cursor_", "tooltip", "key_context", "track_focus"] {
        assert!(!body.contains(word), "the soft edge is a picture, and it has `{word}` now: a press that is made in it would no longer reach the row under it");
    }
    assert!(body.contains(".opacity(visibility)") && body.contains("linear_gradient("), "and what it draws is the gradient of the pane's colour at the strength that it is given");
}
