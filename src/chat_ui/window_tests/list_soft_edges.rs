//! The soft edges of the Thread's list (F04 of the study of the Thread's feel, b2018): where the pane is solid enough to be painted in its own colour, the rows go from whole
//! to gone at the top and at the foot of the list, at an edge that has more of the list behind it, instead of being cut at a line; at rest the last row
//! stands `FADE` points above the foot, so that the band never lies on it. Where the pane is see-through (the glass and every plain look) nothing is painted, and a band is a
//! picture only: a press on it is a press on the row under it (pinned by how the band is made: it has no hitbox and no listener).

use super::scroll_scan::*;
use super::*;
use std::collections::BTreeMap;

/// The window's height: shorter than the conversation at every width that is tried.
const HEIGHT: f32 = 520.0;

/// A long conversation in a window of the look `theme`.
fn opened_with(cx: &mut TestAppContext, theme: Theme) -> Opened {
    let scene = Scene { name: "list_soft_edges", history: finished(10), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, (700.0, HEIGHT));
    cx.update_window(opened.handle, |_, _, cx| opened.view.update(cx, |view, cx| view.set_theme(theme, cx))).expect("the window is open");
    opened.settle(cx, 300);
    opened
}

fn drawn(cx: &mut TestAppContext, opened: &Opened) -> BTreeMap<String, (f32, f32, f32, f32)> {
    cx.update_window(opened.handle, |_, window, cx| frames_of(window, cx)).expect("the window is open")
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
    let source = crate::testkit::tree::read("src/chat_ui/scroller.rs");
    let from = source.find("\nfn soft_edge(").expect("the band is made by `soft_edge` in scroller.rs");
    let body = &source[from..];
    let body = &body[..body.find("\n}\n").expect("the function ends at a closing brace on a line of its own")];
    for word in [".id(", "occlude", "block_mouse", "on_click", "on_mouse", "on_scroll", "on_drag", "hover", "cursor_", "tooltip", "key_context", "track_focus"] {
        assert!(!body.contains(word), "the soft edge is a picture, and it has `{word}` now: a press that is made in it would no longer reach the row under it");
    }
    assert!(body.contains(".opacity(visibility)") && body.contains("linear_gradient("), "and what it draws is the gradient of the pane's colour at the strength that it is given");
}
