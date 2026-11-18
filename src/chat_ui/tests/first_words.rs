//! The first message said before the agent is up stands in the conversation at once, as a row with a quiet mark (`ChatLog::put_early`,
//! `held::with_mark`), and the agent's telling of it is that row: as data with no window. `window_tests::first_words_window` draws it.

use crate::chat::{ChatLog, Early, Event, Item};
use crate::chat_ui::live_line::{COME_AFTER, Facts, Live, START_AFTER, start_facts};
use std::time::{Duration, Instant};

const WHO: &str = "Claude Code";

fn on_its_way() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: None });
    log
}

fn up(log: &mut ChatLog) {
    log.apply(Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) });
}

fn said(text: &str, files: &[&str]) -> Event {
    Event::User { text: text.into(), queued: false, files: files.iter().map(|file| file.to_string()).collect() }
}

fn users(log: &ChatLog) -> Vec<&str> {
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::User { text, queued: false, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

// ---- the row and its mark -------------------------------------------------------------------------------------------------------------

#[test]
fn what_is_said_before_the_agent_is_up_is_a_row_with_the_mark_that_it_waits() {
    let mut log = on_its_way();
    log.put_early("hello".into(), Vec::new());
    assert_eq!(users(&log), ["hello"], "the words are in the conversation in the frame that they were said");
    assert_eq!(log.early_row(), Some(0));
    assert_eq!(log.early_mark(0), Some(Early::Waits));
    // The agent that is up has not taken it yet: the mark stays until it says that it has.
    up(&mut log);
    assert_eq!(log.early_mark(0), Some(Early::Waits), "up is not taken");
}

#[test]
fn the_agents_telling_of_it_is_that_row_and_the_mark_goes() {
    let mut log = on_its_way();
    log.put_early("hello".into(), Vec::new());
    up(&mut log);
    log.apply(said("hello", &[]));
    assert_eq!(users(&log), ["hello"], "told once: the row is not made twice");
    assert_eq!(log.early_mark(0), None, "taken: no mark");
    assert!(log.early_words.is_none());
    log.apply(Event::Started);
    log.apply(Event::Said { text: "Hi.".into(), fresh: true });
    assert_eq!(log.items.len(), 2, "the answer comes after the row");
    assert!(matches!(&log.items[0], Item::User { text, queued: false, .. } if text == "hello"));
}

#[test]
fn the_words_are_matched_as_the_agent_tells_them_with_the_brief_of_a_restart_taken_off() {
    // The brief of a restart goes with the first message and the agent tells it back with it; what the Thread shows is the words alone
    // (`displayed_user_text`), and so what the row waits for.
    let mut log = on_its_way();
    log.put_early("go on".into(), Vec::new());
    up(&mut log);
    let wire = "Context from earlier in this conversation before it was rewound:\n\nthe brief\n\n---\n\ngo on";
    log.apply(said(wire, &[]));
    assert_eq!(users(&log), ["go on"]);
    assert_eq!(log.early_mark(0), None);
}

#[test]
fn the_files_that_the_agent_took_are_the_files_of_the_row() {
    let mut log = on_its_way();
    log.put_early("look".into(), vec!["/a.png".into(), "/b.png".into()]);
    up(&mut log);
    log.apply(said("look", &["/a.png"]));
    assert_eq!(users(&log), ["look"]);
    assert!(matches!(&log.items[0], Item::User { files, .. } if files == &["/a.png".to_string()]), "{:?}", log.items[0]);
}

#[test]
fn another_message_ends_the_wait_and_makes_a_row_of_its_own() {
    let mut log = on_its_way();
    log.put_early("one".into(), Vec::new());
    up(&mut log);
    log.apply(said("two", &[]));
    assert_eq!(users(&log), ["one", "two"], "what the agent tells is not the row's words: both stand");
    assert_eq!(log.early_mark(0), None, "and the first message that the agent tells ends the wait, so no mark is left behind");
    assert_eq!(log.early_mark(1), None);
}

#[test]
fn a_turn_that_begins_without_the_message_told_ends_the_wait() {
    let mut log = on_its_way();
    log.put_early("/compact".into(), Vec::new());
    up(&mut log);
    log.apply(Event::Started);
    assert_eq!(log.early_mark(0), None, "the agent works: whatever was said before it was up was taken");
    assert!(log.early_words.is_none());
}

#[test]
fn a_program_that_ends_before_it_is_up_leaves_the_row_and_says_that_it_was_not_sent() {
    let mut log = on_its_way();
    log.put_early("hello".into(), Vec::new());
    log.apply(Event::Note { text: "no session: the adapter ended before it answered".into(), bad: true });
    log.apply(Event::Over);
    assert_eq!(users(&log), ["hello"], "the words are not lost with the start");
    assert_eq!(log.early_mark(0), Some(Early::NotSent));
}

#[test]
fn a_conversation_told_again_from_its_beginning_keeps_the_row_for_as_long_as_the_agent_has_not_told_it() {
    let mut log = on_its_way();
    log.put_early("hello".into(), vec!["/a.png".into()]);
    log.apply(Event::Reset);
    log.apply(Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: None });
    assert_eq!(users(&log), ["hello"], "a reset is no word of the session that the person's words were not part of");
    assert_eq!(log.early_mark(0), Some(Early::Waits));
    assert!(matches!(&log.items[0], Item::User { files, .. } if files == &["/a.png".to_string()]));
    up(&mut log);
    log.apply(said("hello", &["/a.png"]));
    assert_eq!(users(&log), ["hello"]);
}

#[test]
fn a_row_that_the_reset_took_away_is_no_row_that_waits() {
    let mut log = on_its_way();
    log.put_early("hello".into(), Vec::new());
    log.items.clear();
    assert_eq!(log.early_row(), None, "no row: the strip lists the message again (`rows_among_held`)");
    assert_eq!(log.early_mark(0), None);
}

#[test]
fn only_the_last_message_of_the_persons_side_can_be_the_row() {
    let mut log = on_its_way();
    log.put_early("one".into(), Vec::new());
    log.items.push(Item::User { text: "two".into(), queued: false, files: Vec::new() });
    assert_eq!(log.early_row(), None, "the last message is not the words that wait");
}

// ---- the line of the start ------------------------------------------------------------------------------------------------------------

fn start(words_wait: bool) -> Facts {
    Facts { doing: Some("Starting Claude Code".into()), start: true, words_wait, ..Facts::default() }
}

#[test]
fn the_facts_of_a_start_say_whether_words_wait_in_the_thread() {
    let mut log = on_its_way();
    assert!(!start_facts(&log, false, false, None).expect("a start").words_wait, "nothing was said");
    log.put_early("hello".into(), Vec::new());
    assert!(start_facts(&log, false, false, None).expect("a start").words_wait, "words wait for the agent");
    up(&mut log);
    assert!(start_facts(&log, false, false, None).is_none(), "up: no line of a start");
}

#[test]
fn the_line_of_a_start_with_words_waiting_comes_a_third_of_a_second_after_them_and_not_six_seconds_after_the_start() {
    let base = Instant::now();
    let mut live = Live::default();
    // The start has gone on for 500 ms with nothing said: no line, as it has always been.
    assert!(live.lay(Some(&start(false)), at(base, 0), false).line.is_none());
    assert!(live.lay(Some(&start(false)), at(base, 500), false).line.is_none());
    // The words come at 500 ms: the line is not there in that frame, nor 299 ms later, and is there 300 ms after.
    assert!(live.lay(Some(&start(true)), at(base, 500), false).line.is_none(), "no line at 0 ms");
    assert!(live.lay(Some(&start(true)), at(base, 799), false).line.is_none(), "none at 299 ms");
    let laid = live.lay(Some(&start(true)), at(base, 800), false);
    assert_eq!(laid.line.expect("the line has come").line.verb, "Starting");
}

#[test]
fn a_start_with_nothing_said_keeps_its_six_seconds() {
    // Mended by fix478 (his A998d): the quiet of a start is six seconds (it was two).
    let base = Instant::now();
    let mut live = Live::default();
    assert!(live.lay(Some(&start(false)), at(base, 0), false).line.is_none());
    assert!(live.lay(Some(&start(false)), at(base, 1999), false).line.is_none(), "{COME_AFTER:?} is the words' wait and not the start's");
    assert!(live.lay(Some(&start(false)), at(base, 5999), false).line.is_none(), "and two seconds is the quiet that it was, not the one that it is");
    assert!(live.lay(Some(&start(false)), at(base, START_AFTER.as_millis() as u64), false).line.is_some());
}

#[test]
fn words_that_come_late_in_a_start_find_the_line_there_already_and_one_that_comes_just_before_the_six_seconds_is_not_late_by_them() {
    let base = Instant::now();
    let mut live = Live::default();
    assert!(live.lay(Some(&start(false)), at(base, 0), false).line.is_none());
    // At 5.8 s the words come; at 6 s the start's own wait is over and the line stands, 100 ms before the words' own 300 would have (fix478: it was 1.8 s and 2 s).
    assert!(live.lay(Some(&start(true)), at(base, 5800), false).line.is_none());
    assert!(live.lay(Some(&start(true)), at(base, 6000), false).line.is_some(), "the start's wait ends it");
    // A line that stood is not taken away by the words that came after it.
    let mut live = Live::default();
    assert!(live.lay(Some(&start(false)), at(base, 0), false).line.is_none());
    assert!(live.lay(Some(&start(false)), at(base, 6100), false).line.is_some());
    assert!(live.lay(Some(&start(true)), at(base, 6200), false).line.is_some(), "it stays");
}

#[test]
fn a_picture_run_has_the_line_from_the_first_frame_with_the_words_waiting() {
    let base = Instant::now();
    let mut live = Live::default();
    let facts = Facts { steady: true, ..start(true) };
    assert!(live.lay(Some(&facts), at(base, 0), false).line.is_some(), "a run of pictures draws only where it looks: the line is there");
}
