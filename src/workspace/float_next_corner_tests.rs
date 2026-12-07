//! `Move floating pane to the next corner`, the palette's row for the keyboard (`float/mod.rs`): the float that has the keyboard goes one corner clockwise, a float that stood there
//! takes the corner it leaves, and the row is listed only while there is a float that is drawn to move. GPUI's test window; the glide between two corners is `float/frame.rs`'s.

use super::float::Corner;
use super::float_window_tests::{open, run};
use super::*;
use crate::palette::{Choice, Command};
use gpui_kit::TestAppContext;

/// The corner the pane `id` floats in, none when it is not a float.
fn corner_of(ws: &Workspace, id: PaneId) -> Option<Corner> {
    let tab = ws.tab_of_pane(id).and_then(|ix| ws.tabs.get(ix))?;
    ws.float.get(tab.id, id).map(|float| float.corner)
}

/// Whether the palette lists the row now.
fn offered(cx: &mut TestAppContext, view: &Entity<Workspace>) -> bool {
    cx.update(|cx| {
        let entries = view.read(cx).palette_entries(cx);
        entries.iter().any(|entry| entry.choice == Choice::Command(Command::MoveFloatingPaneToNextCorner))
    })
}

#[gpui_kit::test]
fn the_row_is_listed_for_a_float_and_each_press_moves_it_one_corner_clockwise_and_keeps_the_keyboard_on_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    assert!(!offered(cx, &view), "a tiled pane has no corner to move to");
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::PopOutPane, window, cx));
    cx.update(|cx| assert_eq!(corner_of(view.read(cx), 1), Some(Corner::BottomRight), "the first pop out takes the corner of the picture"));
    assert!(offered(cx, &view), "a float that has the keyboard is offered the move");
    // Clockwise from the bottom right: the bottom left, the top left, the top right, and the bottom right again.
    for want in [Corner::BottomLeft, Corner::TopLeft, Corner::TopRight, Corner::BottomRight] {
        run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::MoveFloatingPaneToNextCorner, window, cx));
        cx.update(|cx| {
            let ws = view.read(cx);
            assert_eq!(corner_of(ws, 1), Some(want));
            assert_eq!(ws.tabs[0].focused, 1, "the float keeps the keyboard");
        });
    }
}

#[gpui_kit::test]
fn a_float_that_moves_into_the_corner_of_another_changes_places_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3, 4]]);
    run(cx, handle, &view, |ws, window, cx| {
        assert!(ws.pop_out(1, window, cx));
        assert!(ws.pop_out(2, window, cx));
    });
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!((corner_of(ws, 1), corner_of(ws, 2)), (Some(Corner::BottomRight), Some(Corner::BottomLeft)), "each took the next free corner");
        assert_eq!(ws.tabs[0].focused, 1, "and the keyboard stayed with the first");
    });
    run(cx, handle, &view, |ws, window, cx| ws.run_command(Command::MoveFloatingPaneToNextCorner, window, cx));
    cx.update(|cx| {
        let ws = view.read(cx);
        assert_eq!(corner_of(ws, 1), Some(Corner::BottomLeft), "the float with the keyboard went one corner clockwise");
        assert_eq!(corner_of(ws, 2), Some(Corner::BottomRight), "the float that stood there took the corner it left");
    });
}

#[gpui_kit::test]
fn a_pane_that_is_not_a_float_is_told_so_and_nothing_moves(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, &[&[1, 2, 3], &[4]]);
    let moved = run(cx, handle, &view, |ws, _, cx| ws.move_focused_float(cx));
    assert!(!moved, "a tiled pane has no corner");
    cx.update(|cx| {
        let ws = view.read(cx);
        assert!(ws.float.is_empty());
        assert_eq!(ws.tabs[0].root.leaves(), vec![1, 2, 3], "the split is as it was");
    });
}
