//! The sheet in which a pull request is made (`card/ship_view.rs`) lies over the body of the Files panel. A press beside it does not put it
//! away (Esc and its Close, Cancel and cross buttons do), so such a press only moves the keyboard to what was pressed and the sheet stays; and
//! however it goes, the keyboard is back in the pane and no shortcut is dead. If a press beside it is ever to close it, its press listener must
//! say `window.prevent_default()` (GPUI gives the focus to a tracked element after the element's own listeners) and the first test here must
//! read the keyboard after it, as the test of the menu of marks does (`scrim_keyboard_tests.rs`, which has the helpers).

use super::scrim_keyboard_tests::{Layer, at, assert_shortcuts_work, back_to_the_pane, drawn, press_at, put_the_sessions_card_away};
use super::panel_foot_tests::Scaled;
use super::scene_tests::{press, scene};
use super::*;
use crate::workspace::popover_kit::{click, spots};
use gpui_kit::{AnyWindowHandle, MouseButton, TestAppContext};

/// The Files panel is open at the right and the sheet for a pull request lies over it, with the keyboard in it as it has it when it opens.
/// GitHub is said not to be there, so that the sheet asks nothing of git or of the network away from the window. The Sessions card, which the scene opens with, is put away first (his A1089a:
/// it is a layer over the whole window that shuts at a press elsewhere, so a press beside the sheet would meet it first).
fn open_the_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Layer {
    put_the_sessions_card_away(cx, handle, workspace);
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            // The panel follows the folder that it already follows: it does not go to look for the folder of the pane.
            ws.files.following = ws.current_directory(cx);
            ws.files.open = true;
            ws.files.card.ship.prs.last = Some(Err(gitops::Error::GhMissing));
            ws.ship_open_sheet(window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    // The panel comes in from the edge over 200 ms of the motion clock (`dock-width-files`) and its box clips the sheet while it does: a button of
    // the sheet that is clicked before the panel is all there is not under the pointer. A shard of the unit tests is slow enough for the panel to
    // be there by then and a lone run is not (it failed every time), so the clock is run past the slide and the window drawn again.
    crate::widgets::advance_clock(std::time::Duration::from_millis(500));
    drawn(cx, handle);
    let held = cx.update(|cx| vec![workspace.read(cx).files.card.ship.sheet.as_ref().expect("the sheet of a pull request is open").focus.clone()]);
    let layer = Layer { held, stands: |ws| ws.files.card.ship.sheet.is_some() };
    layer.has_the_keyboard(cx, handle, workspace, "the sheet of a pull request");
    layer
}

#[gpui_kit::test]
fn a_press_beside_the_sheet_of_a_pull_request_does_not_put_it_away_and_the_keyboard_goes_where_the_press_was(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let sheet = open_the_sheet(cx, handle, &workspace);
    // The panes are beside the sheet, which is over the panel at the right. A press on a pane puts the keyboard in it. Mended to the new fact (his A1089a, rule 8): the panel is half of the room,
    // so the point (700, 400) is no longer on the pane in every window: the press is in the middle of the pane's own column, under its head.
    let head = spots(cx, handle, "pane-head-1").get("pane-head-1").copied().expect("the pane's head is drawn");
    press_at(cx, handle, MouseButton::Left, head[0] + head[2] / 2.0, head[1] + 300.0);
    assert!(sheet.stands(cx, &workspace), "a press beside the sheet put it away: it is not a layer that a press beside it closes");
    let here = at(cx, handle, &workspace, &sheet.held);
    assert!(!here.in_layer && here.in_pane, "the keyboard is not where the press was, in the pane: {here:?}");
    assert_shortcuts_work(cx, handle, &workspace, "a press beside the sheet of a pull request");
}

#[gpui_kit::test]
fn a_press_on_the_sheet_of_a_pull_request_does_not_put_it_away_and_leaves_the_keyboard_in_it(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let sheet = open_the_sheet(cx, handle, &workspace);
    // The corner of the sheet that nothing is drawn in: the room under its last row.
    let at_sheet = spots(cx, handle, "ship-sheet").get("ship-sheet").copied().expect("the sheet is drawn");
    press_at(cx, handle, MouseButton::Left, at_sheet[0] + 4.0, at_sheet[1] + at_sheet[3] - 4.0);
    sheet.has_the_keyboard(cx, handle, &workspace, "the sheet of a pull request after a press on it");
}

#[gpui_kit::test]
fn esc_and_the_buttons_of_the_sheet_of_a_pull_request_put_it_away_and_the_keyboard_is_in_the_pane(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    let (_guard, handle, workspace, _told) = scene(cx);
    let sheet = open_the_sheet(cx, handle, &workspace);
    press(cx, handle, "escape");
    sheet.is_gone(cx, handle, &workspace, "Esc in the sheet of a pull request");
    back_to_the_pane(cx, handle, &workspace);
    // Its Close (the buttons are pressed at the let-go, after the press that gave the sheet the keyboard) and its cross.
    for name in ["ship-sheet-cancel", "ship-sheet-close"] {
        let sheet = open_the_sheet(cx, handle, &workspace);
        click(cx, handle, "ship-sheet", name);
        sheet.is_gone(cx, handle, &workspace, &format!("{name} of the sheet of a pull request"));
        back_to_the_pane(cx, handle, &workspace);
    }
}
