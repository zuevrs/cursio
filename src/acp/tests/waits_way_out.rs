//! The waits of a Thread that have a clock and a way out (`engine/waits.rs`): an agent at work that goes silent, dies, answers garbage or stops in the middle of a word, and a Stop that
//! the agent does not answer. The stand-ins are the `Talk` of every test here: no program is run and nothing waits, the clock is `Talk::later`. The guard is the program's of a pane that a window shows
//! (`Engine::watches_waits`), so each Thread of these asks for it, and one test says what a Thread does that nobody asked. No test pins a time of the window, only what the engine tells and when.

use super::asleep::{claude, comes_back};
use super::hostile_third::Window;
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
    let told = silences(&mut talk);
    assert!(told.is_empty(), "a program that has left tells no silence: {told:?}");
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
fn a_compaction_that_says_nothing_is_waited_for_five_minutes_and_after_that_it_is_a_silence_like_any_other() {
    let mut talk = Talk::new(Options { prompt: Some("/compact".into()), ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.heard();
    for _ in 0..5 {
        tick_by(&mut talk, 55);
    }
    assert!(silences(&mut talk).is_empty(), "a compaction takes its time");
    // After the time that a compaction is waited for, the count of a silence begins, as in any turn.
    for _ in 0..3 {
        tick_by(&mut talk, 55);
    }
    let told = silences(&mut talk);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].is_some(), "said, not taken back: {told:?}");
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
    assert!(said.iter().any(|(text, bad)| text.contains("did not answer the Stop") && text.contains("Send a message to bring it back") && !bad), "{said:?}");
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

/// A Thread that goes back to a session of an agent that loads it, with or without the guard of a pane that a window shows.
fn loading(guard: bool) -> Talk {
    let mut talk = Talk::new(Options { resume: Some("sess-9".into()), ..chatty() });
    if guard {
        talk.engine.watches_waits();
    }
    up_with(&mut talk, json!({"loadSession": true}));
    talk
}

/// The quiet rows that say lines of the history were left out: their words, and what is behind `More`.
fn lines_left_out(told: &[chat::Event]) -> Vec<(String, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Failure { failure } if !failure.error && failure.title.contains("could not be read") => Some((failure.title.clone(), failure.details.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn lines_of_a_replayed_session_that_cannot_be_read_are_counted_and_said_once_after_the_rows_that_can() {
    let mut talk = loading(true);
    in_session(&mut talk, "sess-9", user_said("m1", "Fetch the pages"));
    // A line that was cut short, a line that opens as JSON and is none, and half of an array: three lines of the history that nobody can read.
    talk.ev(Ev::Noise(r#"{"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "sess-9", "upd"#.into()));
    in_session(&mut talk, "sess-9", said("I read them."));
    talk.ev(Ev::Noise("{not json at all".into()));
    talk.ev(Ev::Noise("[1, 2,".into()));
    // What an agent prints that is no line of the history: a banner, a line of its own log that is JSON and no message, and anything on its error output.
    talk.ev(Ev::Noise("loading the session...".into()));
    talk.ev(Ev::Noise(r#"{"level": "info", "msg": "loaded"}"#.into()));
    talk.ev(Ev::Log("{broken log line".into()));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let told = talk.heard();
    let said_so = lines_left_out(&told);
    assert_eq!(said_so.len(), 1, "one quiet row, however many lines: {said_so:?}");
    assert!(said_so[0].0.contains('3'), "it says how many: {said_so:?}");
    assert!(said_so[0].1.contains("jsonrpc"), "and the first of the lines is what More shows: {said_so:?}");
    // After the last row that could be read, and before the Thread says that it is up.
    let note_at = told.iter().position(|event| matches!(event, chat::Event::Failure { failure } if failure.title.contains("could not be read"))).expect("the row");
    let last_row = told.iter().rposition(|event| matches!(event, chat::Event::Said { text, .. } if text == "I read them.")).expect("the answer");
    let ready = told.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("it is up");
    assert!(last_row < note_at && note_at < ready, "{told:?}");
    let log = crate::testkit::small::log_of(told);
    assert_eq!(log.items.iter().filter(|item| matches!(item, chat::Item::Said(_))).count(), 1, "the row that could be read is there once");
    let rows = log.items.iter().filter(|item| matches!(item, chat::Item::Failure(failure) if !failure.error && failure.actions.is_empty())).count();
    assert_eq!(rows, 1, "and the row of lines left out is one, a warning with no button");
}

#[test]
fn the_first_unreadable_line_is_cut_short_behind_more_and_the_row_stays_one() {
    let mut talk = loading(true);
    in_session(&mut talk, "sess-9", said("I read them."));
    // A line that opens as JSON, runs on for thousands of characters and is cut: more than a pane has room for under a row.
    talk.ev(Ev::Noise(format!(r#"{{"jsonrpc": "2.0", "text": "{}"#, "word ".repeat(1000))));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    let said_so = lines_left_out(&talk.heard());
    assert_eq!(said_so.len(), 1, "{said_so:?}");
    let behind = &said_so[0].1;
    assert!(behind.ends_with('…') && behind.chars().count() <= 301, "a few lines of a pane and a mark that the rest was left out: {behind:?}");
}

#[test]
fn a_replay_with_nothing_broken_in_it_says_nothing_of_lines_left_out() {
    let mut talk = loading(true);
    in_session(&mut talk, "sess-9", said("I read them."));
    talk.ev(Ev::Noise("loading the session...".into()));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(lines_left_out(&talk.heard()).is_empty());
}

#[test]
fn a_thread_that_nobody_asked_to_watch_says_nothing_of_lines_it_could_not_read() {
    let mut talk = loading(false);
    in_session(&mut talk, "sess-9", said("I read them."));
    talk.ev(Ev::Noise("{not json at all".into()));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    assert!(lines_left_out(&talk.heard()).is_empty());
}

#[test]
fn a_broken_line_after_the_session_is_up_is_no_line_of_the_history() {
    let mut talk = loading(true);
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    talk.heard();
    talk.ev(Ev::Noise("{not json at all".into()));
    assert!(lines_left_out(&talk.heard()).is_empty());
}

#[test]
fn a_window_that_comes_back_in_the_middle_of_a_turn_is_told_each_row_once_and_the_message_that_waits() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.update(said("Looking at the folder."));
    talk.update(call("c1", "cargo test", "execute", "in_progress"));
    talk.says(chat::Input::Say { text: "and then the docs".into(), files: Vec::new() });
    let mut before = Window::default();
    before.take(&mut talk);
    let waiting = |log: &chat::ChatLog| log.items.iter().filter(|item| matches!(item, chat::Item::User { queued: true, .. })).count();
    assert_eq!(waiting(&before.log), 1, "the message waits behind the turn");
    assert!(before.log.working.is_some(), "the turn is at work");
    // The link of the window drops and is made again, and again: a window with nothing in it asks for the whole Thread, as the program does when a link comes back.
    for _ in 0..2 {
        talk.says(chat::Input::Resend);
        let mut after = Window::default();
        after.take(&mut talk);
        assert_eq!(after.log.items.to_vec(), before.log.items.to_vec(), "every row once, as it was");
        assert_eq!(waiting(&after.log), 1, "and the message that waits is still one");
        assert_eq!(after.log.working.is_some(), before.log.working.is_some(), "and the agent's real state is at work");
    }
    // Nothing was lost on the way: when the turn ends, the message that waited goes to the agent.
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    assert_eq!(prompts_sent(&talk), ["go", "and then the docs"]);
}

#[test]
fn a_window_that_comes_back_after_the_turn_ended_is_told_every_row_once_and_nothing_at_work() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.engine.watches_waits();
    talk.up();
    talk.update(said("All done."));
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    let mut before = Window::default();
    before.take(&mut talk);
    assert!(before.log.working.is_none(), "the turn is over");
    // The link of the window drops while the turn ends, and is made again: what it was told is the end, and no row twice.
    for _ in 0..2 {
        talk.says(chat::Input::Resend);
        let mut after = Window::default();
        after.take(&mut talk);
        assert_eq!(after.log.items.to_vec(), before.log.items.to_vec(), "every row once, as it was");
        assert!(after.log.working.is_none(), "and nothing is said to be at work");
    }
}
