//! The preview of a session (build89, `s2`): the last things that were said, read from the agent's own file, stand as the first rows of a Thread
//! that goes back to the session, and the session as the agent tells it takes their place whole when the agent is up.
//!
//! What is pinned: the rows come first and the replay waits behind them; at `Hello { ready: true }` the rows are the replay's and no row is in the
//! log twice; each row that went is found among the new ones from the end, so that a reader's place is kept; and every way the preview must NOT
//! stand (an agent that is up already, rows that were told already, a failure, a session that holds less than the preview shows, an empty list).

use super::*;
use crate::testkit::small::log_of;
use crate::testkit::small::{said_event as said, user};

fn row(user: bool, text: &str) -> PreviewRow {
    PreviewRow { user, text: text.into(), at: None }
}

fn hello(ready: bool) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready, session: Some("s-1".into()) }
}

fn preview(rows: &[(bool, &str)]) -> Event {
    Event::Preview { rows: rows.iter().map(|(user, text)| row(*user, text)).collect() }
}

/// What the rows of the log say, in a line each.
fn said_by(log: &ChatLog) -> Vec<String> {
    log.items
        .iter()
        .map(|item| match item {
            Item::User { text, .. } => format!("user: {text}"),
            Item::Said(text) => format!("said: {text}"),
            Item::Tool(tool) => format!("tool: {}", tool.id),
            Item::Note { text, bad } => format!("note{}: {text}", if *bad { " (bad)" } else { "" }),
            _ => "other".to_string(),
        })
        .collect()
}

#[test]
fn the_rows_of_a_preview_stand_first_and_the_replay_waits_behind_them() {
    let log = log_of(vec![
        Event::Reset,
        hello(false),
        preview(&[(true, "hello"), (false, "hi there")]),
        Event::Loading { total: 40 },
        user("hello"),
        said("hi there"),
    ]);
    assert!(log.previewing());
    assert_eq!(said_by(&log), ["user: hello", "said: hi there"], "what the agent tells again is not shown yet, and not shown twice");
    assert_eq!(log.preview_rows(), 2);
    assert_eq!(log.swaps, 0);
    assert_eq!(log.history, 2, "the rows are a session's own history: no turn of them is the one that goes on");
}

#[test]
fn the_replay_takes_the_place_of_the_preview_whole_and_no_row_is_in_the_log_twice() {
    let mut log = log_of(vec![
        Event::Reset,
        hello(false),
        preview(&[(true, "second question"), (false, "second answer")]),
        user("first question"),
        said("first answer"),
        user("second question"),
        said("second answer"),
    ]);
    assert_eq!(said_by(&log), ["user: second question", "said: second answer"]);
    log.apply(hello(true));
    assert!(!log.previewing());
    assert_eq!(log.swaps, 1, "the window is told the rows were replaced");
    assert_eq!(
        said_by(&log),
        ["user: first question", "said: first answer", "user: second question", "said: second answer"],
        "the session's own rows, once each"
    );
    assert_eq!(log.history, 0, "`Resumed` says how many were told again");
    log.apply(Event::Resumed { loaded: true, told: 4 });
    assert_eq!(log.history, 4);
}

#[test]
fn each_row_that_went_is_found_among_the_new_ones_from_the_end() {
    let mut log = log_of(vec![
        hello(false),
        preview(&[(true, "b"), (false, "c"), (true, "d"), (false, "e")]),
        user("a"),
        said("a1"),
        user("b"),
        said("c"),
        user("x"),
        said("y"),
        user("d"),
        said("e"),
    ]);
    log.apply(hello(true));
    assert_eq!(log.swapped, [Some(2), Some(3), Some(6), Some(7)], "the last rows are the same words at the same end of the list");
    assert_eq!(log.after_swap(0), Some(2));
    assert_eq!(log.after_swap(2), Some(6));
}

#[test]
fn rows_that_a_window_drew_before_two_replacements_are_found_among_the_new_ones_by_what_they_say() {
    // A window drew the rows of a preview. A reset takes them away, the file is read again (it has grown, so the preview begins two rows later) and the session takes the place of that one: all of it
    // before the window looks again.
    let mut log = log_of(vec![hello(false), preview(&[(true, "b"), (false, "c"), (true, "d"), (false, "e")])]);
    let seen = log.swaps;
    for event in [
        Event::Reset,
        hello(false),
        preview(&[(true, "d"), (false, "e"), (true, "f"), (false, "g")]),
        user("a"),
        said("a1"),
        user("b"),
        said("c"),
        user("d"),
        said("e"),
        user("f"),
        said("g"),
        hello(true),
    ] {
        log.apply(event);
    }
    assert_eq!(log.swaps, seen + 2, "the window is told of two replacements at once");
    assert_eq!(log.swapped, [Some(4), Some(5), Some(6), Some(7)], "the last of them is of the rows that the second read gave");
    assert_eq!(log.swapped_since(seen), [Some(2), Some(3), Some(4), Some(5)], "the rows that the window drew are found by what they say");
    assert_eq!(log.after_swap_since(seen, 2), Some(4), "a reader at the third of them is shown the message that it says");
    assert_ne!(log.after_swap(2), log.after_swap_since(seen, 2), "which the map of the last replacement alone does not give");
    assert_eq!(log.swapped_since(seen + 1), log.swapped, "a window that looked between the two is behind by the last one alone");
}

#[test]
fn a_row_that_the_session_does_not_say_has_the_next_one_after_it_for_its_place() {
    let mut log = log_of(vec![
        hello(false),
        preview(&[(true, "asked"), (false, "a cut answer that the file said otherwise"), (true, "then"), (false, "done")]),
        user("asked"),
        said("a longer answer"),
        user("then"),
        said("done"),
    ]);
    log.apply(hello(true));
    assert_eq!(log.swapped, [Some(0), None, Some(2), Some(3)]);
    assert_eq!(log.after_swap(1), Some(2), "the nearest row after it that has its place");
    assert_eq!(log.after_swap(9), Some(3), "and the nearest before it where none comes after");
}

#[test]
fn a_session_that_says_nothing_of_the_preview_leaves_no_place() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")]), user("other"), said("words")]);
    log.apply(hello(true));
    assert_eq!(log.swapped, [None, None]);
    assert_eq!(log.after_swap(0), None, "the list is shown at its end");
}

#[test]
fn a_preview_is_taken_away_by_an_empty_one_and_what_was_told_behind_it_stays() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")]), user("one"), said("two")]);
    log.apply(Event::Preview { rows: Vec::new() });
    assert!(!log.previewing());
    assert_eq!(said_by(&log), ["user: one", "said: two"], "the replay that was kept apart is the log now, once");
    assert_eq!(log.swaps, 1);
    // What is told after that is told into the log, as it is where there was no preview.
    log.apply(Event::Said { text: " and more".into(), fresh: false });
    assert_eq!(said_by(&log)[1], "said: two and more");
}

#[test]
fn an_agent_that_only_goes_on_from_the_session_has_the_rows_gone_when_the_preview_is_taken_away() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")])]);
    assert_eq!(log.items.len(), 2);
    log.apply(Event::Preview { rows: Vec::new() });
    assert!(log.items.is_empty(), "nothing is told of the session: the Thread is the card of the start again");
    assert_eq!(log.history, 0);
}

#[test]
fn a_preview_that_comes_late_or_to_a_thread_that_has_rows_is_not_shown() {
    let rows = [(true, "one"), (false, "two")];
    // The agent was up before the file was read.
    let mut up = log_of(vec![hello(false), hello(true)]);
    up.apply(preview(&rows));
    assert!(!up.previewing() && up.items.is_empty());
    // The agent has begun to tell the session.
    let mut told = log_of(vec![hello(false), user("one")]);
    told.apply(preview(&rows));
    assert!(!told.previewing());
    assert_eq!(said_by(&told), ["user: one"]);
    // A Thread that was let go of and is brought back keeps its rows.
    let mut waking = log_of(vec![hello(true), user("one"), said("two"), Event::Asleep { on: true }, Event::Asleep { on: false }]);
    waking.apply(preview(&rows));
    assert!(!waking.previewing());
    // One that is over.
    let mut over = log_of(vec![hello(false), Event::Over]);
    over.apply(preview(&rows));
    assert!(!over.previewing());
    // A second preview is no new one.
    let mut twice = log_of(vec![hello(false), preview(&rows)]);
    twice.apply(preview(&[(true, "another")]));
    assert_eq!(said_by(&twice), ["user: one", "said: two"]);
}

#[test]
fn a_thread_that_went_on_with_another_agent_has_no_preview() {
    let mut log = ChatLog::default();
    log.put(Item::Note { text: format!("{} Codex", crate::handoff::CONTINUED), bad: false });
    let before = log.items.len();
    log.apply(preview(&[(true, "one"), (false, "two")]));
    assert!(!log.previewing(), "the seam of a switch is put above the pointer that begins the new session: the rows would stand over it");
    assert_eq!(log.items.len(), before);
}

#[test]
fn every_end_of_the_start_that_is_no_replay_takes_the_preview_away() {
    let start = || log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")]), user("one"), said("two")]);
    for (end, why) in [
        (Event::Note { text: "no session: it is gone".into(), bad: true }, "a failure"),
        (Event::Over, "the end of the program"),
        (Event::Login { on: true }, "a sign-in that is asked for"),
    ] {
        let mut log = start();
        log.apply(end);
        assert!(!log.previewing(), "{why} ends the preview");
        assert_eq!(log.swaps, 1, "{why}");
        assert!(log.items.iter().any(|item| matches!(item, Item::User { text, .. } if text == "one")), "{why}: what the agent told stays");
    }
    // A quiet note is a word about the start and no end of anything.
    let mut quiet = start();
    quiet.apply(Event::Note { text: "starting claude".into(), bad: false });
    assert!(quiet.previewing());
}

#[test]
fn a_session_that_holds_fewer_things_than_the_preview_shows_is_not_the_file_that_was_read() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "a"), (false, "b"), (true, "c"), (false, "d")])]);
    log.apply(Event::Loading { total: 4 });
    assert!(log.previewing(), "as many as the rows is what the file said");
    let mut fewer = log_of(vec![hello(false), preview(&[(true, "a"), (false, "b"), (true, "c"), (false, "d")])]);
    fewer.apply(Event::Loading { total: 2 });
    assert!(!fewer.previewing());
    assert_eq!(fewer.loading_total, Some(2), "the count is the card's to say, as it is without a preview");
}

#[test]
fn a_session_the_agent_could_not_tell_leaves_the_rows_of_the_preview_standing() {
    // omp could not send the session (`PreviewKept`, told before the `Hello`): the rows stay, and the note that says why stands after them.
    let why = "omp could not send the earlier messages of this session";
    let kept = log_of(vec![
        hello(false),
        preview(&[(true, "one"), (false, "two")]),
        Event::PreviewKept,
        hello(true),
        Event::Resumed { loaded: true, told: 0 },
        Event::Note { text: why.into(), bad: false },
    ]);
    assert!(!kept.previewing());
    let note = format!("note: {why}");
    assert_eq!(said_by(&kept), ["user: one", "said: two", note.as_str()]);
    assert_eq!(kept.swaps, 0, "the rows are the ones the window shows: its list is not built again");
    // The same start without it takes the rows away for a replay that told nothing, which is what left a long session empty.
    let lost = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")]), hello(true)]);
    assert!(said_by(&lost).is_empty(), "{:?}", said_by(&lost));
    // What the agent did tell is the session, and takes the place of the rows as it always does.
    let told = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")]), user("one"), said("two"), Event::PreviewKept, hello(true)]);
    assert!(!told.previewing());
    assert_eq!(said_by(&told), ["user: one", "said: two"]);
    assert_eq!(told.swaps, 1);
    // A preview that was never told has nothing to keep.
    let none = log_of(vec![hello(false), Event::PreviewKept, hello(true)]);
    assert!(none.items.is_empty() && !none.previewing());
}

#[test]
fn a_note_of_the_start_stands_after_the_rows_and_goes_when_the_agent_is_up() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")]), Event::Note { text: "starting claude".into(), bad: false }]);
    assert_eq!(said_by(&log), ["user: one", "said: two", "note: starting claude"]);
    log.apply(user("one"));
    log.apply(said("two"));
    log.apply(hello(true));
    assert_eq!(said_by(&log), ["user: one", "said: two"], "the quiet note of the start is not of the conversation");
}

#[test]
fn a_window_note_stays_after_the_session_that_took_the_place_of_the_rows() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")])]);
    log.put(Item::Note { text: "the window said this".into(), bad: false });
    log.apply(user("one"));
    log.apply(said("two"));
    log.apply(hello(true));
    assert_eq!(said_by(&log), ["user: one", "said: two", "note: the window said this"]);
    assert_eq!(log.swapped, [Some(0), Some(1), Some(2)], "the note stands after the new rows as it did after the old ones: the window keeps its row");
}

#[test]
fn a_name_that_is_not_the_one_the_start_said_does_not_split_the_voices_under_a_preview() {
    let mut log = log_of(vec![Event::Preparing { who: "Claude Code".into(), secs: 1 }, preview(&[(true, "one"), (false, "two")])]);
    log.apply(Event::Hello { who: "claude-agent-acp".into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) });
    log.apply(user("one"));
    log.apply(said("two"));
    log.apply(Event::Hello { who: "claude-agent-acp".into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) });
    assert!(log.voices.is_empty(), "the rows of a preview are no one's words: {:?}", log.voices);
    assert_eq!(said_by(&log), ["user: one", "said: two"]);
}

#[test]
fn a_reset_clears_the_preview_and_is_told_to_the_list_as_a_replacement() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")])]);
    log.apply(Event::Reset);
    assert!(!log.previewing() && log.items.is_empty());
    assert_eq!(log.swaps, 1, "a list that was built of the rows is built again");
    let mut plain = log_of(vec![hello(false)]);
    plain.apply(Event::Reset);
    assert_eq!(plain.swaps, 0, "no preview, nothing to say");
}

#[test]
fn what_is_told_of_the_state_while_the_preview_stands_is_the_logs_own() {
    let mut log = log_of(vec![hello(false), preview(&[(true, "one"), (false, "two")])]);
    log.apply(Event::Usage { used: 5, size: 100, cost: None });
    log.apply(Event::Titled { title: Some("A title".into()) });
    log.apply(Event::Settings { items: Vec::new() });
    assert!(log.usage.is_some());
    assert_eq!(log.title.as_deref(), Some("A title"));
    assert!(log.previewing());
}

#[test]
fn the_hearing_takes_a_preview_that_comes_before_the_first_word_and_after_it() {
    let mut first = Hearing::default();
    assert_eq!(first.hear(&preview(&[(true, "one")])), Next::Take, "told before the agent has said a word");
    assert_eq!(first.hear(&hello(false)), Next::Take, "and the start is still all of it");
    let mut late = Hearing::default();
    assert_eq!(late.hear(&hello(false)), Next::Take);
    assert_eq!(late.hear(&preview(&[(true, "one")])), Next::Take, "told after the agent has said who it is");
    let mut other = Hearing::default();
    assert_eq!(other.hear(&said("a word in the middle")), Next::Ask, "a window that came late still asks for all of it");
}

#[test]
fn the_event_is_told_as_json_and_back() {
    let event = preview(&[(true, "a \"quoted\" word"), (false, "line one\nline two")]);
    let json = serde_json::to_string(&event).unwrap();
    assert_eq!(json, r#"{"t":"preview","rows":[{"user":true,"text":"a \"quoted\" word"},{"user":false,"text":"line one\nline two"}]}"#);
    assert_eq!(serde_json::from_str::<Event>(&json).unwrap(), event);
}

#[test]
fn a_preview_in_a_window_that_is_told_the_whole_session_after_it_is_the_session_alone() {
    // The engine keeps no preview for a window that comes later (`Telling`), and what that window is told begins with a reset.
    let mut log = log_of(vec![Event::Reset, hello(false), user("one"), said("two"), hello(true)]);
    assert!(!log.previewing());
    assert_eq!(said_by(&log), ["user: one", "said: two"]);
    log.apply(preview(&[(true, "one"), (false, "two")]));
    assert!(!log.previewing(), "a preview is told before the agent is up, never after");
    assert_eq!(said_by(&log), ["user: one", "said: two"]);
}
