//! What the live line says of a Stop and of the helpers that the turn waits on (b2055, b2059), as data with no window: the words, which helpers are named, when a stop is
//! counted, and that a stop is said in the frame that it is told in. `window_tests::live_line_stopping` draws it.

use crate::chat::{Item, Tool, ToolState};
use crate::chat_tools::SUBAGENT;
use crate::chat_ui::live_line::{Facts, Live, STOP_TIME_FROM, Stopped, helpers_at_work, stopping_words, waiting_words};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn call(kind: &str, title: &str, state: ToolState, parent: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: title.into(),
        title: title.into(),
        kind: kind.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: None,
        args: None,
        purpose: None,
    })
}

fn helper(title: &str) -> Item {
    call(SUBAGENT, title, ToolState::Running, None)
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| name.to_string()).collect()
}

fn reading() -> Facts {
    Facts { doing: Some("Reading src/main.rs".into()), secs: 40, ..Facts::default() }
}

// ---- the words ---------------------------------------------------------------------------------------------------------------------

#[test]
fn a_stop_says_the_helpers_that_it_ends_with_the_agent() {
    assert_eq!(stopping_words(0), "Stopping the agent");
    assert_eq!(stopping_words(1), "Stopping the agent and 1 subagent");
    assert_eq!(stopping_words(3), "Stopping the agent and 3 subagents");
}

#[test]
fn the_wait_names_the_helpers_that_it_is_on_and_what_each_was_sent_to_do() {
    assert_eq!(
        waiting_words(&names(&["Read the parser", "Write the tests"])).as_deref(),
        Some("Waiting on 2 subagents \u{b7} Read the parser, Write the tests")
    );
    assert_eq!(waiting_words(&names(&["", ""])).as_deref(), Some("Waiting on 2 subagents"));
    assert_eq!(
        waiting_words(&names(&["Read", "", "Test"])).as_deref(),
        Some("Waiting on 3 subagents \u{b7} Read, Test"),
        "a helper that has no words of its own is counted and not named"
    );
    assert_eq!(waiting_words(&names(&["Read the parser"])), None, "one helper keeps the words of its own call");
    assert_eq!(waiting_words(&[]), None);
}

#[test]
fn the_helpers_at_work_are_the_ones_of_this_turn_that_a_call_began_and_that_have_not_ended() {
    let items = [
        helper("Of an earlier turn"),
        user(),
        helper("Read the parser"),
        call("read", "Read src/a.rs", ToolState::Running, Some("Read the parser")),
        helper("Write the tests"),
        call(SUBAGENT, "Check the docs", ToolState::Done, None),
        helper("Task"),
    ];
    let (found, only) = helpers_at_work(&items);
    assert_eq!(found, names(&["Read the parser", "Write the tests", ""]), "a step of a helper is not one, an ended one is not at work, and a call with no words has none");
    assert!(only, "no call of the agent's own goes on beside them");
}

#[test]
fn a_call_of_the_agent_beside_the_helpers_is_a_wait_on_more_than_they() {
    let items = [user(), helper("Read the parser"), helper("Write the tests"), call("read", "Read src/x.rs", ToolState::Running, None)];
    let (found, only) = helpers_at_work(&items);
    assert_eq!((found.len(), only), (2, false));
    let (found, only) = helpers_at_work(&[user(), call("read", "Read src/x.rs", ToolState::Running, None)]);
    assert_eq!((found.len(), only), (0, false), "a call of its own with no helper is still a call of its own");
    let (found, only) = helpers_at_work(&[user(), helper("Read the parser"), call("read", "Read src/x.rs", ToolState::Done, None)]);
    assert_eq!((found.len(), only), (1, true), "a call of its own that is over is no call beside them");
}

#[test]
fn a_stop_has_the_place_of_the_words_and_a_start_has_none() {
    let stopped = Facts { stopped: Stopped::Pressed(1), helpers: 2, ..reading() };
    assert_eq!(stopped.said().as_deref(), Some("Stopping the agent and 2 subagents"));
    assert_eq!(reading().said().as_deref(), Some("Reading src/main.rs"));
    assert_eq!(Facts { start: true, doing: Some("Starting Codex".into()), ..Facts::default() }.stopped(Stopped::Pressed(5)).stopped, Stopped::No, "a start has no Stop");
    assert_eq!(reading().stopped(Stopped::Told).stopped, Stopped::Told);
}

// ---- the frame --------------------------------------------------------------------------------------------------------------------

#[test]
fn a_stop_is_said_in_the_frame_that_tells_it_and_the_old_words_and_time_are_gone() {
    let base = Instant::now();
    let mut live = Live::default();
    live.lay(Some(&reading()), base, true);
    let shown = live.lay(Some(&reading()), at(base, 400), true).line.expect("the line is up");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str(), shown.line.time.as_deref()), ("Reading", "src/main.rs", Some("40s")));
    // Ten milliseconds later: the new words of a call would wait for `HOLD`, and a stop does not.
    let pressed = Facts { stopped: Stopped::Pressed(0), ..reading() };
    let shown = live.lay(Some(&pressed), at(base, 410), true).line.expect("the line stays");
    assert_eq!((shown.line.verb.as_str(), shown.line.rest.as_str(), shown.line.time), ("Stopping", "the agent", None), "no seconds of the turn: they are the old work's");
}

#[test]
fn the_seconds_of_a_stop_are_counted_from_the_press_and_said_from_the_third() {
    assert_eq!(STOP_TIME_FROM, 3);
    let base = Instant::now();
    let mut live = Live::default();
    let stopped = |since: u64| Facts { stopped: Stopped::Pressed(since), ..reading() };
    live.lay(Some(&stopped(0)), base, true);
    for (since, time) in [(0, None), (2, None), (3, Some("3s")), (9, Some("9s")), (12, Some("12s"))] {
        let shown = live.lay(Some(&stopped(since)), at(base, 400 + since * 1000), true).line.expect("the line stands");
        assert_eq!(shown.line.time.as_deref(), time, "{since} s after the press, in a turn that had gone on for 40 s");
    }
}

#[test]
fn a_stop_that_another_window_asked_has_no_press_to_count_from() {
    let base = Instant::now();
    let mut live = Live::default();
    let told = Facts { stopped: Stopped::Told, ..reading() };
    live.lay(Some(&told), base, true);
    let line = live.lay(Some(&told), at(base, 400), true).line.expect("the line stands").line;
    assert_eq!((line.verb.as_str(), line.time), ("Stopping", None));
}

#[test]
fn a_stop_that_the_agent_has_not_heard_is_said_beside_its_words_in_the_same_line() {
    let base = Instant::now();
    let mut live = Live::default();
    let unheard = Facts { stopped: Stopped::Pressed(10), ..reading() }.not_stopped(true);
    live.lay(Some(&unheard), base, true);
    let line = live.lay(Some(&unheard), at(base, 400), true).line.expect("the line stands").line;
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Stopping", "the agent"));
    assert!(line.not_stopped.is_some(), "the words of ten seconds are kept");
}

#[test]
fn a_stop_has_no_quiet_words_and_no_words_of_a_wait_for_an_answer_beside_it() {
    let base = Instant::now();
    let mut live = Live::default();
    let waiting = Facts { doing: Some("Thinking".into()), agent: "Codex", waits: true, news: 7, ..Facts::default() };
    live.lay(Some(&waiting), base, true);
    let late = live.lay(Some(&waiting), at(base, 25_000), true).line.expect("the line stands").line;
    assert!(late.waits.is_some(), "the premise: after twenty seconds without a word the line says that the agent may wait for an answer");
    let stopped = Facts { stopped: Stopped::Pressed(1), ..waiting.clone() };
    let line = live.lay(Some(&stopped), at(base, 26_000), true).line.expect("the line stands").line;
    assert_eq!((line.verb.as_str(), line.waits, line.quiet), ("Stopping", None, None));
}

#[test]
fn what_a_wait_on_helpers_says_stands_where_a_call_would() {
    let base = Instant::now();
    let mut live = Live::default();
    let waiting = Facts { doing: Some("Waiting on 2 subagents \u{b7} Read the parser, Write the tests".into()), secs: 40, ..Facts::default() };
    live.lay(Some(&waiting), base, true);
    let line = live.lay(Some(&waiting), at(base, 400), true).line.expect("the line is up").line;
    assert_eq!((line.verb.as_str(), line.rest.as_str(), line.time.as_deref()), ("Waiting", "on 2 subagents \u{b7} Read the parser, Write the tests", Some("40s")));
}
