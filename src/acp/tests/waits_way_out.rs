//! The waits of a Thread that have a clock and a way out (`engine/waits.rs`): an agent at work that goes silent, dies, answers garbage or stops in the middle of a word, and a Stop that
//! the agent does not answer. The stand-ins are the `Talk` of every test here: no program is run and nothing waits, the clock is `Talk::later`. The guard is the program's of a pane that a window shows
//! (`Engine::watches_waits`), so each Thread of these asks for it, and one test says what a Thread does that nobody asked. No test pins a time of the window, only what the engine tells and when.

use super::asleep::{claude, comes_back};
use super::*;

/// A Thread with a turn at work, whose engine watches its waits.
fn at_work() -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.heard();
    talk
}

/// A Thread of Claude Code that can be brought back from its session, with a turn at work and the guard on.
fn claude_at_work() -> Talk {
    let mut talk = Talk::new(claude());
    talk.engine.watches_waits();
    up_with(&mut talk, comes_back());
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.says(chat::Input::Say { text: "start the server".into(), files: Vec::new() });
    talk.update(said("on it"));
    talk.heard();
    talk
}

/// The clock goes on by `secs` and the program ticks the engine, as it does for as long as a turn is at work.
fn tick_by(talk: &mut Talk, secs: u64) {
    talk.later(Duration::from_secs(secs));
    talk.ev(Ev::Tick);
}

/// What a window was told of the silence in `told`, in order: the seconds where it was said, none where it was taken back.
fn silences_in(told: &[chat::Event]) -> Vec<Option<u64>> {
    told.iter().filter_map(|event| if let chat::Event::Silent { secs } = event { Some(*secs) } else { None }).collect()
}

/// The same for what was told since the window last looked.
fn silences(talk: &mut Talk) -> Vec<Option<u64>> {
    silences_in(&talk.heard())
}

fn stopped_footers(told: &[chat::Event]) -> usize {
    dones(told).iter().filter(|(how, _)| matches!(how, chat::How::Stopped)).count()
}

#[test]
fn an_agent_at_work_that_says_nothing_for_two_minutes_is_told_once_and_a_word_of_the_agent_takes_it_back() {
    let mut talk = at_work();
    tick_by(&mut talk, 110);
    assert!(silences(&mut talk).is_empty(), "a think of under two minutes is nothing to say");
    tick_by(&mut talk, 15);
    let told = silences(&mut talk);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].is_some_and(|secs| (120..140).contains(&secs)), "{told:?}");
    tick_by(&mut talk, 40);
    assert!(silences(&mut talk).is_empty(), "it is said once");
    // The agent says a word: the notice goes, and the count begins again from the word.
    talk.update(said("So"));
    assert_eq!(silences(&mut talk), [None]);
    tick_by(&mut talk, 110);
    assert!(silences(&mut talk).is_empty());
    tick_by(&mut talk, 15);
    assert_eq!(silences(&mut talk).len(), 1);
}

#[test]
fn lines_that_make_no_sense_are_no_sign_of_life() {
    let mut talk = at_work();
    for second in 0..140 {
        // An agent that answers garbage, on its output and on its error output, again and again.
        talk.ev(Ev::Noise(format!("{{\"jsonrpc\": \"2.0\", \"method\": {second}")));
        talk.ev(Ev::Log(format!("panic: not a message {second}")));
        tick_by(&mut talk, 1);
    }
    let told = silences(&mut talk);
    assert_eq!(told.len(), 1, "garbage is not a word: {told:?}");
}

#[test]
fn an_agent_that_stops_in_the_middle_of_a_word_is_silent_from_that_word() {
    let mut talk = at_work();
    tick_by(&mut talk, 100);
    talk.update(said("The answer is fo"));
    talk.heard();
    tick_by(&mut talk, 110);
    assert!(silences(&mut talk).is_empty(), "the count began at its last word and not at the turn");
    tick_by(&mut talk, 15);
    assert_eq!(silences(&mut talk).len(), 1);
}

#[test]
fn an_agent_that_dies_while_it_is_silent_ends_the_run_and_no_silence_is_said_after_it() {
    let mut talk = at_work();
    tick_by(&mut talk, 60);
    talk.ev(Ev::Gone(Some(1)));
    assert!(talk.exit.is_some(), "the end of the agent ends the run: {}", talk.plain());
    talk.heard();
    tick_by(&mut talk, 600);
    assert!(silences(&mut talk).is_empty());
}

#[test]
fn nothing_is_said_while_a_command_runs_and_the_count_begins_when_it_ends() {
    let mut talk = at_work();
    talk.update(call("c1", "cargo test", "execute", "in_progress"));
    tick_by(&mut talk, 600);
    assert!(silences(&mut talk).is_empty(), "a command that runs has its own row and its own clock");
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "c1", "status": "completed"}));
    talk.heard();
    tick_by(&mut talk, 110);
    assert!(silences(&mut talk).is_empty(), "the count began when the command ended");
    tick_by(&mut talk, 15);
    assert_eq!(silences(&mut talk).len(), 1);
}

#[test]
fn a_question_that_waits_for_the_person_is_not_the_agents_silence() {
    let mut talk = at_work();
    talk.update(call("t1", "Edit a file", "edit", "pending"));
    talk.hears(permission_request(42, "t1", &ALLOW_OR_NOT));
    assert!(!talk.asks_is_empty(), "the card of the question stands");
    tick_by(&mut talk, 900);
    assert!(silences(&mut talk).is_empty());
}

#[test]
fn keep_waiting_takes_the_notice_back_and_says_it_again_after_twice_the_time() {
    let mut talk = at_work();
    tick_by(&mut talk, 125);
    assert_eq!(silences(&mut talk).len(), 1);
    talk.says(chat::Input::KeepWaiting);
    assert_eq!(silences(&mut talk), [None]);
    tick_by(&mut talk, 230);
    assert!(silences(&mut talk).is_empty(), "twice two minutes is four");
    tick_by(&mut talk, 20);
    let told = silences(&mut talk);
    assert!(matches!(told.as_slice(), [Some(secs)] if (240..260).contains(secs)), "{told:?}");
}

#[test]
fn keep_waiting_pressed_when_nothing_was_said_changes_nothing() {
    let mut talk = at_work();
    talk.says(chat::Input::KeepWaiting);
    assert!(silences(&mut talk).is_empty());
    tick_by(&mut talk, 125);
    assert_eq!(silences(&mut talk).len(), 1, "the time is still two minutes");
}

#[test]
fn a_window_that_comes_late_is_told_of_a_silence_that_stands_and_of_none_that_does_not() {
    let mut talk = at_work();
    talk.says(chat::Input::Resend);
    assert!(silences(&mut talk).is_empty(), "nothing was said yet");
    tick_by(&mut talk, 125);
    talk.heard();
    talk.says(chat::Input::Resend);
    let told = silences(&mut talk);
    assert!(matches!(told.as_slice(), [Some(secs)] if *secs >= 120), "{told:?}");
    talk.update(said("back"));
    talk.heard();
    talk.says(chat::Input::Resend);
    assert!(silences(&mut talk).is_empty(), "the agent spoke");
}

#[test]
fn a_thread_that_nobody_asked_to_watch_says_no_silence() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    tick_by(&mut talk, 900);
    assert!(silences(&mut talk).is_empty());
}

#[test]
fn a_stop_that_the_agent_ignores_ends_the_turn_in_three_seconds_and_lets_the_agent_go() {
    let mut talk = claude_at_work();
    talk.says(chat::Input::Cancel);
    assert_eq!(cancels(&talk), 1, "the agent is asked first");
    talk.heard();
    tick_by(&mut talk, 2);
    assert_eq!(stopped_footers(&talk.heard()), 0, "the agent has its three seconds");
    assert_eq!(talk.sleeps, 0);
    tick_by(&mut talk, 2);
    let told = talk.heard();
    assert_eq!(stopped_footers(&told), 1, "{told:?}");
    let said = notes(&told);
    assert!(said.iter().any(|(text, bad)| text.contains("did not answer the Stop") && text.contains("A message brings it back") && !bad), "{said:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Asleep { on: true })), "{told:?}");
    assert_eq!(talk.sleeps, 1);
    assert_eq!(talk.exit, None, "the Thread is not ended");
    // A message brings the agent back to its session, and the Thread goes on.
    talk.says(chat::Input::Say { text: "again".into(), files: Vec::new() });
    assert_eq!(talk.wakes, ["s1"]);
}

#[test]
fn a_stop_that_an_agent_ignores_ends_the_run_where_the_agent_cannot_come_back() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), command: vec!["/opt/fake/nobody-knows".into()], ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.heard();
    talk.says(chat::Input::Cancel);
    tick_by(&mut talk, 4);
    let told = talk.heard();
    assert_eq!(stopped_footers(&told), 1, "{told:?}");
    let said = notes(&told);
    assert!(said.iter().any(|(text, _)| text.contains("did not answer the Stop, so Cursio ended it")), "{said:?}");
    assert_eq!(talk.exit, Some(130));
    assert_eq!(talk.sleeps, 0);
}

#[test]
fn a_stop_that_the_agent_answers_in_time_is_left_as_the_agent_ended_it() {
    let mut talk = claude_at_work();
    talk.says(chat::Input::Cancel);
    tick_by(&mut talk, 1);
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "cancelled"}}));
    talk.heard();
    tick_by(&mut talk, 30);
    let told = talk.heard();
    assert!(!notes(&told).iter().any(|(text, _)| text.contains("did not answer")), "{told:?}");
    assert_eq!(talk.sleeps, 0);
}

#[test]
fn a_thread_that_nobody_asked_to_watch_waits_for_the_agent_to_stop_as_it_always_did() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    talk.heard();
    talk.says(chat::Input::Cancel);
    tick_by(&mut talk, 600);
    let told = talk.heard();
    assert_eq!(stopped_footers(&told), 0, "{told:?}");
    assert_eq!(talk.exit, None);
}

#[test]
fn a_stop_for_a_message_sent_now_keeps_its_own_wait_until_the_person_presses_stop() {
    let mut talk = Talk::new(Options { prompt: Some("first".into()), ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.says(chat::Input::Say { text: "second".into(), files: Vec::new() });
    talk.heard();
    talk.says(chat::Input::SendNow { at: 0, text: "second".into() });
    talk.heard();
    tick_by(&mut talk, 12);
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.contains("has not stopped") && text.contains("stays in the queue"))),
        "its own words: {told:?}"
    );
    assert_eq!(stopped_footers(&told), 0, "the message waits behind the turn: {told:?}");
    assert_eq!(prompts_sent(&talk), ["first"]);
    // The press of Stop gives the message back to the field, and the turn that the agent ignores is then the Thread's to end.
    talk.says(chat::Input::Cancel);
    tick_by(&mut talk, 1);
    let told = talk.heard();
    assert_eq!(stopped_footers(&told), 1, "{told:?}");
}

/// A Thread whose agent has been asked to `initialize` and has not answered, with the guard on.
fn starting() -> Talk {
    let mut talk = Talk::new(Options { ..chatty() });
    talk.engine.watches_waits();
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk
}

#[test]
fn a_stop_on_a_start_that_goes_on_gives_the_start_up_and_says_it_was_the_persons() {
    let mut talk = starting();
    tick_by(&mut talk, 20);
    assert_eq!(talk.exit, None, "the start has its own clocks (`START_WITHIN`), and none is up yet");
    talk.heard();
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.exit, Some(1), "the program is let go of as it is for a start that did not answer");
    let notes: Vec<String> = talk.heard().into_iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text) } else { None }).collect();
    assert_eq!(notes.len(), 1, "one red line says what happened, and it is not the line of a start that failed by itself: {notes:?}");
    assert!(!notes[0].contains("did not answer"), "{notes:?}");
}

#[test]
fn a_stop_on_a_session_that_is_asked_for_gives_the_start_up_too() {
    let mut talk = starting();
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"}, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.exit, Some(1));
}

#[test]
fn a_stop_on_the_start_of_a_thread_that_nobody_asked_to_watch_is_what_it_always_was() {
    let mut talk = Talk::new(Options { ..chatty() });
    talk.ev(Ev::Start);
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.exit, None, "a Stop is a turn's, and no turn is at work");
}

#[test]
fn a_stop_after_the_agent_is_up_is_the_turns_and_never_the_starts() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.heard();
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.exit, None, "the turn is stopped, and the program is not given up");
}
