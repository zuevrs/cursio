//! An agent that reaches for its server again (`chat::reconnect`): the engine tells it as the words of `Working`, and the line and the pill say it in the words of the window, in the place of what
//! the rows say and whichever row is at work, until the engine puts the words back to what they were. The data is the log and `Live`, which is told the time and reads no clock; nothing is drawn.

use crate::chat::reconnect::Reconnecting;
use crate::chat::{ChatLog, Event};
use crate::chat_ui::live_line::{Facts, Live, QUIET_FROM, facts as facts_of_log, pill_words};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

/// What the engine tells for the second of five tries.
fn second_of_five() -> String {
    Reconnecting::of_tries(Some(2), Some(5)).told()
}

/// A Thread of an agent that is up and at work on a message, and what the engine told with `Working` last (none, or its own words).
fn at_work_told(told: Option<&str>) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Devin".into(), cwd: "/w".into(), ready: true, session: None });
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
fn the_line_says_that_the_agent_reconnects_in_place_of_what_the_rows_say_and_says_nothing_else_of_it() {
    let told = second_of_five();
    let said = Reconnecting::read(&told).expect("the words that the engine tells are read back").said();
    for shape in ["no call", "a call that goes on", "a thought", "text"] {
        let mut log = at_work_told(None);
        match shape {
            "a call that goes on" => log.apply(began("t1", "cargo test", "execute")),
            "a thought" => log.apply(Event::Thought { text: "hm".into() }),
            "text" => log.apply(Event::Said { text: "Here is".into(), fresh: true }),
            _ => {}
        }
        let before = facts_of(&log);
        assert!(!before.reconnects, "{shape}: nothing was said of a reconnect");
        log.apply(Event::Working { doing: Some(told.clone()), secs: 12 });
        let facts = facts_of(&log);
        assert_eq!(facts.doing.as_deref(), Some(said.as_str()), "{shape}");
        assert!(facts.reconnects && !facts.writes && !facts.stream, "{shape}: it is said, not left to the text or taken for a stalled stream");
        // The engine puts the line back: the line says what the rows say, as it did.
        log.apply(Event::Working { doing: None, secs: 20 });
        let after = facts_of(&log);
        assert_eq!((after.doing, after.reconnects, after.writes), (before.doing, false, before.writes), "{shape}: no stale line");
    }
}

#[test]
fn words_that_only_look_like_it_are_no_reconnect() {
    for told in ["Reconnecting to the computer", "Reconnecting, attempt 3 of 2…", "Compacting context\u{2026}"] {
        let log = at_work_told(Some(told));
        assert!(!facts_of(&log).reconnects, "{told}");
    }
}

#[test]
fn the_pill_says_it_whatever_call_goes_on_and_gives_the_call_back() {
    let told = second_of_five();
    let said = Reconnecting::read(&told).expect("read back").said();
    let mut log = at_work_told(None);
    log.apply(began("t1", "cargo test", "execute"));
    let call = pill_words(&log);
    assert!(call.is_some(), "the call is what the pill says");
    log.apply(Event::Working { doing: Some(told), secs: 12 });
    assert_eq!(pill_words(&log), Some(said));
    log.apply(Event::Working { doing: None, secs: 20 });
    assert_eq!(pill_words(&log), call);
}

#[test]
fn the_words_are_said_in_the_language_of_the_window_whoever_made_them() {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let told = second_of_five();
    let log = at_work_told(Some(&told));
    let doing = facts_of(&log).doing.expect("the line says it");
    assert_ne!(doing, told, "the table has words for it: the English that the engine sent is not what the window shows");
    assert!(doing.contains('2') && doing.contains('5'), "and they keep the count: {doing}");
    assert_eq!(pill_words(&log).as_deref(), Some(doing.as_str()), "the pill says the same");
}

/// The facts of a turn in which the agent reconnects and a row says the work (a thought that shimmers), and the same where it does not.
fn under_a_row(reconnects: bool) -> Facts {
    Facts { doing: Some("words".to_string()), carried: true, reconnects, news: 1, ..Facts::default() }
}

#[test]
fn a_row_that_says_the_work_keeps_the_line_quiet_but_not_while_the_agent_reconnects() {
    let t0 = Instant::now();
    let mut quiet = Live::default();
    let mut said = Live::default();
    for ms in (0..1_000).step_by(100) {
        assert!(quiet.lay(Some(&under_a_row(false)), at(t0, ms), false).line.is_none(), "{ms} ms: the row says the work");
        said.lay(Some(&under_a_row(true)), at(t0, ms), false);
    }
    assert!(quiet.lay(Some(&under_a_row(false)), at(t0, 1_000), false).line.is_none());
    assert!(said.lay(Some(&under_a_row(true)), at(t0, 1_000), false).line.is_some(), "no row can say that the connection is lost: the line does");
}

#[test]
fn the_line_that_says_the_reconnect_does_not_say_that_the_agent_is_quiet() {
    let t0 = Instant::now();
    let reconnecting = Facts { doing: Some("Reconnecting, attempt 2 of 5…".to_string()), reconnects: true, news: 1, ..Facts::default() };
    let working = Facts { doing: None, news: 1, ..Facts::default() };
    let (mut with, mut without) = (Live::default(), Live::default());
    for ms in (0..3_000).step_by(100) {
        with.lay(Some(&reconnecting), at(t0, ms), false);
        without.lay(Some(&working), at(t0, ms), false);
    }
    let minute = QUIET_FROM * 1_000;
    let said = with.lay(Some(&reconnecting), at(t0, minute), false).line.expect("the line stands");
    assert!(said.line.quiet.is_none(), "the agent tells a try every few seconds, and the line says so: {said:?}");
    let control = without.lay(Some(&working), at(t0, minute), false).line.expect("the line stands");
    assert!(control.line.quiet.is_some(), "the same silence under a plain `Working` is told as it always was: {control:?}");
}
