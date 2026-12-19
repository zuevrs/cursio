//! What closing the Thread of a spoken conversation does while the conversation holds a message that it has not sent (`Workspace::closing_waits_for_call`): the words that the person put together in it
//! are told to the window at each look, and the close of the Thread asks first, as the end of the window does (`quit_asks.rs`): the first press names the call and the Thread stays, the same press again,
//! after the time to read it, closes it and the call ends with it. A press that is not the answer changes nothing: the call stays with the same Thread, the same agent and the same words, unsent, and
//! nothing is sent, moved or kept. The microphone and the voice are stand-ins and nothing is sent to an agent or run.

use super::*;

/// What the field tells after a stroke or a paste that leaves `text` in it with the caret at its end.
fn edited(text: &str) -> CallPanelEvent {
    CallPanelEvent::Edited { text: text.to_string(), caret: text.len(), composing: false }
}

/// A window with a second Thread in a tab of its own (so that closing the Thread of the call leaves a window), and a conversation with `Codex` begun in `PANE`.
fn with_a_call(cx: &mut TestAppContext) -> Scene {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    s
}

/// The same, in which the person has put `words` together, and has not sent them.
fn with_a_message(cx: &mut TestAppContext, words: &str) -> Scene {
    let s = with_a_call(cx);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited(words));
    s
}

/// The close of the Thread of `pane` is pressed once, as the cross of its header does (`repeated`: it is the second click of a double click).
fn close_is_pressed(s: &Scene, cx: &mut TestAppContext, pane: PaneId, repeated: bool) {
    ask(cx, &s.o, move |shell, window, cx| shell.local().update(cx, |workspace, cx| workspace.request_close_pane_for_test(pane, repeated, window, cx)));
}

/// Whether the Thread of `pane` is still in the window.
fn is_open(s: &Scene, cx: &mut TestAppContext, pane: PaneId) -> bool {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).terminal_of(pane).is_some())
}

/// Every note that a pane of the window says: what stands asked.
fn asked(s: &Scene, cx: &mut TestAppContext) -> Vec<String> {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(s: &Scene, cx: &mut TestAppContext, by: Duration) {
    s.o.shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, _| workspace.age_quit_confirm_for_test(by)));
}

/// What the window that holds the Thread was told that the conversation holds and has not sent: where its Thread is, the agent and the words.
fn told(s: &Scene, cx: &mut TestAppContext) -> Option<(Option<PaneId>, String, String)> {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).unsent_for_test())
}

/// The words that the conversation holds and has not sent, as the conversation itself has them.
fn in_hand(s: &Scene, cx: &mut TestAppContext) -> Option<String> {
    s.o.shell.read_with(cx, |shell, _| shell.talk.turns.as_ref().and_then(Turns::unsent))
}

/// How the conversation names its agent, which is how the question names the call.
fn agent_of(s: &Scene, cx: &mut TestAppContext) -> String {
    s.o.shell.read_with(cx, |shell, _| shell.talk.seat.as_ref().map(|seat| seat.agent.clone())).expect("a conversation is going")
}

#[gpui_kit::test]
fn the_window_is_told_what_the_conversation_holds_at_each_look_and_when_it_holds_nothing(cx: &mut TestAppContext) {
    let s = with_a_call(cx);
    assert_eq!(told(&s, cx), None, "a conversation that holds no message tells the window of none");
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("fix the parser"));
    let agent = agent_of(&s, cx);
    assert_eq!(told(&s, cx), Some((Some(PANE), agent.clone(), "fix the parser".to_string())), "what the person put together, with the Thread and the agent it was said to");
    s.press(cx, 700, edited("fix the parser and the lexer"));
    assert_eq!(told(&s, cx), Some((Some(PANE), agent, "fix the parser and the lexer".to_string())), "and it is told again as it changes");
    s.press(cx, 800, edited("  \n  "));
    assert_eq!(told(&s, cx), None, "a field that holds nothing but blanks is no message");
}

#[gpui_kit::test]
fn closing_the_thread_of_a_call_that_holds_a_message_asks_first_and_the_call_stays_as_it_was(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    s.writes(cx, PANE, "a thought that is not finished");
    let draft = s.draft_in(cx, PANE);
    close_is_pressed(&s, cx, PANE, false);
    let (said, agent) = (asked(&s, cx), agent_of(&s, cx));
    assert!(said.len() == 1 && said[0].contains(&agent), "the first press asks, and says whose call it is: {said:?}");
    assert!(is_open(&s, cx, PANE), "the Thread is not closed");
    assert_eq!(s.seat_is(cx), Some(PANE), "the call goes on with the Thread that it began with");
    assert_eq!(agent_of(&s, cx), agent, "and with the same agent");
    assert_eq!(s.phase(cx), Phase::Editing, "the message is in the person's hands still");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "exactly the words that were there");
    assert_eq!(told(&s, cx), Some((Some(PANE), agent, "fix the parser".to_string())), "and the window still has them for the same Thread");
    assert!(spoken().is_empty(), "nothing was sent");
    assert_eq!(s.held_over(cx, PANE), None, "and nothing was moved over the field of the Thread: the words are the call's still");
    assert_eq!(s.draft_in(cx, PANE), draft, "what the person had written in the Thread is as it was");
}

#[gpui_kit::test]
fn the_same_press_after_the_time_to_read_it_closes_the_thread_and_the_call_ends_with_it_sending_nothing(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    let agent = agent_of(&s, cx);
    close_is_pressed(&s, cx, PANE, false);
    assert!(is_open(&s, cx, PANE), "the first press asks");
    time_goes_by(&s, cx, Duration::from_secs(1));
    close_is_pressed(&s, cx, PANE, false);
    assert!(!is_open(&s, cx, PANE), "the press after the time to read it is the answer: the Thread is closed");
    assert!(asked(&s, cx).iter().all(|note| !note.contains(&agent)), "and the question is not left standing: {:?}", asked(&s, cx));
    s.at(cx, 3000);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "the call is over with its Thread: {:?}", s.phase(cx));
    assert_eq!(in_hand(&s, cx), None, "and holds nothing in hand");
    assert_eq!(told(&s, cx), None, "which the window is told");
    assert!(spoken().is_empty(), "the yes sent nothing: the words were the person's to let go of");
}

#[gpui_kit::test]
fn a_double_click_and_a_question_that_lapsed_are_no_answer_and_the_words_stay_for_the_same_thread(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    let agent = agent_of(&s, cx);
    close_is_pressed(&s, cx, PANE, false);
    time_goes_by(&s, cx, Duration::from_secs(1));
    close_is_pressed(&s, cx, PANE, true);
    assert!(is_open(&s, cx, PANE), "the second click of a double click is no answer, however long the question has stood");
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(&s, cx, Duration::from_secs(7));
    close_is_pressed(&s, cx, PANE, false);
    assert!(is_open(&s, cx, PANE), "a question that was left is asked again");
    assert_eq!(asked(&s, cx).len(), 1, "one question stands: {:?}", asked(&s, cx));
    assert_eq!(s.seat_is(cx), Some(PANE), "the call is still with the Thread that it began with");
    assert_eq!(agent_of(&s, cx), agent, "for the same agent");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "the same words, unsent");
    assert_eq!(s.held_over(cx, PANE), None, "none of them moved");
    assert!(spoken().is_empty(), "none of them sent");
}

#[gpui_kit::test]
fn words_that_changed_after_the_question_are_asked_about_anew_before_the_thread_closes(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    close_is_pressed(&s, cx, PANE, false);
    time_goes_by(&s, cx, Duration::from_secs(1));
    // The person goes on writing before they press again: the yes would be for words that nobody read.
    s.press(cx, 700, edited("fix the parser and the lexer"));
    close_is_pressed(&s, cx, PANE, false);
    assert!(is_open(&s, cx, PANE), "it asks about the words that are there now");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser and the lexer"), "and nothing of what was written is lost");
    time_goes_by(&s, cx, Duration::from_secs(1));
    close_is_pressed(&s, cx, PANE, false);
    assert!(!is_open(&s, cx, PANE), "the press after the time to read the new question is its answer");
}

#[gpui_kit::test]
fn closing_another_thread_is_never_asked_about_the_call_and_the_call_is_as_it_was(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    let agent = agent_of(&s, cx);
    close_is_pressed(&s, cx, OTHER, false);
    assert!(asked(&s, cx).iter().all(|note| !note.contains(&agent)), "the call was not asked about: {:?}", asked(&s, cx));
    assert_eq!(s.seat_is(cx), Some(PANE), "the call is as it was");
    assert!(is_open(&s, cx, PANE), "its Thread is where it was");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "with the words that it held");
}

#[gpui_kit::test]
fn a_call_that_holds_no_message_asks_nothing_about_its_thread(cx: &mut TestAppContext) {
    let s = with_a_call(cx);
    close_is_pressed(&s, cx, PANE, false);
    assert!(!is_open(&s, cx, PANE), "there is nothing to lose, and the Thread closes at once");
    assert!(spoken().is_empty(), "and nothing was sent");
}

#[gpui_kit::test]
fn a_call_that_ended_by_hand_leaves_its_words_to_the_thread_and_the_window_is_told_it_holds_nothing(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    close_is_pressed(&s, cx, PANE, false);
    assert!(is_open(&s, cx, PANE), "the close asks");
    // The person does not answer it: they end the call with its own button, and the words go where every message of a call that ends goes.
    s.press(cx, 5000, CallPanelEvent::End);
    assert_eq!(told(&s, cx), None, "the window is told that the call holds nothing: what it asked about is the Thread's now");
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some("fix the parser"), "the words are kept over the field of the Thread they were said to, once and as they were");
    assert!(spoken().is_empty(), "nothing was sent");
}
