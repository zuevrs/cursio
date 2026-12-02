//! A pointer that did not move brings no head (his b4681, «когда раскрываешь сайдбар - заголовок ... на доли секунды мигает хотя скрыт должен быть»). `heads_still.rs` is the rule with no window
//! in it; this is the window that obeys it: a pane grows under a pointer that rests where its head will stand, and the head is not drawn until the pointer moves.
use crate::testkit::steps::{point_at, settle};
use crate::workspace::chrome_window_tests::scene;
use crate::workspace::popover_kit::spots;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Whether GPUI draws the tile of the head of `pane`: the part of the head that comes with the pointer at rest, as GPUI itself says it (`visible` is false for a part that is clear).
fn lit(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(("pane-head-tile", pane)).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("the head of pane {pane} is not in the window"))
}

#[gpui_kit::test]
fn a_pane_that_grows_under_a_pointer_that_did_not_move_brings_its_head_only_when_the_pointer_moves(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, &[91, 92], None, None);
    let head = spots(cx, handle, "pane-head-")["pane-head-92"];
    let on_it = (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0);

    // The pointer is moved onto the head of the second pane: that head is drawn, and the first pane's, which the pointer is not on, is not.
    point_at(cx, handle, on_it);
    assert!(lit(cx, handle, 92), "the pointer was moved onto the head: it is drawn");
    assert!(!lit(cx, handle, 91), "and the head of the pane beside it is not");

    // The first pane is closed: the second takes its room, so what lies under the place where the pointer is changed, and the pointer has not moved. The head is clear, as it was before the
    // pane moved under a pointer that was elsewhere (the window's pill that goes under a pointer on the first head is the same: `heads_still::tests`).
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_pane(91, false, window, cx))).expect("the window is open");
    settle(cx, handle);
    assert!(!lit(cx, handle, 92), "the pane moved under a pointer that did not: its head is not drawn until the pointer moves");

    // The hand rests on the mouse and slips by a point (the press of the button that put the sidebar away does it): that is no move of the person's, and the head stays clear.
    point_at(cx, handle, (on_it.0 + 1.0, on_it.1));
    assert!(!lit(cx, handle, 92), "a slip of a point is a hand at rest: the head is not drawn");

    // Mended with the slip: a move of two points used to draw the head; the move that does is `SLIP` away from where the heads were held, and the head under it is drawn as it always was.
    point_at(cx, handle, (on_it.0 + super::heads_still::SLIP + 2.0, on_it.1));
    assert!(lit(cx, handle, 92), "the pointer moved: the head under it is drawn");
}

/// The press of a pane's own close button: the pointer rests on the head of the pane that goes, and the pane beside it grows under the place, so GPUI finds a head under the pointer that it was
/// not on before and says so at the next frame, with no move. That head is not drawn (it was, in a window drawn by the scripts: the first reading of the rule took GPUI's word for a move).
#[gpui_kit::test]
fn the_pane_beside_one_that_is_closed_under_the_pointer_brings_no_head_that_gpui_finds_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1000.0, &[91, 92], None, None);
    let head = spots(cx, handle, "pane-head-")["pane-head-91"];
    let on_it = (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0);
    point_at(cx, handle, on_it);
    assert!(lit(cx, handle, 91), "the pointer was moved onto the head of the first pane: it is drawn");
    assert!(!lit(cx, handle, 92), "and the head of the pane beside it is not");

    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.request_close_pane(91, false, window, cx))).expect("the window is open");
    settle(cx, handle);
    settle(cx, handle);
    assert!(!lit(cx, handle, 92), "the pane beside took the place under a pointer that did not move: its head is not drawn, though GPUI finds the pointer on it");
    // Nor is a piece of it: the close button of that head is under the pointer, and a face drawn on it, with its picture out, was a square with nothing in it at the corner of the pane.
    crate::controls::forget_pictures();
    settle(cx, handle);
    assert!(crate::controls::faces_held().contains("pane-close-92"), "the buttons of a head that is not drawn draw no face for the pointer that is on one of them");

    point_at(cx, handle, (on_it.0 + super::heads_still::SLIP + 2.0, on_it.1));
    assert!(lit(cx, handle, 92), "the pointer moved: the head under it is drawn");
    crate::controls::forget_pictures();
    settle(cx, handle);
    assert!(!crate::controls::faces_held().contains("pane-close-92"), "and its buttons are as buttons are: the pointer lights the one it is on");
}

#[gpui_kit::test]
fn a_head_that_a_pointer_was_moved_onto_stays_drawn_while_nothing_changes_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = scene(cx, 1000.0, &[91, 92], None, None);
    let head = spots(cx, handle, "pane-head-")["pane-head-91"];
    let on_it = (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0);
    point_at(cx, handle, on_it);
    assert!(lit(cx, handle, 91), "the pointer was moved onto the head: it is drawn");
    // Time passes and the window is drawn again with nothing changed: the head stays, a pointer that rests on a head keeps it.
    settle(cx, handle);
    settle(cx, handle);
    assert!(lit(cx, handle, 91), "nothing moved under the pointer: the head stays");
}
