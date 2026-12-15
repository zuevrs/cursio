//! A stream that stalled is offered ONE press, `Stop and send again`, and only where nothing would be lost by it: no call is open (a build that runs for ten minutes is never taken for a hang) and nothing in the turn
//! has changed anything on the disk (only reads, or no tool at all). Where it is not offered the line keeps its words and the Stop, and says why. Nothing is ever stopped without a press. The rule is a pure
//! function of the seconds of silence, whether a call is open, the kinds of the tools that ran and the agent (`live_line::stall_for`); the rest is the log read into the line's facts and the line over time.

use super::waits_for_person::thread_of;
use crate::chat::{ChatLog, Event, Retrying};
use crate::chat_ui::live_line::{Facts, Live, LiveLine, STALL_FROM, Stopped, facts as facts_of_log, stall_for, stalled_words};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

/// A call that began and ended in the turn.
fn ran(id: &str, title: &str, kind: &str) -> [Event; 2] {
    [began(id, title, kind), ended(id, title)]
}

fn facts_in(log: &ChatLog) -> Facts {
    Facts { steady: false, stepped: false, ..facts_of_log(log, false, None).expect("the line may stand over a Thread at work") }
}

/// The line `secs` seconds after the frame that saw the count of the agent's news as it is now.
fn line_after(facts: &Facts, tries: Option<Retrying>, secs: u64) -> LiveLine {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay_with(Some(facts), tries, t0, true);
    live.lay_with(Some(facts), tries, at(t0, 300), true);
    live.lay_with(Some(facts), tries, at(t0, secs * 1000), true).line.expect("the line is up").line
}

// Mended to the new fact: the reason that a tool runs is said as a person says it (`a tool is still running`), where it was said in the engine's word for a call.
const TOOL_RUNNING: &str = "a tool is still running";
const CHANGED: &str = "this turn has changed files";

// ---- the rule ----------------------------------------------------------------------------------------------------------------------

#[test]
fn a_stall_is_offered_the_retry_only_where_no_call_is_open_and_nothing_was_changed_and_says_why_where_it_is_not() {
    // What is told: how long the silence is, whether a call is open, the kinds of the tools that ran; what is asked: is the retry offered, and what is said of why it is not.
    type Case<'a> = (&'a str, u64, bool, &'a [&'a str], Option<(bool, Option<&'a str>)>);
    let table: &[Case<'_>] = &[
        ("a second short of the stall", STALL_FROM - 1, false, &[], None),
        ("a second short of it, with a call open: the line says nothing new", STALL_FROM - 1, true, &["execute"], None),
        ("the stall of a turn that ran no tool at all", STALL_FROM, false, &[], Some((true, None))),
        ("and for as long as it goes on", STALL_FROM + 600, false, &[], Some((true, None))),
        ("only reads of every kind", STALL_FROM, false, &["read", "search", "web_search", "fetch", "think"], Some((true, None))),
        ("a call that is open: a build that takes long is no hang", STALL_FROM, true, &["read"], Some((false, Some(TOOL_RUNNING)))),
        ("an open call after twenty minutes", 20 * 60, true, &["execute"], Some((false, Some(TOOL_RUNNING)))),
        ("an open call that has changed files before: what is open is said first", STALL_FROM, true, &["edit"], Some((false, Some(TOOL_RUNNING)))),
        ("an edit", STALL_FROM, false, &["read", "edit"], Some((false, Some(CHANGED)))),
        ("a file that was taken away", STALL_FROM, false, &["delete"], Some((false, Some(CHANGED)))),
        ("a file that was moved", STALL_FROM, false, &["move"], Some((false, Some(CHANGED)))),
        ("a file that was written", STALL_FROM, false, &["write"], Some((false, Some(CHANGED)))),
        ("a command: it may have changed anything", STALL_FROM, false, &["read", "execute"], Some((false, Some(CHANGED)))),
        ("a helper that ran and is over", STALL_FROM, false, &["subagent"], Some((false, Some(CHANGED)))),
        ("a tool that is of no kind that is known", STALL_FROM, false, &["other"], Some((false, Some(CHANGED)))),
        ("a tool that told no kind", STALL_FROM, false, &[""], Some((false, Some(CHANGED)))),
    ];
    for agent in ["Claude Code", "Codex", "omp", "", "an agent without a card"] {
        for (what, secs, call_open, kinds, want) in table {
            let got = stall_for(*secs, *call_open, kinds, agent);
            let Some((offer, why)) = want else {
                assert_eq!(got, None, "{what} ({agent})");
                continue;
            };
            let got = got.unwrap_or_else(|| panic!("{what} ({agent}): the line has something to say"));
            assert_eq!((got.offer, got.why.as_deref()), (*offer, *why), "{what} ({agent})");
            // The words of the silence are today's: the stall of a stream, and none for a call that is open (its own row says what it does).
            let words = if *call_open { None } else { stalled_words(*secs) };
            assert_eq!(got.words, words, "{what} ({agent})");
        }
    }
}

#[test]
fn the_agent_decides_nothing_where_its_card_names_no_longer_silence_and_no_agent_is_offered_the_retry_before_the_stall() {
    // A card may say that its agent thinks for longer stretches without a word (`silent_within_secs`); no card does yet, so every agent is offered the retry at the same moment.
    for agent in ["Claude Code", "Codex", "omp", "Cursor Agent", "", "an agent without a card"] {
        assert_eq!(stall_for(STALL_FROM - 1, false, &[], agent), None, "{agent}");
        assert!(stall_for(STALL_FROM, false, &[], agent).is_some_and(|stall| stall.offer), "{agent}");
    }
}

// ---- the kinds of a turn -----------------------------------------------------------------------------------------------------------

#[test]
fn the_kinds_of_a_turn_are_those_of_its_calls_and_a_command_that_only_looks_is_a_read_or_a_search() {
    let kinds = |after: Vec<Event>| facts_in(&thread_of("Claude", after)).kinds;
    assert_eq!(kinds(vec![]), Vec::<String>::new(), "a turn that ran no tool");
    let reading: Vec<Event> = [ran("a", "src/main.rs", "read"), ran("b", "cat Cargo.toml", "execute"), ran("c", "rg parser src", "execute")].into_iter().flatten().collect();
    assert_eq!(kinds(reading), ["read", "search"], "each kind once, in the order that they came; `cat` and `rg` are what their rows say they are");
    let building: Vec<Event> = [ran("a", "src/main.rs", "read"), ran("b", "cargo test", "execute")].into_iter().flatten().collect();
    assert_eq!(kinds(building), ["read", "execute"], "a command that does more than look is a command");
    let editing: Vec<Event> = [ran("a", "src/main.rs", "read"), ran("b", "src/main.rs", "edit")].into_iter().flatten().collect();
    assert_eq!(kinds(editing), ["read", "edit"]);
    // The to-do list that is kept is no work of the turn, and what an earlier turn did is not this turn's.
    let list: Vec<Event> = ran("t", "Update todos", "other").into_iter().collect();
    assert_eq!(kinds(list), Vec::<String>::new(), "the list is drawn by the plan card");
    let mut log = thread_of("Claude", ran("a", "src/main.rs", "edit").into_iter().chain([Event::Done { how: crate::chat::How::Fine, words: String::new(), secs: 1 }]).collect());
    for event in [
        Event::User { text: "and now the docs".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
    ] {
        log.apply(event);
    }
    assert_eq!(facts_in(&log).kinds, Vec::<String>::new(), "the edit was the turn before");
    // A message that waits to be sent is no part of the turn: what came before it is.
    let mut log = thread_of("Claude", ran("a", "src/main.rs", "edit").into_iter().collect());
    log.apply(Event::User { text: "and the docs too".into(), queued: true, files: Vec::new() });
    assert_eq!(facts_in(&log).kinds, ["edit"]);
}

#[test]
fn the_facts_of_a_turn_say_whether_a_call_is_open_and_whether_it_began_with_a_message_to_say_again() {
    let log = thread_of("Claude", vec![began("c", "cargo test --release", "execute")]);
    let facts = facts_in(&log);
    assert!(facts.call_open && !facts.stream, "a call that goes on is open, and is no stream");
    assert!(facts.said, "the turn began with the person's message");
    let log = thread_of("Claude", ran("c", "cargo test", "execute").into_iter().collect());
    assert!(!facts_in(&log).call_open && facts_in(&log).stream, "a call that ended is not open");
    // A turn that the agent began by itself has no message to say again.
    let mut alone = ChatLog::default();
    for event in [Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }, Event::Started, Event::Working { doing: None, secs: 0 }] {
        alone.apply(event);
    }
    assert!(!facts_in(&alone).said);
}

// ---- the line ----------------------------------------------------------------------------------------------------------------------

#[test]
fn the_line_of_a_stalled_stream_offers_the_press_with_its_words_and_its_stop_and_nothing_before_the_stall() {
    let facts = facts_in(&thread_of("Claude", ran("a", "src/main.rs", "read").into_iter().collect()));
    let before = line_after(&facts, None, STALL_FROM - 1);
    assert!(!before.again && before.why.is_none(), "no offer before the three minutes: {before:?}");
    for secs in [STALL_FROM, STALL_FROM + 90] {
        let line = line_after(&facts, None, secs);
        assert!(line.again, "{secs} s: only reads and no call open: the press is offered: {line:?}");
        assert_eq!((line.quiet, line.stop, line.why), (stalled_words(secs), true, None), "{secs} s: today's words and the Stop stay, and nothing says why not");
    }
}

#[test]
fn where_the_turn_changed_files_the_line_keeps_the_words_and_the_stop_alone_and_says_why() {
    let facts = facts_in(&thread_of("Claude", ran("a", "src/main.rs", "edit").into_iter().collect()));
    let line = line_after(&facts, None, STALL_FROM);
    assert!(!line.again, "{line:?}");
    assert_eq!((line.quiet, line.stop, line.why.as_deref()), (stalled_words(STALL_FROM), true, Some(CHANGED)));
    let facts = facts_in(&thread_of("Codex", ran("a", "cargo build", "execute").into_iter().collect()));
    let line = line_after(&facts, None, STALL_FROM);
    assert!(!line.again && line.why.as_deref() == Some(CHANGED), "a command may have changed anything: {line:?}");
}

#[test]
fn where_a_call_is_open_the_line_says_so_and_has_the_stop_alone_however_long_it_takes() {
    let facts = facts_in(&thread_of("Claude", vec![began("c", "cargo build --release", "execute")]));
    assert_eq!(line_after(&facts, None, STALL_FROM - 1).why, None, "before the stall the line says what it said");
    for secs in [STALL_FROM, 20 * 60] {
        let line = line_after(&facts, None, secs);
        assert!(!line.again, "{secs} s: a long build is never taken for a hang: {line:?}");
        assert_eq!((line.why.as_deref(), line.stop), (Some(TOOL_RUNNING), true), "{secs} s");
        assert_ne!(line.quiet, stalled_words(secs), "{secs} s: it is no stall of the stream");
    }
}

#[test]
fn a_word_of_the_agent_takes_the_offer_and_the_reason_away_and_a_turn_that_is_stopping_or_sent_again_has_none() {
    let facts = facts_in(&thread_of("Claude", ran("a", "src/main.rs", "read").into_iter().collect()));
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&facts), t0, true);
    live.lay(Some(&facts), at(t0, 300), true);
    let stalled = live.lay(Some(&facts), at(t0, 200_000), true).line.expect("the line is up").line;
    assert!(stalled.again, "{stalled:?}");
    let heard = Facts { news: facts.news + 1, ..facts.clone() };
    let line = live.lay(Some(&heard), at(t0, 200_100), true).line.expect("the line is still up").line;
    assert!(!line.again && line.why.is_none(), "the next word of the agent takes the offer away in its frame: {line:?}");
    // A run of pictures has no time to count it on, a turn that is sent again says that, and a Stop that is on its way is not offered another.
    assert!(!line_after(&Facts { steady: true, ..facts.clone() }, None, 400).again);
    assert!(!line_after(&facts, Some(Retrying { attempt: 1, of: 3, left: Some(8) }), 400).again);
    for stopped in [Stopped::Pressed(4), Stopped::Told] {
        let line = line_after(&facts.clone().stopped(stopped), None, 400);
        assert!(!line.again && line.why.is_none(), "{stopped:?}: {line:?}");
    }
    assert!(!line_after(&facts.clone().not_stopped(true), None, 400).again, "a Stop that was not heard has its own button");
}

#[test]
fn a_turn_with_no_message_of_the_persons_to_say_again_is_not_offered_the_retry() {
    let facts = Facts { said: false, ..facts_in(&thread_of("Claude", Vec::new())) };
    let line = line_after(&facts, None, STALL_FROM);
    assert!(!line.again, "{line:?}");
    assert_eq!(line.quiet, stalled_words(STALL_FROM), "the words and the Stop stay");
}
