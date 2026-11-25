//! The card that closing a pane asks (`close_ask.rs`) when the pane goes another way while the card is up: its program ends on its own, as the program of a busy agent may while a person reads who
//! would be ended. The card is not drawn then (what it asks about is gone), and the tab that it made stand back stands up again: a tab left faint under no card looks off for nothing, and stays so.

use super::*;

#[gpui_kit::test]
fn a_tab_that_stood_back_for_the_question_of_a_pane_that_ends_meanwhile_stands_up_again(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1, FIRST + 2]]);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    close_pane(cx, &scene, FIRST + 1);
    let tab = cx.read(|cx| scene.view.read(cx).tabs[1].id);
    assert!(!drawn(cx, scene.handle, "close-ask").is_empty(), "the card is up");
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask_tab()), Some(tab), "and the tab it is about stands back");
    // The program of the pane ends by itself while the card is read.
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.pane_exited(FIRST + 1, 0, window, cx))).expect("the window is open");
    settle(cx, &scene);
    assert!(cx.read(|cx| !scene.view.read(cx).panes.contains_key(&(FIRST + 1))), "the pane is gone");
    assert!(drawn(cx, scene.handle, "close-ask").is_empty(), "so the card is not drawn");
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask_tab()), None, "and the tab does not stand back for a card that is not there");
    assert_eq!(cx.read(|cx| scene.view.read(cx).tabs[1].root.leaves()), vec![FIRST + 2], "the other pane of the tab stays");
}
