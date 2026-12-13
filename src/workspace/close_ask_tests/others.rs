//! `Close other tabs` asks with the card of the cross of one tab, and not with a line (his A1396, «где то все решается закрытием крестика»): one card for the lot, which names what runs in the tabs
//! that would close, and whose answers close them all or none. A close where nothing runs asks nothing. The tests are of what the card names and what the answers do, never of how it looks.

use super::*;
use crate::workspace::close_ask::Answer;

/// Numbers that no other test of the card gives a pane.
const SECOND: PaneId = FIRST + 40;

fn close_but(cx: &mut TestAppContext, scene: &Scene, keep_ix: usize, after_only: bool) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let keep = ws.tabs[keep_ix].id;
            ws.close_tabs_but(keep, after_only, window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, scene);
}

fn answer(cx: &mut TestAppContext, scene: &Scene, answer: Answer) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.answer_close_ask(answer, window, cx))).expect("the window is open");
    settle(cx, scene);
}

fn id_of(cx: &mut TestAppContext, scene: &Scene, ix: usize) -> u64 {
    cx.read(|cx| scene.view.read(cx).tabs[ix].id)
}

fn in_front(cx: &mut TestAppContext, scene: &Scene) -> u64 {
    cx.read(|cx| {
        let ws = scene.view.read(cx);
        ws.tabs[ws.active].id
    })
}

#[gpui_kit::test]
fn closing_the_other_tabs_asks_with_one_card_that_names_what_runs_in_them(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[SECOND], &[SECOND + 1], &[SECOND + 2], &[SECOND + 3]]);
    set(cx, &scene, SECOND + 1, AgentState::Working, false);
    set(cx, &scene, SECOND + 2, AgentState::Waiting, false);
    close_but(cx, &scene, 0, false);
    assert_eq!(tabs(cx, &scene), 4, "nothing is closed by the first press");
    assert!(is_open(cx, &scene), "the card is up, as for the cross of one tab");
    assert_eq!(named(cx, &scene), vec![(SECOND + 2, Stand::Waiting), (SECOND + 1, Stand::Working)], "what waits for the person is named first, then what works");
    let kept = id_of(cx, &scene, 0);
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask.target()), Some(Target::Others { keep: kept, after_only: false }));
    assert_eq!(cx.read(|cx| scene.view.read(cx).close_ask_dims()), None, "no tab stands back: the one that is kept is the tab the card hangs from");
    for pane in [SECOND, SECOND + 1, SECOND + 2, SECOND + 3] {
        assert_eq!(note(cx, &scene, pane), None, "no line says it as well");
    }
}

#[gpui_kit::test]
fn cancel_closes_none_and_stop_and_close_closes_all_but_the_kept_tab(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[SECOND + 10], &[SECOND + 11], &[SECOND + 12]]);
    set(cx, &scene, SECOND + 11, AgentState::Working, false);
    set(cx, &scene, SECOND + 12, AgentState::Working, false);
    let kept = id_of(cx, &scene, 1);
    close_but(cx, &scene, 1, false);
    assert!(is_open(cx, &scene));
    assert_eq!(named(cx, &scene), vec![(SECOND + 12, Stand::Working)], "what runs in the tab that is kept is not asked about");
    answer(cx, &scene, Answer::Cancel);
    assert_eq!((tabs(cx, &scene), is_open(cx, &scene)), (3, false), "Cancel leaves every tab where it was");
    close_but(cx, &scene, 1, false);
    answer(cx, &scene, Answer::Stop);
    assert_eq!((tabs(cx, &scene), is_open(cx, &scene)), (1, false), "the answer closes the others and takes the card away");
    assert_eq!(in_front(cx, &scene), kept, "the tab that was kept is the one in front");
}

#[gpui_kit::test]
fn tabs_where_nothing_runs_close_at_once_and_ask_nothing(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[SECOND + 20], &[SECOND + 21], &[SECOND + 22]]);
    close_but(cx, &scene, 1, false);
    assert_eq!((tabs(cx, &scene), is_open(cx, &scene)), (1, false), "nothing runs: no question");
}

#[gpui_kit::test]
fn the_tabs_below_ask_by_the_same_card_and_the_second_press_is_still_the_yes(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[SECOND + 30], &[SECOND + 31], &[SECOND + 32]]);
    set(cx, &scene, SECOND + 32, AgentState::Working, false);
    close_but(cx, &scene, 0, true);
    assert!(is_open(cx, &scene), "the tabs below ask by the same card");
    assert_eq!(tabs(cx, &scene), 3);
    aged(cx, &scene);
    close_but(cx, &scene, 0, true);
    assert_eq!((tabs(cx, &scene), is_open(cx, &scene)), (1, false), "the same press again, once the question could be read, is the yes and takes the card with it");
}
