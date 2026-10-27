//! Whose words each item of a Thread is (`build80_thread_first_seams`, u1). A Thread goes on with another agent in the same pane (`build77_thread_first`):
//! the log keeps what the first agent said under that agent's name, and an agent that comes up under another name in a log with things in it leaves
//! what is there under the name of the one before. Everything after the last earlier voice is the Thread's own agent's (`who`), so a Thread with one
//! agent has no table at all.

use super::*;
use crate::testkit::hostile;

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some(format!("session-of-{who}")) }
}

/// A turn: the question, the answer and the end.
fn turn(ask: &str, answer: &str) -> Vec<Event> {
    vec![user(ask), Event::Started, Event::Said { text: answer.into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }]
}

fn told(events: Vec<Event>) -> ChatLog {
    let mut log = ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn authors(log: &ChatLog) -> Vec<String> {
    (0..log.items.len()).map(|ix| log.author_of(ix).to_string()).collect()
}

fn said(log: &mut ChatLog, text: &str) {
    log.put(Item::Said(text.into()));
}

#[test]
fn a_thread_with_one_agent_has_no_earlier_voice_and_every_item_is_the_agents() {
    let mut events = vec![Event::Reset, hello("Alpha")];
    events.extend(turn("one", "first"));
    events.extend(turn("two", "second"));
    let log = told(events);
    assert!(log.voices.is_empty(), "{:?}", log.voices);
    assert_eq!(authors(&log), ["Alpha"; 6]);
    assert_eq!(log.voice_starts(), [0], "the first item is where the head of the agent is wanted, and nowhere else");
    assert_eq!(log.author_of(99), "Alpha", "a place after the last item is the agent's too");
    assert!(ChatLog::default().voice_starts().is_empty(), "an empty log wants no head");
}

#[test]
fn an_agent_that_comes_up_under_another_name_over_things_that_were_said_leaves_them_under_the_name_of_the_one_before() {
    let mut events = vec![Event::Reset, hello("Alpha")];
    events.extend(turn("one", "first"));
    events.push(hello("Beta"));
    events.extend(turn("two", "second"));
    let log = told(events);
    assert_eq!(log.who, "Beta");
    assert_eq!(authors(&log), ["Alpha", "Alpha", "Alpha", "Beta", "Beta", "Beta"], "{:?}", log.voices);
    assert_eq!(log.voice_starts(), [0, 3], "a head is wanted at the first item and where the agent became another");
}

#[test]
fn a_third_agent_adds_one_run_more_and_the_ones_before_keep_their_names() {
    let mut events = vec![Event::Reset, hello("Alpha")];
    events.extend(turn("one", "first"));
    events.push(hello("Beta"));
    events.extend(turn("two", "second"));
    events.push(hello("Gamma"));
    events.extend(turn("three", "third"));
    let log = told(events);
    assert_eq!(authors(&log).iter().map(String::as_str).collect::<Vec<_>>(), ["Alpha", "Alpha", "Alpha", "Beta", "Beta", "Beta", "Gamma", "Gamma", "Gamma"]);
    assert_eq!(log.voice_starts(), [0, 3, 6]);
}

#[test]
fn the_same_agent_saying_hello_again_and_an_agent_over_no_items_change_nothing() {
    let mut events = vec![Event::Reset, hello("Alpha")];
    events.extend(turn("one", "first"));
    events.push(hello("Alpha"));
    let log = told(events);
    assert!(log.voices.is_empty(), "the same name says nothing: {:?}", log.voices);

    let log = told(vec![Event::Reset, hello("Alpha"), hello("Beta")]);
    assert!(log.voices.is_empty(), "nothing was said by the first, so nothing is left under its name: {:?}", log.voices);
    assert_eq!(log.who, "Beta");

    let mut log = told(vec![hello("Alpha")]);
    log.apply(hello(""));
    assert!(log.voices.is_empty(), "no name is no agent that left things: {:?}", log.voices);
}

#[test]
fn rows_the_window_puts_by_an_agent_before_the_thread_went_on_are_that_agents_and_the_rest_is_the_threads() {
    // What `replace_chat_in_pane` does: the Thread is with Beta, and what it is given to begin with was said by Alpha (and, before that, by Gamma).
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put_by(Item::Said("gamma's".into()), "Gamma");
    log.put_by(Item::Said("alpha's one".into()), "Alpha");
    log.put_by(Item::Said("alpha's two".into()), "Alpha");
    log.put_by(Item::Said("beta's own".into()), "Beta");
    said(&mut log, "put with no author");
    assert_eq!(authors(&log), ["Gamma", "Alpha", "Alpha", "Beta", "Beta"], "{:?}", log.voices);
    // Mended to the new fact (u1, the way back to a first agent): the Thread's own agent has a run of its own when it was put by name, but no
    // head is wanted where the voice after a run is the same one.
    assert_eq!(log.voices, [(1, "Gamma".to_string()), (3, "Alpha".to_string()), (4, "Beta".to_string())], "one run for each voice");
    assert_eq!(log.voice_starts(), [0, 1, 3], "and no head where Beta's own rows begin: they are the Thread's agent's, who goes on");

    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    log.put_by(Item::Said("same".into()), "Beta");
    log.put_by(Item::Said("no name".into()), "");
    log.put_by(Item::Said("spaces".into()), "  Beta ");
    assert_eq!(authors(&log), ["Beta", "Beta", "Beta"]);
    assert_eq!(log.voice_starts(), [0], "the Thread's own agent, by its name or by none, is no earlier voice: {:?}", log.voices);
}

#[test]
fn a_thread_that_went_back_to_its_first_agent_has_the_second_ones_turns_between_under_the_second_ones_name() {
    // What `replace_chat_in_pane` does for Alpha, then Beta, then Alpha again: the Thread is with Alpha now, and what it is given to begin with is
    // Alpha's first turn and Beta's whole turn, in that order. Alpha's rows are the Thread's own agent's, and still a voice of their own: Beta's
    // rows come after them and must keep Beta's name.
    let mut log = ChatLog { who: "Alpha".into(), ..ChatLog::default() };
    for (item, by) in [
        (Item::User { text: "one".into(), queued: false, files: Vec::new() }, "Alpha"),
        (Item::Said("alpha's first".into()), "Alpha"),
        (Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }, "Alpha"),
        (Item::User { text: "pointer".into(), queued: false, files: Vec::new() }, "Beta"),
        (Item::Said("beta's".into()), "Beta"),
        (Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }, "Beta"),
    ] {
        log.put_by(item, by);
    }
    log.put(Item::Note { text: "Continued with Alpha".into(), bad: false });
    log.put(Item::User { text: "pointer again".into(), queued: false, files: Vec::new() });
    said(&mut log, "alpha's second");
    assert_eq!(authors(&log), ["Alpha", "Alpha", "Alpha", "Beta", "Beta", "Beta", "Alpha", "Alpha", "Alpha"], "{:?}", log.voices);
    assert_eq!(log.voice_starts(), [0, 3, 6], "a head is wanted at the first turn, where Beta begins and where Alpha comes back; not where the same voice goes on");
}

#[test]
fn a_row_put_by_another_voice_after_the_thread_has_its_own_rows_is_not_made_up_a_place_in_the_table() {
    // The table is a prefix: what comes after the Thread's own rows can only be the Thread's own.
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    said(&mut log, "beta's");
    log.put_by(Item::Said("late".into()), "Alpha");
    assert!(log.voices.is_empty(), "{:?}", log.voices);
    assert_eq!(authors(&log), ["Beta", "Beta"]);
}

#[test]
fn a_log_that_is_cut_back_keeps_only_the_runs_that_are_still_there_and_one_told_again_from_its_beginning_has_none() {
    let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
    for (text, by) in [("a1", "Alpha"), ("a2", "Alpha"), ("c1", "Gamma"), ("c2", "Gamma")] {
        log.put_by(Item::Said(text.into()), by);
    }
    said(&mut log, "b1");
    assert_eq!(log.voices, [(2, "Alpha".to_string()), (4, "Gamma".to_string())]);

    log.truncate_to(3);
    assert_eq!(log.voices, [(2, "Alpha".to_string()), (3, "Gamma".to_string())], "the run that was cut is shorter");
    log.truncate_to(2);
    assert_eq!(log.voices, [(2, "Alpha".to_string())], "a run that is all gone is gone");
    log.truncate_to(1);
    assert_eq!(log.voices, [(1, "Alpha".to_string())]);
    assert_eq!(authors(&log), ["Alpha"]);
    said(&mut log, "new");
    assert_eq!(authors(&log), ["Alpha", "Beta"], "what is said after a cut is the Thread's own agent's");

    log.apply(Event::Reset);
    assert!(log.voices.is_empty(), "a conversation told again from its beginning has no earlier voice");
}

#[test]
fn the_notes_that_the_agent_takes_away_when_it_comes_up_take_their_places_out_of_the_runs_too() {
    // The agent coming up takes away the notes that told how it goes with starting; a run that was over a note ends one place sooner for it.
    let items = vec![Item::Said("a1".into()), Item::Note { text: "Starting".into(), bad: false }, Item::Said("a2".into()), Item::Said("b1".into())];
    let mut log = ChatLog { who: "Beta".into(), items, voices: vec![(3, "Alpha".to_string())], ..ChatLog::default() };
    log.apply(hello("Beta"));
    assert_eq!(log.items.len(), 3, "the note of starting is gone");
    assert_eq!(log.voices, [(2, "Alpha".to_string())], "the run is two rows long now");
    assert_eq!(authors(&log), ["Alpha", "Alpha", "Beta"]);
}

#[test]
fn a_hostile_name_is_kept_whole_and_never_cut() {
    for (name, text) in hostile::texts() {
        let mut log = ChatLog { who: "Beta".into(), ..ChatLog::default() };
        log.put_by(Item::Said("words".into()), &text);
        said(&mut log, "mine");
        if text.trim().is_empty() || text.trim() == "Beta" {
            assert_eq!(log.voice_starts(), [0], "{name}: {:?}", log.voices);
            assert_eq!(log.author_of(0), "Beta", "{name}");
        } else {
            assert_eq!(log.author_of(0), text.trim(), "{name}: the name is the one that was given, whole");
            assert_eq!(log.author_of(1), "Beta", "{name}");
        }
    }
}
