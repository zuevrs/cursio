//! What the end of the window does while a spoken conversation holds a message that it has not sent (`Shell::call_message_waits`): the message that the person put together in it, and the words
//! that the Thread refused and that wait for them. Quit, Quit and End All Panes and the close of the window ask first, as they do for text that was changed and not saved: the first press names the
//! call and the end waits, the same press again, after the time to read it, goes on. A press that is not the answer changes nothing: the words stay in the conversation with the same Thread, unsent,
//! and nothing is sent, moved or kept. The microphone and the voice are stand-ins and nothing is sent to an agent or run.

use super::*;

/// What the field tells after a stroke or a paste that leaves `text` in it with the caret at its end.
fn edited(text: &str) -> CallPanelEvent {
    CallPanelEvent::Edited { text: text.to_string(), caret: text.len(), composing: false }
}

/// A conversation with `Codex` in which the person has put `words` together, and has not sent them.
fn with_a_message(cx: &mut TestAppContext, words: &str) -> Scene {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited(words));
    s
}

/// The window is told to close, as its red button does: whether it closes.
fn closes(s: &Scene, cx: &mut TestAppContext) -> bool {
    s.o.handle.update(cx, |_, window, cx| s.o.shell.update(cx, |shell, cx| shell.closing(window, cx))).expect("the window is open")
}

/// Quit is pressed once.
fn quit_is_pressed(s: &Scene, cx: &mut TestAppContext) {
    s.o.handle.update(cx, |_, window, cx| s.o.shell.update(cx, |shell, cx| shell.quit(window, cx))).expect("the window is open");
}

/// Quit and End All Panes is pressed once, as its own key does.
fn quit_and_end_is_pressed(s: &Scene, cx: &mut TestAppContext) {
    s.o.handle.update(cx, |_, window, cx| s.o.shell.update(cx, |shell, cx| shell.quit_and_end(EndAsked::ByCommand, window, cx))).expect("the window is open");
}

/// What `Quit and End All Panes` asks one after the other (`Shell::quit_and_end`) without the end that follows the last of them: whether it waits.
fn the_end_asks(s: &Scene, cx: &mut TestAppContext) -> bool {
    s.o.shell.update(cx, |shell, cx| shell.call_message_waits(cx) || shell.asks_before_ending(EndAsked::ByCommand, cx))
}

/// Every note that a pane of the window says: what stands asked.
fn asked(s: &Scene, cx: &mut TestAppContext) -> Vec<String> {
    s.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

/// The time to read what was asked goes by (and a longer one lets it lapse).
fn time_goes_by(s: &Scene, cx: &mut TestAppContext, by: Duration) {
    s.o.shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, _| workspace.age_quit_confirm_for_test(by)));
}

/// The yes that the person said to the question was said `by` earlier than it was: the window keeps it with its questions (`Workspace::words_yes`), and they age together.
fn the_yes_is_older(s: &Scene, cx: &mut TestAppContext, by: Duration) {
    time_goes_by(s, cx, by);
}

/// The words that the conversation holds and has not sent, as the window would ask about them.
fn in_hand(s: &Scene, cx: &mut TestAppContext) -> Option<String> {
    s.o.shell.read_with(cx, |shell, _| shell.talk.turns.as_ref().and_then(Turns::unsent))
}

/// How the conversation names its agent, which is how the question names the call.
fn agent_of(s: &Scene, cx: &mut TestAppContext) -> String {
    s.o.shell.read_with(cx, |shell, _| shell.talk.seat.as_ref().map(|seat| seat.agent.clone())).expect("a conversation is going")
}

/// A Thread that works, in a pane of the window's own: what the question of `Quit and End All Panes` counts.
fn a_session_works(s: &Scene, cx: &mut TestAppContext) {
    ask(cx, &s.o, |shell, window, cx| {
        let hello = Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None };
        let events = [Event::Reset, hello, Event::Started];
        shell.local().update(cx, |workspace, cx| workspace.thread_for_test(91, &events, window, cx));
    });
}

#[gpui_kit::test]
fn quit_asks_before_it_lets_go_of_a_message_that_was_not_sent_and_the_call_stays_as_it_was(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    quit_is_pressed(&s, cx);
    let (said, agent) = (asked(&s, cx), agent_of(&s, cx));
    assert!(said.len() == 1 && said[0].contains(&agent), "the first press asks, and says whose call it is: {said:?}");
    assert_eq!(s.seat_is(cx), Some(PANE), "the call goes on with its Thread: nothing was let go of");
    assert_eq!(s.phase(cx), Phase::Editing, "and the message is in the person's hands still");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "exactly the words that were there");
    assert!(spoken().is_empty(), "nothing was sent");
    assert_eq!(s.held_over(cx, PANE), None, "and nothing was moved over the field of the Thread: the words are the call's still");
}

#[gpui_kit::test]
fn quit_and_end_all_panes_asks_the_same_question_and_so_does_a_second_quit_before_the_answer(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    quit_and_end_is_pressed(&s, cx);
    let (said, agent) = (asked(&s, cx), agent_of(&s, cx));
    assert!(said.len() == 1 && said[0].contains(&agent), "Quit and End All Panes asks as Quit does: {said:?}");
    assert_eq!(s.seat_is(cx), Some(PANE), "and the end waits");
    // Quit a moment after it is a second press of the same gesture and no answer: it asks about the same words, and one question stands.
    quit_is_pressed(&s, cx);
    assert_eq!(asked(&s, cx).len(), 1, "one question stands: {:?}", asked(&s, cx));
    assert_eq!(s.seat_is(cx), Some(PANE), "the end still waits");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"));
    assert!(spoken().is_empty());
}

#[gpui_kit::test]
fn a_press_that_is_not_the_answer_asks_again_and_the_words_stay_exactly_as_they_were(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    assert!(!closes(&s, cx), "the first press asks, and the window stays");
    assert!(!closes(&s, cx), "a double press is no answer");
    // The question was left, and it lapsed: the press after that is a question again and never a yes.
    time_goes_by(&s, cx, Duration::from_secs(7));
    assert!(!closes(&s, cx), "a question that was left is asked again");
    assert_eq!(asked(&s, cx).len(), 1, "one question stands: {:?}", asked(&s, cx));
    assert_eq!(s.seat_is(cx), Some(PANE), "the call is still with the Thread that it began with");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "the same words, unsent");
    assert_eq!(s.held_over(cx, PANE), None, "none of them moved");
    assert!(spoken().is_empty(), "none of them sent");
}

#[gpui_kit::test]
fn the_same_press_after_the_time_to_read_it_closes_the_window_and_leaves_no_question_standing(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    assert!(!closes(&s, cx), "the first press asks");
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(closes(&s, cx), "the press after the time to read it is the answer: the window closes");
    assert!(asked(&s, cx).is_empty(), "and the question is not left standing: {:?}", asked(&s, cx));
    assert!(spoken().is_empty(), "the yes sent nothing: the words were the person's to let go of");
}

#[gpui_kit::test]
fn words_that_changed_after_the_question_are_asked_about_anew(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    assert!(!closes(&s, cx), "the first press asks");
    time_goes_by(&s, cx, Duration::from_secs(1));
    // The person goes on writing before they press again: the yes would be for words that nobody read.
    s.press(cx, 700, edited("fix the parser and the lexer"));
    assert!(!closes(&s, cx), "it asks about the words that are there now");
    assert_eq!(asked(&s, cx).len(), 1, "one question stands: {:?}", asked(&s, cx));
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser and the lexer"), "and nothing of what was written is lost");
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(closes(&s, cx), "the press after the time to read the new question is its answer");
}

#[gpui_kit::test]
fn a_yes_is_for_the_words_it_was_said_to_and_lapses_with_the_question(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    assert!(!closes(&s, cx));
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(closes(&s, cx), "the yes");
    // The yes stands while a question does: the same press that comes next goes on without asking about the same words again.
    assert!(closes(&s, cx), "a yes that was just said is not asked for twice in one end");
    // Other words are not covered by it.
    s.press(cx, 700, edited("fix the parser and the lexer"));
    assert!(!closes(&s, cx), "the yes was said to other words");
    // And a yes that is older than a question is kept is no yes at all.
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(closes(&s, cx), "the yes to the new words");
    the_yes_is_older(&s, cx, Duration::from_secs(7));
    assert!(!closes(&s, cx), "a yes that was said long ago is asked for again");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser and the lexer"), "and the words were never let go of by the questions");
}

#[gpui_kit::test]
fn a_yes_to_the_message_is_not_asked_for_again_by_the_next_question_of_the_same_end(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    a_session_works(&s, cx);
    assert!(the_end_asks(&s, cx), "the message is asked about first");
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(the_end_asks(&s, cx), "its yes is taken, and the sessions that the end stops are asked about next: the end still waits");
    assert_eq!(asked(&s, cx).len(), 1, "one question stands at a time: {:?}", asked(&s, cx));
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(!the_end_asks(&s, cx), "the press that answers that one is the last: the message is not asked about again, for the person said yes to it");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "and the questions let go of nothing themselves");
}

#[gpui_kit::test]
fn words_that_the_thread_refused_are_asked_about_too(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::NotSent);
    s.at(cx, 2700);
    assert!(!closes(&s, cx), "words that never left wait for the person, so the end of the window asks about them");
    assert_eq!(in_hand(&s, cx).as_deref(), Some(WORDS), "they are the words that were said");
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(closes(&s, cx), "and the press that answers goes on");
    assert_eq!(spoken(), vec![WORDS.to_string()], "nothing was sent but what was handed over before: the end sends nothing more");
}

#[gpui_kit::test]
fn words_that_may_have_gone_are_not_asked_about_and_are_never_offered_again(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Unsure);
    s.at(cx, 2700);
    assert!(s.snapshot(cx).kept.is_some_and(|kept| kept.text == WORDS), "the call keeps them, as it says they may have gone");
    assert_eq!(in_hand(&s, cx), None, "they are not among what the end would let go of: the Thread's own book has them");
    assert!(closes(&s, cx), "so nothing is asked");
    assert!(asked(&s, cx).is_empty(), "no question stands: {:?}", asked(&s, cx));
    assert_eq!(s.held_over(cx, PANE), None, "and they are not put in front of the person a second time");
    assert_eq!(spoken(), vec![WORDS.to_string()], "nothing was sent again");
}

#[gpui_kit::test]
fn nothing_is_asked_where_nothing_is_lost(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    assert!(closes(&s, cx), "a window with no conversation closes at once");
    s.begin(cx, false);
    assert!(closes(&s, cx), "a conversation that holds no message asks nothing");
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("  \n\n  "));
    assert!(closes(&s, cx), "a field that holds nothing but blanks is no message");
    assert!(asked(&s, cx).is_empty(), "no question stands: {:?}", asked(&s, cx));
}

#[gpui_kit::test]
fn a_message_that_went_is_the_threads_and_is_not_asked_about(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    assert!(closes(&s, cx), "the Thread took the words: nothing is in hand, and nothing is asked");
    assert!(asked(&s, cx).is_empty(), "no question stands: {:?}", asked(&s, cx));
}

#[gpui_kit::test]
fn a_call_whose_thread_was_closed_holds_nothing_in_hand_to_ask_about(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::NotSent);
    s.at(cx, 2700);
    assert_eq!(in_hand(&s, cx).as_deref(), Some(WORDS), "the refused words wait while the Thread is there");
    ask(cx, &s.o, |shell, window, cx| shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx)));
    s.at(cx, 3000);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    assert_eq!(in_hand(&s, cx), None, "a conversation that is over holds nothing in hand: its Thread is gone");
    assert!(closes(&s, cx), "so the end of the window asks nothing about it");
    assert!(asked(&s, cx).is_empty(), "no question stands: {:?}", asked(&s, cx));
}

#[gpui_kit::test]
fn a_window_that_is_only_put_away_asks_nothing_and_lets_go_of_nothing(cx: &mut TestAppContext) {
    let s = with_a_message(cx, "fix the parser");
    s.o.shell.update(cx, |shell, _| shell.resident = true);
    assert!(!closes(&s, cx), "a window that is always at hand is only put away: it does not close");
    assert!(asked(&s, cx).is_empty(), "and it asks nothing: {:?}", asked(&s, cx));
    assert_eq!(s.seat_is(cx), Some(PANE), "the call is as it was");
    assert_eq!(in_hand(&s, cx).as_deref(), Some("fix the parser"), "with the words that it held");
}

#[gpui_kit::test]
fn a_question_that_was_not_answered_leaves_the_words_for_the_same_thread_when_the_call_ends_by_hand(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.thread(cx, OTHER);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("fix the parser"));
    assert!(!closes(&s, cx), "the end asks");
    assert_eq!(s.seat_is(cx), Some(PANE), "the call is with the Thread that it began with");
    // The person does not answer it: they end the call with its own button, and the words go where every message of a call that ends goes.
    s.press(cx, 5000, CallPanelEvent::End);
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some("fix the parser"), "the words are kept over the field of the Thread they were said to, once and as they were");
    assert_eq!(s.held_over(cx, OTHER), None, "and over no other");
    assert!(spoken().is_empty(), "nothing was sent");
    // Mended to the new fact: words kept over a field live in the window's memory alone, so what the end of the window asks about now is the Thread that keeps them (`Workspace::kept_words_in`),
    // once, and the press after the time to read it goes on. It used to ask nothing more, as it did not look there.
    assert!(!closes(&s, cx), "the call is over and its words are the Thread's, kept over its field: the end asks about those");
    time_goes_by(&s, cx, Duration::from_secs(1));
    assert!(closes(&s, cx), "and the press that answers goes on");
    assert!(spoken().is_empty(), "the yes sent nothing: the words were the person's to let go of");
}
