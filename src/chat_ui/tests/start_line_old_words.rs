//! The line of a start over the Thread's own old words (fix471, his A986b): a Thread that comes back from the agent's own screen to a session whose record Cursio does
//! not read shows what it said before the screen, and what the person did on the screen is not in it. While the agent loads the session the Thread says that it reads that,
//! as data with no window. The rows of an agent's own record (a preview from a file or a database) have no such line, and the one that is there goes with the replay.

use crate::chat::{ChatLog, Event, PreviewRow};
use crate::chat_ui::live_line::{Live, START_AFTER, facts_for_frame, start_facts};
use std::time::{Duration, Instant};

fn hello(who: &str, ready: bool) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready, session: Some("ses_1".into()) }
}

fn rows() -> Vec<PreviewRow> {
    vec![
        PreviewRow { user: true, text: "What changed?".into(), at: None },
        PreviewRow { user: false, text: "Two files.".into(), at: None },
    ]
}

/// The log of a Thread whose program has begun and whose agent is not up.
fn starting(who: &str) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Reset);
    log.apply(hello(who, false));
    log
}

/// The same with the rows of the Thread's own words standing as a preview, marked as old words as `Terminal::show_old_words` does.
fn over_old_words(who: &str) -> ChatLog {
    let mut log = starting(who);
    log.apply(Event::Preview { rows: rows() });
    log.mark_preview_old();
    log
}

fn doing(facts: Option<crate::chat_ui::live_line::Facts>) -> Option<String> {
    facts.and_then(|facts| facts.doing)
}

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

#[test]
fn a_thread_that_shows_its_own_old_words_says_that_the_agent_reads_what_was_done_on_its_screen() {
    let log = over_old_words("OpenCode");
    assert!(log.previewing() && log.preview_is_old(), "the words that stand are the old ones");
    assert_eq!(doing(start_facts(&log, false, false, None)).as_deref(), Some("Reading what OpenCode did on its screen"));
    assert!(start_facts(&log, false, false, None).is_some_and(|facts| facts.start && facts.secs == 0), "it is the start's line, with no seconds of its own");
}

#[test]
fn the_rows_of_an_agents_own_record_have_no_line_over_them_as_before() {
    let mut log = starting("OpenCode");
    log.apply(Event::Preview { rows: rows() });
    assert!(log.previewing() && !log.preview_is_old(), "rows that the record gave are not old words");
    assert!(start_facts(&log, false, false, None).is_none(), "they are the Thread already (build225), and a line would move them twice");
}

#[test]
fn the_line_names_the_agent_by_the_command_before_the_agent_has_said_who_it_is_and_then_says_the_agent() {
    let mut nameless = ChatLog::default();
    nameless.apply(Event::Reset);
    nameless.apply(Event::Hello { who: String::new(), cwd: "/w".into(), ready: false, session: None });
    nameless.apply(Event::Preview { rows: rows() });
    nameless.mark_preview_old();
    assert_eq!(doing(start_facts(&nameless, false, false, Some("cursio acp --name \"OpenCode\" -- opencode acp"))).as_deref(), Some("Reading what OpenCode did on its screen"));
    assert_eq!(doing(start_facts(&nameless, false, false, None)).as_deref(), Some("Reading what the agent did on its screen"));
}

#[test]
fn it_comes_six_seconds_after_the_start_began_and_goes_in_the_frame_in_which_the_agent_is_up() {
    let (mut live, t0) = (Live::default(), Instant::now());
    let facts = facts_for_frame(&over_old_words("OpenCode"), false, false, None);
    // Mended by fix478 (his A998d): the quiet is six seconds (it was two), so the moments of the old quiet say nothing too.
    for ms in [0, 300, 1_000, 1_999, 2_000, 5_999] {
        assert!(live.lay(facts.as_ref(), at(t0, ms), true).line.is_none(), "not yet at {ms} ms: an agent that is up in less than six seconds shows nothing");
    }
    let shown = live.lay(facts.as_ref(), at(t0, START_AFTER.as_millis() as u64), true).line.expect("there at six seconds");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str()), ("Reading", "what OpenCode did on its screen"));
    assert_eq!(shown.line.time, None, "no time is told");
    // The agent says that it is up: its replay takes the place of the old words (`end_preview`), and the line is gone in that very frame.
    let mut up = over_old_words("OpenCode");
    up.apply(hello("OpenCode", true));
    assert!(!up.previewing() && !up.preview_is_old(), "the old words went with the replay");
    assert!(live.lay(facts_for_frame(&up, false, false, None).as_ref(), at(t0, 6_600), true).line.is_none(), "gone in the frame of the hello");
}

#[test]
fn the_first_install_of_the_adapter_is_still_said_in_its_own_words_over_old_words() {
    let mut log = over_old_words("OpenCode");
    log.apply(Event::Preparing { who: "OpenCode".into(), secs: 1 });
    assert_eq!(doing(start_facts(&log, false, false, None)).as_deref(), Some("Getting OpenCode ready (first time only)\u{2026}"), "those seconds are the install's to say");
}

#[test]
fn it_does_not_stand_where_something_else_says_so_or_the_agent_is_up_or_gone() {
    let log = over_old_words("OpenCode");
    assert!(start_facts(&log, false, true, None).is_none(), "a card of the room says what goes on");
    assert!(start_facts(&log, true, false, None).is_none(), "a pane that is veiled says that it is");
    let mut over = over_old_words("OpenCode");
    over.apply(Event::Over);
    assert!(start_facts(&over, false, false, None).is_none(), "a start that ended has the card of a start that failed");
}

#[test]
fn old_words_are_marked_only_where_they_are_what_stands() {
    // Nothing stands: nothing is marked (a window that asks too early or too late).
    let mut none = starting("OpenCode");
    none.mark_preview_old();
    assert!(!none.preview_is_old() && !none.previewing());
    // The rows of the agent's own record are never marked.
    let mut record = starting("OpenCode");
    record.apply(Event::Preview { rows: rows() });
    assert!(!record.preview_is_old());
    // An empty list takes the preview and the mark with it, and a Thread that was told the old words takes the mark away when the replay is kept as the rows.
    let mut kept = over_old_words("OpenCode");
    kept.apply(Event::PreviewKept);
    assert!(!kept.previewing() && !kept.preview_is_old(), "the rows stay the session's own and are no preview any more");
    let mut emptied = over_old_words("OpenCode");
    emptied.apply(Event::Preview { rows: Vec::new() });
    assert!(!emptied.previewing() && !emptied.preview_is_old());
}
