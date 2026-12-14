//! Where the keyboard is when the panes of a Computer whose server was replaced are made again (`Workspace::carry_on_lost`). The news is nobody's asking, so a person who is typing in the
//! palette keeps the keyboard there, and where it was in a pane that is made again it goes to the pane that took its place.

use super::*;
use crate::workspace::popover_dismiss_tests::settled;

/// The panes of the first tab hear that their server is gone, as each does when the link comes up with another server, and the window looks at them.
fn server_replaced(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Vec<PaneId> {
    let before = cx.update(|cx| ws.read(cx).tabs[0].root.leaves());
    cx.update(|cx| {
        for id in &before {
            let terminal = ws.read(cx).panes[id].terminal.clone();
            terminal.update(cx, |terminal, _| terminal.lost = true);
        }
    });
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.carry_on_lost(window, cx))).expect("the window is open");
    settled(cx, handle);
    before
}

#[gpui_kit::test]
fn panes_that_are_made_again_leave_the_keyboard_in_the_palette_that_a_person_is_typing_in(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-keyboard-palette");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.toggle_palette(window, cx))).expect("the window is open");
    settled(cx, handle);
    let in_the_palette = |cx: &mut TestAppContext| {
        handle
            .update(cx, |_, window, cx| ws.read(cx).palette.as_ref().is_some_and(|palette| palette.read(cx).focus_handle(cx).is_focused(window)))
            .expect("the window is open")
    };
    assert!(in_the_palette(cx), "the key does not open the palette with the keyboard in its field");
    let before = server_replaced(cx, handle, &ws);
    let after = cx.update(|cx| ws.read(cx).tabs[0].root.leaves());
    assert!(after.iter().all(|id| !before.contains(id)), "each pane is made again: {before:?} became {after:?}");
    assert!(in_the_palette(cx), "the panes that were made again took the keyboard from the palette");
}

#[gpui_kit::test]
fn the_keyboard_that_was_in_a_pane_that_is_made_again_goes_to_the_pane_that_took_its_place(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-keyboard-pane");
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.focus_current(window, cx))).expect("the window is open");
    settled(cx, handle);
    let before = server_replaced(cx, handle, &ws);
    let (focused, kept) = cx.update(|cx| {
        let ws = ws.read(cx);
        (ws.tabs[0].focused, before.contains(&ws.tabs[0].focused))
    });
    assert!(!kept, "the pane that has the keyboard is one of the new ones, not the pane that went");
    let in_the_pane = handle
        .update(cx, |_, window, cx| ws.read(cx).panes.get(&focused).is_some_and(|pane| pane.holds_keyboard(window, cx)))
        .expect("the window is open");
    assert!(in_the_pane, "the keyboard is not in the pane that took the place of the one that had it");
}
