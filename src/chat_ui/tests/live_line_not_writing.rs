//! There is no `Writing` (b2493, his A987a «Writing нет»; Cursor draws no status while the answer streams, the text is the sign that the agent works): the line says no word where the
//! agent's own text is the last word of the turn and no call goes on, and it keeps its room, as it does where a row says the work. It still says `Planning next moves`, `Thinking`
//! and the verb of a call, and the things that no text can say (a quiet agent, a stop). The data is the log and `Live`, which is told the time and reads no clock;
//! `window_tests::live_line_stream` and `window_tests::live_line_rows` draw it.

use crate::chat::{ChatLog, Event, Item, Tool, ToolState};
use crate::chat_ui::live_line::{Facts, Live, QUIET_FROM, ROOM, doing_of, facts as facts_of_log, words, writing};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn tool(kind: &str, title: &str, state: ToolState) -> Item {
    Item::Tool(Tool { id: title.into(), title: title.into(), kind: kind.into(), state, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
}

/// A Thread of an agent that is up and at work on a message, and what the engine told with `Working` last (none, or its own words).
fn at_work_told(told: Option<&str>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::Working { doing: told.map(str::to_string), secs: 0 });
    log
}

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

/// What the line knows of this log: the log is that of an agent at work, so the line may stand.
fn facts_of(log: &ChatLog) -> Facts {
    facts_of_log(log, false, None).expect("the line may stand over a Thread at work")
}

#[test]
fn an_answer_that_streams_has_no_word_for_the_line_and_the_facts_say_that_it_writes() {
    let mut log = at_work_told(None);
    log.apply(Event::Said { text: "Here is".into(), fresh: true });
    let facts = facts_of(&log);
    assert_eq!((facts.doing.as_deref(), facts.writes), (None, true), "the text is the sign: no word, and the line keeps quiet");
    // The text goes on growing: nothing changes.
    log.apply(Event::Said { text: " the answer, and more of it".into(), fresh: false });
    let facts = facts_of(&log);
    assert_eq!((facts.doing.as_deref(), facts.writes), (None, true));
}

#[test]
fn no_turn_with_no_call_going_on_is_told_with_the_word_writing() {
    let said = || Item::Said("Here is".into());
    let waiting = || Item::User { text: "and this too".into(), queued: true, files: Vec::new() };
    let shapes: Vec<(&str, Vec<Item>)> = vec![
        ("a message just sent", vec![user()]),
        ("text first", vec![user(), said()]),
        ("text after a call that ended", vec![user(), tool("read", "Read a.rs", ToolState::Done), said()]),
        ("text after a thought", vec![user(), Item::Thought("hm".into()), said()]),
        ("text with a message that waits", vec![user(), said(), waiting()]),
        ("a call that ended", vec![user(), tool("read", "Read a.rs", ToolState::Done)]),
        ("a call that failed", vec![user(), tool("read", "Read a.rs", ToolState::Failed)]),
        ("a thought", vec![user(), Item::Thought("hm".into())]),
    ];
    for (what, items) in shapes {
        let doing = doing_of(&items);
        assert_ne!(doing.as_deref(), Some("Writing"), "{what}: the word is gone");
        let line = words(true, doing.as_deref(), 3).expect("the agent is at work");
        assert_ne!(line.verb, "Writing", "{what}: the line has no such verb either");
    }
}

#[test]
fn the_other_words_of_the_turn_stay_and_say_what_each_state_is() {
    let mut log = at_work_told(None);
    assert_eq!(facts_of(&log).doing.as_deref(), Some("Planning next moves"), "a message just sent");
    log.apply(Event::Thought { text: "hm".into() });
    let thinking = facts_of(&log);
    assert_eq!((thinking.doing.as_deref(), thinking.writes), (Some("Thinking"), false), "a thought that is the last word");
    log.apply(began("t1", "Read a.rs", "read"));
    let reading = facts_of(&log);
    assert_eq!((reading.doing.as_deref(), reading.writes), (Some("Reading a.rs"), false), "the verb of a call that goes on");
    log.apply(Event::ToolEnded { id: "t1".into(), title: "Read a.rs".into(), ok: true, details: Vec::new(), stopped: false });
    let planning = facts_of(&log);
    assert_eq!((planning.doing.as_deref(), planning.writes), (Some("Planning next moves"), false), "a call that ended");
}

#[test]
fn text_that_comes_while_a_call_goes_on_is_not_writing_and_the_call_says_what_it_does() {
    let mut log = at_work_told(None);
    log.apply(Event::Said { text: "Let me look.".into(), fresh: true });
    log.apply(began("t1", "cargo test", "execute"));
    let facts = facts_of(&log);
    assert!(!facts.writes, "a call goes on: it is the call that is at work");
    assert_eq!(facts.doing.as_deref(), Some("Running cargo test"));
    assert!(!writing(&log.items));
}

#[test]
fn the_words_of_the_engine_come_before_the_text_that_streams() {
    // A stop that is on its way and a compaction are told by the engine, and the pill says them: under the text the line does not go quiet for them.
    for told in [crate::chat::CANCELLING, "Compacting context\u{2026}"] {
        let mut log = at_work_told(Some(told));
        log.apply(Event::Said { text: "Here is".into(), fresh: true });
        let facts = facts_of(&log);
        assert!(!facts.writes, "{told}: the engine speaks");
        assert_eq!(facts.doing, None, "{told}");
    }
}

/// The facts of an answer that streams.
fn under_text() -> Facts {
    Facts { writes: true, news: 1, ..Facts::default() }
}

#[test]
fn the_line_is_never_drawn_under_the_text_and_its_room_is_kept_from_the_first_frame_of_the_turn() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = under_text();
    for ms in (0..6_000).step_by(100) {
        let laid = live.lay(Some(&facts), at(t0, ms), true);
        assert!(laid.line.is_none(), "{ms} ms: no word is drawn while the answer streams");
        assert!(laid.quiet, "{ms} ms: the line is quiet by the text, and the Thread is told so");
    }
    assert_eq!(live.lay(Some(&facts), at(t0, 6_000), true).room, ROOM, "the room stands under the text, so nothing moves when the line comes back");
    // MENDED to the new fact: the room was not there at the first frame, for the line would have come at 300 ms and the room came with that moment; it is the turn's, and is there in the first frame.
    let mut live = Live::default();
    assert_eq!(live.lay(Some(&facts), t0, true).room, ROOM);
}

#[test]
fn the_line_comes_back_three_hundred_milliseconds_after_the_text_ends_and_the_room_stays_as_it_was() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = under_text();
    for ms in (0..3_000).step_by(100) {
        live.lay(Some(&facts), at(t0, ms), true);
    }
    // A call ended and nothing else came: the turn plans its next moves, and no text says the work any more.
    let planning = Facts { doing: Some("Planning next moves".to_string()), writes: false, ..under_text() };
    let at_end = live.lay(Some(&planning), at(t0, 3_000), true);
    assert!(at_end.line.is_none(), "not in the very frame: it waits as a line of a turn waits");
    assert_eq!(at_end.room, ROOM, "and the room stood meanwhile");
    assert!(at_end.frames, "a frame is asked for when it is due");
    let back = live.lay(Some(&planning), at(t0, 3_300), true);
    let shown = back.line.expect("it is back after 300 ms");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str()), ("Planning", "next moves"));
    assert_eq!(back.room, ROOM, "the same room");
}

#[test]
fn a_quiet_agent_is_still_told_under_the_text_because_no_text_can_say_it() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = under_text();
    for ms in (0..3_000).step_by(100) {
        assert!(live.lay(Some(&facts), at(t0, ms), true).line.is_none());
    }
    let minute = QUIET_FROM * 1_000;
    assert!(live.lay(Some(&facts), at(t0, minute - 1_000), true).line.is_none(), "not yet: the minute is not over");
    let shown = live.lay(Some(&facts), at(t0, minute), true).line.expect("a minute with no word from the agent is said, text or not");
    assert!(shown.line.quiet.is_some(), "it says no word from the agent: {shown:?}");
}
