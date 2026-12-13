//! The card of a close names the agents that the closed pane started and that are at work or wait for the person (`close_card_lines`), in whatever tab they stand, because closing a pane ends
//! every pane it began (`Request::Close`): an idle Manager whose worker works asks, the card names the worker beside the Manager's own work, and a press on its row takes the person to the tab of
//! the worker. A worker that is not busy is not named, and a pane that started none asks as before.

use super::*;

/// The pane `child` was started by the pane `parent`, as the session knows it.
fn started_by(cx: &mut TestAppContext, scene: &Scene, child: PaneId, parent: PaneId) {
    cx.update(|cx| scene.view.update(cx, |ws, _| ws.session.set_parent_for_test(child, Some(parent))));
}

#[gpui_kit::test]
fn an_idle_pane_that_started_a_busy_agent_in_another_tab_asks_with_a_card_that_names_that_agent(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    started_by(cx, &scene, FIRST + 2, FIRST + 1);
    set(cx, &scene, FIRST + 2, AgentState::Working, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 3, "nothing is closed by the first press");
    assert!(is_open(cx, &scene), "the card is up");
    assert_eq!(named(cx, &scene), vec![(FIRST + 2, Stand::Working)], "the worker is named, though it stands in another tab");
    assert_eq!(note(cx, &scene, FIRST + 1), None, "no line says it as well");
}

#[gpui_kit::test]
fn the_card_names_the_pane_and_the_agents_it_started_with_what_waits_first(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2], &[FIRST + 3]]);
    started_by(cx, &scene, FIRST + 2, FIRST + 1);
    // A pane that the worker started is the Manager's as well: it goes with them.
    started_by(cx, &scene, FIRST + 3, FIRST + 2);
    set(cx, &scene, FIRST + 1, AgentState::Working, false);
    set(cx, &scene, FIRST + 2, AgentState::Done, false);
    set(cx, &scene, FIRST + 3, AgentState::Waiting, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(named(cx, &scene), vec![(FIRST + 3, Stand::Waiting), (FIRST + 1, Stand::Working)], "the one that waits first, and the one in between that is done is not named");
}

#[gpui_kit::test]
fn an_agent_that_a_worker_started_asks_though_the_pane_and_the_worker_between_are_idle(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2], &[FIRST + 3]]);
    started_by(cx, &scene, FIRST + 2, FIRST + 1);
    started_by(cx, &scene, FIRST + 3, FIRST + 2);
    set(cx, &scene, FIRST + 3, AgentState::Working, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 4, "nothing is closed by the first press");
    assert_eq!(named(cx, &scene), vec![(FIRST + 3, Stand::Working)], "what the worker's worker is doing goes with the pane, so it is asked about");
}

// Mended to the new fact: where something runs the way to a pane is a press on its row; the button `Go to pane` is for what was not looked at only.
#[gpui_kit::test]
fn a_press_on_the_row_of_the_worker_takes_the_person_to_its_tab(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    started_by(cx, &scene, FIRST + 2, FIRST + 1);
    set(cx, &scene, FIRST + 2, AgentState::Waiting, false);
    close_tab(cx, &scene, 1, false);
    click(cx, scene.handle, "close-ask", "close-ask-row-0");
    let (active, focused) = cx.read(|cx| (scene.view.read(cx).active, scene.view.read(cx).tabs[2].focused));
    assert_eq!((active, focused, tabs(cx, &scene)), (2, FIRST + 2, 3), "the tab of the worker is in front, with the keyboard in the worker, and nothing is closed");
    assert!(!is_open(cx, &scene));
}

#[gpui_kit::test]
fn close_ends_the_tab_that_was_asked_about_and_a_worker_that_is_not_busy_is_not_named(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[FIRST], &[FIRST + 1], &[FIRST + 2]]);
    started_by(cx, &scene, FIRST + 2, FIRST + 1);
    // Nothing to ask about: the worker is done and looked at, and the pane that started it is idle.
    set(cx, &scene, FIRST + 2, AgentState::Done, false);
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "a worker that is not busy is no reason to ask");
    assert!(!is_open(cx, &scene));
}
