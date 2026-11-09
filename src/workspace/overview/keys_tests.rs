//! Tab in the overview: it walks the overview's own stops (the overview, then the buttons of the choice of view) and goes round
//! inside it. It neither closes the overview nor goes on to the tabs and panes under it (a stop there is covered, and the keys that the
//! overview hears took it away), and Return on a button of the choice presses that button and not the card that the arrows are on.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window of two tabs with the overview open over them, in this view, and drawn.
fn opened(cx: &mut TestAppContext, mode: ViewMode) -> Opened {
    let opened = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "one", window, cx);
        tab_of(&mut ws, &[2], "two", window, cx);
        ws.active = 0;
        ws.open_overview_in(mode, window, cx);
        ws
    });
    for _ in 0..2 {
        cx.update_window(opened.1, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }
    opened
}

/// Where the keyboard is after each of `presses` presses of `keys`, and whether the overview is still open.
fn walked(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, keys: &str, presses: usize) -> Vec<(String, bool)> {
    (0..presses)
        .map(|_| {
            cx.update_window(handle, |_, window, cx| {
                window.press(keys, cx);
                window.render_frame(cx);
                (controls::stop_here(window).unwrap_or_else(|| "none".to_string()), workspace.read(cx).overview.is_some())
            })
            .expect("the window is open")
        })
        .collect()
}

#[gpui_kit::test]
fn tab_in_the_overview_walks_the_choice_of_view_and_goes_round_inside_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, ViewMode::Grid);
    let walk = walked(cx, handle, &workspace, "tab", 12);
    assert!(walk.iter().all(|(_, open)| *open), "Tab put the overview away: {walk:?}");
    let names: Vec<&str> = walk.iter().map(|(name, _)| name.as_str()).collect();
    for button in ["overview-board", "overview-grid"] {
        assert!(names.contains(&button), "Tab never came to {button}: {names:?}");
    }
    assert!(
        names.iter().all(|name| !name.starts_with("tab-") && !name.starts_with("pane-head")),
        "Tab went to what the overview covers: {names:?}"
    );
    let back = walked(cx, handle, &workspace, "shift-tab", 12);
    assert!(back.iter().all(|(_, open)| *open), "Shift-Tab put the overview away: {back:?}");
}

#[gpui_kit::test]
fn return_on_a_button_of_the_choice_presses_it_and_does_not_take_the_card_under_the_arrows(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, ViewMode::Grid);
    // The overview opens as the Grid: Tab until the keyboard is on the button of the Board, which is the form that Return then brings.
    let mut on_board = false;
    for _ in 0..8 {
        let at = walked(cx, handle, &workspace, "tab", 1).remove(0);
        if at.0 == "overview-board" {
            on_board = true;
            break;
        }
    }
    assert!(on_board, "Tab never came to the button of the Board");
    let after = walked(cx, handle, &workspace, "enter", 1).remove(0);
    assert!(after.1, "Return on the button of the Board put the overview away (it took the card that the arrows were on)");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.overview.as_ref().map(|overview| overview.mode)), Some(ViewMode::Board), "the Board is what Return pressed");
    assert_eq!(after.0, "overview-board", "the keyboard stays on the button that was pressed with the keys");
}

#[gpui_kit::test]
fn the_card_under_the_arrows_shows_no_ring_while_a_button_of_the_choice_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = opened(cx, ViewMode::Grid);
    let on_a_button = |cx: &mut TestAppContext| workspace.read_with(cx, |ws, _| ws.overview.as_ref().map(|overview| overview.on_a_button.get()));
    assert_eq!(on_a_button(cx), Some(false), "the keyboard is in the overview itself when it opens");
    walked(cx, handle, &workspace, "tab", 1);
    assert_eq!(on_a_button(cx), Some(true), "one Tab on, the keyboard is on the first button of the choice, and the ring is its alone");
    // The choice has two buttons now (the Board and the Grid): the first Tab is on the first, one more is on the second, the next is the overview.
    walked(cx, handle, &workspace, "tab", 2);
    assert_eq!(on_a_button(cx), Some(false), "after the last button the keyboard is in the overview again, and the card has its ring back");
}
