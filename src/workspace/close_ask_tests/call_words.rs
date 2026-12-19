//! The words of a spoken conversation that it has not sent are asked about before the Thread that they were said to is closed (`Workspace::closing_waits_for_call`), by every way of closing it: the cross
//! of its pane, the cross of its tab, `Close other tabs`, `Close other panes` and the tabs that were chosen. The first press names the call and closes nothing, the same press again, after the time to read
//! it, closes. A press that is a double click, comes after the question lapsed or finds other words is no answer, and nothing the window was told that the call holds is changed by any of them. The window
//! is told what the call holds as the shell tells it at each look (`voice_hold_unsent`: `shell/call/tests/close_asks.rs` is the test of that); here it is told directly, over stand-in panes.

use super::*;

/// Numbers that no other test of the card gives a pane.
const CALL: PaneId = FIRST + 80;

/// The conversation holds `words` with the Thread of `pane` (or in another window, with no pane here), or holds nothing.
fn hold(cx: &mut TestAppContext, scene: &Scene, pane: Option<PaneId>, words: Option<&str>) {
    cx.update(|cx| scene.view.update(cx, |ws, _| ws.voice_hold_unsent(pane, "Codex", words)));
}

/// What the window was told that the conversation holds.
fn held(cx: &mut TestAppContext, scene: &Scene) -> Option<(Option<PaneId>, String, String)> {
    cx.read(|cx| scene.view.read(cx).unsent_for_test())
}

/// The cross of the pane is pressed (`repeated`: it is the second click of a double click).
fn press_pane(cx: &mut TestAppContext, scene: &Scene, pane: PaneId, repeated: bool) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.request_close_pane(pane, repeated, window, cx))).expect("the window is open");
    settle(cx, scene);
}

/// `Close other tabs` of the tab at `keep_ix`.
fn press_others_of_tab(cx: &mut TestAppContext, scene: &Scene, keep_ix: usize) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let keep = ws.tabs[keep_ix].id;
            ws.close_tabs_but(keep, false, window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, scene);
}

/// `Close other panes` of the pane `keep`.
fn press_others_of_pane(cx: &mut TestAppContext, scene: &Scene, keep: PaneId) {
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.close_other_panes(keep, window, cx))).expect("the window is open");
    settle(cx, scene);
}

/// The tabs at `a` and `b` are chosen together and their close is pressed.
fn press_chosen(cx: &mut TestAppContext, scene: &Scene, a: usize, b: usize) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.view.update(cx, |ws, cx| {
            let (front, other) = (ws.tabs[a].id, ws.tabs[b].id);
            ws.chosen.toggle(other, front);
            ws.request_close_chosen(false, window, cx);
        })
    })
    .expect("the window is open");
    settle(cx, scene);
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(cx: &mut TestAppContext, scene: &Scene, by: Duration) {
    cx.update(|cx| scene.view.update(cx, |ws, _| ws.age_quit_confirm_for_test(by)));
}

/// Every note that a pane of the window says: what stands asked.
fn asked(cx: &mut TestAppContext, scene: &Scene) -> Vec<String> {
    cx.read(|cx| scene.view.read(cx).notes_for_test())
}

fn holds_pane(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) -> bool {
    cx.read(|cx| scene.view.read(cx).panes.contains_key(&pane))
}

/// The question names the call, and no other question stands with it.
fn call_is_asked(cx: &mut TestAppContext, scene: &Scene) -> bool {
    let said = asked(cx, scene);
    said.len() == 1 && said[0].contains("Codex")
}

#[gpui_kit::test]
fn closing_the_pane_of_a_call_that_holds_words_asks_first_and_the_press_after_the_reading_closes_it(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL], &[CALL + 1]]);
    hold(cx, &scene, Some(CALL), Some("fix the parser"));
    press_pane(cx, &scene, CALL, false);
    assert_eq!(tabs(cx, &scene), 2, "nothing is closed by the first press");
    assert!(call_is_asked(cx, &scene), "it names the call: {:?}", asked(cx, &scene));
    assert_eq!(held(cx, &scene), Some((Some(CALL), "Codex".to_string(), "fix the parser".to_string())), "and the window still has the words for the same Thread");
    time_goes_by(cx, &scene, Duration::from_secs(1));
    press_pane(cx, &scene, CALL, false);
    assert_eq!(tabs(cx, &scene), 1, "the press after the time to read it is the answer: the Thread is closed");
    assert!(asked(cx, &scene).is_empty(), "and the question is not left standing: {:?}", asked(cx, &scene));
}

#[gpui_kit::test]
fn a_double_click_and_a_question_that_lapsed_are_no_answer_and_leave_the_words_where_they_were(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL], &[CALL + 1]]);
    hold(cx, &scene, Some(CALL), Some("fix the parser"));
    let before = held(cx, &scene);
    press_pane(cx, &scene, CALL, false);
    time_goes_by(cx, &scene, Duration::from_secs(1));
    press_pane(cx, &scene, CALL, true);
    assert_eq!(tabs(cx, &scene), 2, "the second click of a double click is no answer, however long the question has stood");
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(cx, &scene, Duration::from_secs(7));
    press_pane(cx, &scene, CALL, false);
    assert_eq!(tabs(cx, &scene), 2, "a question that was left is asked again");
    assert!(call_is_asked(cx, &scene), "{:?}", asked(cx, &scene));
    assert_eq!(held(cx, &scene), before, "the same words, for the same Thread and the same agent");
}

#[gpui_kit::test]
fn words_that_changed_after_the_question_are_asked_about_anew(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL], &[CALL + 1]]);
    hold(cx, &scene, Some(CALL), Some("fix the parser"));
    press_pane(cx, &scene, CALL, false);
    time_goes_by(cx, &scene, Duration::from_secs(1));
    // The person goes on writing before they press again: the yes would be for words that nobody read.
    hold(cx, &scene, Some(CALL), Some("fix the parser and the lexer"));
    press_pane(cx, &scene, CALL, false);
    assert_eq!(tabs(cx, &scene), 2, "it asks about the words that are there now");
    assert_eq!(held(cx, &scene).map(|(_, _, words)| words).as_deref(), Some("fix the parser and the lexer"));
    time_goes_by(cx, &scene, Duration::from_secs(1));
    press_pane(cx, &scene, CALL, false);
    assert_eq!(tabs(cx, &scene), 1, "the press after the time to read the new question is its answer");
}

#[gpui_kit::test]
fn nothing_is_asked_where_nothing_is_lost(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL], &[CALL + 1], &[CALL + 2], &[CALL + 3]]);
    hold(cx, &scene, Some(CALL), Some("fix the parser"));
    press_pane(cx, &scene, CALL + 1, false);
    assert_eq!(tabs(cx, &scene), 3, "a pane that the call is not held with closes at once, whatever the call holds");
    assert!(asked(cx, &scene).is_empty(), "{:?}", asked(cx, &scene));
    hold(cx, &scene, Some(CALL), None);
    press_pane(cx, &scene, CALL, false);
    assert_eq!(tabs(cx, &scene), 2, "a call that holds nothing asks nothing about its Thread");
    // A call in a window of another computer or of an agent has no pane here: the numbers of panes are not this window's.
    hold(cx, &scene, None, Some("fix the parser"));
    press_pane(cx, &scene, CALL + 2, false);
    assert_eq!(tabs(cx, &scene), 1, "and a pane that has the number that its Thread has there is closed at once");
    assert!(asked(cx, &scene).is_empty(), "{:?}", asked(cx, &scene));
}

#[gpui_kit::test]
fn the_cross_of_the_tab_asks_the_same_question_and_the_other_tabs_close_at_once(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL], &[CALL + 1], &[CALL + 2]]);
    hold(cx, &scene, Some(CALL), Some("fix the parser"));
    close_tab(cx, &scene, 1, false);
    assert_eq!(tabs(cx, &scene), 2, "a tab that the call is not held with is not asked about: it closes at once");
    close_tab(cx, &scene, 0, false);
    assert_eq!(tabs(cx, &scene), 2, "the tab of the Thread is asked about");
    assert!(call_is_asked(cx, &scene), "{:?}", asked(cx, &scene));
    time_goes_by(cx, &scene, Duration::from_secs(1));
    close_tab(cx, &scene, 0, true);
    assert_eq!(tabs(cx, &scene), 2, "a double click is no answer");
    time_goes_by(cx, &scene, Duration::from_secs(1));
    close_tab(cx, &scene, 0, false);
    assert_eq!(tabs(cx, &scene), 1, "the press after the time to read the question closes the tab of the Thread");
}

#[gpui_kit::test]
fn closing_the_other_tabs_asks_when_the_call_is_among_them(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL + 10], &[CALL + 11], &[CALL + 12]]);
    hold(cx, &scene, Some(CALL + 11), Some("fix the parser"));
    press_others_of_tab(cx, &scene, 0);
    assert_eq!(tabs(cx, &scene), 3, "the tab of the Thread would close, so nothing is closed by the first press");
    assert!(call_is_asked(cx, &scene), "{:?}", asked(cx, &scene));
    time_goes_by(cx, &scene, Duration::from_secs(1));
    press_others_of_tab(cx, &scene, 0);
    assert_eq!(tabs(cx, &scene), 1, "the press after the time to read it closes the others");
}

#[gpui_kit::test]
fn closing_the_other_tabs_asks_nothing_when_the_tab_of_the_call_is_the_one_that_stays(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL + 20], &[CALL + 21], &[CALL + 22]]);
    hold(cx, &scene, Some(CALL + 21), Some("fix the parser"));
    press_others_of_tab(cx, &scene, 1);
    assert_eq!(tabs(cx, &scene), 1, "the Thread of the call stays, so nothing of it is lost");
    assert!(asked(cx, &scene).is_empty(), "{:?}", asked(cx, &scene));
    assert!(holds_pane(cx, &scene, CALL + 21));
}

#[gpui_kit::test]
fn closing_the_other_panes_asks_when_the_call_is_among_them(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL + 30, CALL + 31, CALL + 32]]);
    hold(cx, &scene, Some(CALL + 31), Some("fix the parser"));
    press_others_of_pane(cx, &scene, CALL + 30);
    assert!(holds_pane(cx, &scene, CALL + 31) && holds_pane(cx, &scene, CALL + 32), "the pane of the Thread would close, so nothing is closed by the first press");
    assert!(call_is_asked(cx, &scene), "{:?}", asked(cx, &scene));
    time_goes_by(cx, &scene, Duration::from_secs(1));
    press_others_of_pane(cx, &scene, CALL + 30);
    assert!(holds_pane(cx, &scene, CALL + 30), "the pane that stays is never asked about");
    assert!(!holds_pane(cx, &scene, CALL + 31) && !holds_pane(cx, &scene, CALL + 32), "the press after the time to read the question closes the others");
}

#[gpui_kit::test]
fn closing_the_other_panes_asks_nothing_when_the_thread_of_the_call_is_the_one_that_stays(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL + 35, CALL + 36]]);
    hold(cx, &scene, Some(CALL + 36), Some("fix the parser"));
    press_others_of_pane(cx, &scene, CALL + 36);
    assert!(holds_pane(cx, &scene, CALL + 36), "the Thread of the call stays, so nothing of it is lost");
    assert!(!holds_pane(cx, &scene, CALL + 35), "and the other is closed at once");
    assert!(asked(cx, &scene).is_empty(), "{:?}", asked(cx, &scene));
}

#[gpui_kit::test]
fn the_tabs_that_were_chosen_are_asked_about_once_when_the_call_is_among_them(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL + 40], &[CALL + 41], &[CALL + 42]]);
    hold(cx, &scene, Some(CALL + 41), Some("fix the parser"));
    press_chosen(cx, &scene, 0, 1);
    assert_eq!(tabs(cx, &scene), 3, "nothing is closed by the first press");
    assert!(call_is_asked(cx, &scene), "{:?}", asked(cx, &scene));
    time_goes_by(cx, &scene, Duration::from_secs(1));
    cx.update_window(scene.handle, |_, window, cx| scene.view.update(cx, |ws, cx| ws.request_close_chosen(false, window, cx))).expect("the window is open");
    settle(cx, &scene);
    assert_eq!(tabs(cx, &scene), 1, "the press after the time to read it closes the chosen tabs");
}

/// The yes that was said to the words stands while the question that closing asks next is answered, so that the two do not ask one another again for ever: a busy agent in the same tab asks with the card,
/// after the words, and the press that answers the card closes the tab.
#[gpui_kit::test]
fn the_yes_to_the_words_is_not_asked_for_again_by_the_card_that_closing_asks_next(cx: &mut TestAppContext) {
    let scene = open(cx, &[&[CALL + 50], &[CALL + 51]]);
    set(cx, &scene, CALL + 50, AgentState::Working, false);
    hold(cx, &scene, Some(CALL + 50), Some("fix the parser"));
    close_tab(cx, &scene, 0, false);
    assert!(call_is_asked(cx, &scene), "the words are asked about first: {:?}", asked(cx, &scene));
    assert!(!is_open(cx, &scene), "and the card of what runs waits for its turn");
    time_goes_by(cx, &scene, Duration::from_secs(1));
    close_tab(cx, &scene, 0, false);
    assert_eq!(tabs(cx, &scene), 2, "the yes to the words closes nothing yet");
    assert!(is_open(cx, &scene), "the card of the agent that works is next");
    time_goes_by(cx, &scene, Duration::from_secs(1));
    close_tab(cx, &scene, 0, false);
    assert_eq!(tabs(cx, &scene), 1, "the press that answers the card closes the tab: the words are not asked about again");
    assert!(!is_open(cx, &scene), "and the card is gone");
}
