//! A stream that has told nothing for three minutes is a connection that stalled (b3384; Cursor's detector of a stalled stream waits for 180 seconds of silence and then says so):
//! where only the agent's own stream is at work the line says it, with the Stop beside it, and nothing is stopped for the person. A call that goes on, a helper, a stop on its way and a
//! person that is waited for are no stream, and a long think that has not run out the three minutes is a long think. The data is the log and `Live`, which is told the time and reads no clock.

use super::waits_for_person::thread_of;
use crate::chat::{ChatLog, Event, Retrying};
use crate::chat_ui::live_line::{Facts, Live, QUIET_FROM, STALL_FROM, facts as facts_of_log, quiet_words, stalled_words};
use std::time::{Duration, Instant};

fn at(base: Instant, ms: u64) -> Instant {
    base + Duration::from_millis(ms)
}

fn facts_in(log: &ChatLog) -> Facts {
    Facts { steady: false, stepped: false, ..facts_of_log(log, false, None).expect("the line may stand over a Thread at work") }
}

/// What the line says as the notice of a silence (and whether it has a Stop for it), `secs` seconds after the frame that saw the count of the agent's news as it is now.
fn silence_of(facts: &Facts, tries: Option<Retrying>, secs: u64) -> (Option<String>, bool) {
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay_with(Some(facts), tries, t0, true);
    live.lay_with(Some(facts), tries, at(t0, 300), true);
    let line = live.lay_with(Some(facts), tries, at(t0, secs * 1000), true).line.expect("the line is up").line;
    (line.quiet, line.stop)
}

fn silence_after(log: &ChatLog, secs: u64) -> (Option<String>, bool) {
    silence_of(&facts_in(log), None, secs)
}

fn began(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn thought(text: &str) -> Event {
    Event::Thought { text: text.into() }
}

fn waiting_message() -> Event {
    Event::User { text: "and the docs too".into(), queued: true, files: Vec::new() }
}

/// What a Thread at work can be in, who the agent is, what it told after the message that began the turn, and whether only its own stream is at work then.
fn cases() -> Vec<(&'static str, &'static str, Vec<Event>, bool)> {
    let ended = Event::ToolEnded { id: "c".into(), title: "cargo test".into(), ok: true, details: Vec::new(), stopped: false };
    vec![
        ("a message that nothing has answered", "Claude", vec![], true),
        ("a thought", "Claude", vec![thought("Let me think about the parser.")], true),
        ("an answer that streams", "Claude", vec![Event::Said { text: "Here is the plan".into(), fresh: true }], true),
        ("a call that ended, and the agent that thinks what to do with it", "Claude", vec![began("c", "cargo test", "execute"), ended], true),
        ("a thought with a message that waits under it", "Claude", vec![thought("Let me think."), waiting_message()], true),
        ("a thought that says it waits, said by a card that has no such words", "Claude", vec![thought("**Waiting for your response**")], true),
        ("a call that goes on: a tool that runs for minutes tells what it does", "Claude", vec![began("c", "cargo test --release", "execute")], false),
        ("a call that goes on, with a message that waits under it", "Claude", vec![began("c", "cargo test --release", "execute"), waiting_message()], false),
        ("a helper at work", "Claude", vec![began("h", "Read the parser", "subagent")], false),
        ("the to-do list that is updated", "Claude", vec![began("t", "Update todos", "other")], false),
        ("a compaction of the context", "Claude", vec![Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 0 }], false),
        ("a stop that is on its way", "Claude", vec![Event::Working { doing: Some(crate::chat::CANCELLING.into()), secs: 0 }], false),
        ("a thought that says it waits for the person, said by the card that has those words", "Codex", vec![thought("**Waiting for your response**")], false),
    ]
}

// ---- the red one: the stall is said ------------------------------------------------------------------------------------------------

#[test]
fn a_thought_that_is_the_last_word_and_has_told_nothing_for_three_minutes_is_a_stalled_connection() {
    let log = thread_of("Claude", vec![thought("Let me think about the parser.")]);
    assert_eq!(silence_after(&log, 179), (None, false), "a think of two minutes and more is a think: the line says what it says");
    let (stalled, stop) = silence_after(&log, 180);
    assert!(stalled.is_some(), "three minutes with no word from the stream: the line says so");
    assert!(stop, "and the Stop is beside it, which is the person's to press");
}

// ---- the words ---------------------------------------------------------------------------------------------------------------------

#[test]
fn the_words_of_a_stall_name_the_agent_and_count_the_silence_and_there_are_none_before_three_minutes() {
    assert_eq!(STALL_FROM, 180, "Cursor's detector of a stalled stream waits for three minutes");
    assert_eq!(stalled_words("Claude Code", STALL_FROM - 1), None, "a long think is a long think");
    let said = stalled_words("Claude Code", STALL_FROM).expect("three minutes of silence from a stream are a stall");
    assert!(said.contains("Claude Code"), "the agent is named: {said}");
    assert!(said.contains(&crate::elapsed::took_secs(STALL_FROM)), "and the silence is counted: {said}");
    let later = stalled_words("Claude Code", STALL_FROM + 45).expect("and it goes on");
    assert!(later.contains(&crate::elapsed::took_secs(STALL_FROM + 45)), "the count goes on with it: {later}");
    assert_ne!(Some(said), quiet_words("Claude Code", STALL_FROM), "it is not the notice of a quiet agent, which a long think and a slow tool have as well");
    let nameless = stalled_words("  ", STALL_FROM).expect("an agent that has no card stalls too");
    assert!(nameless.contains(&crate::elapsed::took_secs(STALL_FROM)) && !nameless.contains("  "), "no hole where the name would be: {nameless}");
}

#[test]
fn the_stall_takes_the_place_of_the_notice_of_a_quiet_agent_at_three_minutes_and_not_before() {
    // A message that nothing answered says `Planning next moves`, a verb that the notice of a quiet agent may stand beside from the minute.
    let facts = facts_in(&thread_of("Claude", Vec::new()));
    let agent = facts.agent;
    assert_eq!(silence_of(&facts, None, QUIET_FROM - 1), (None, false), "no notice before the minute");
    for secs in [QUIET_FROM, STALL_FROM - 1] {
        assert_eq!(silence_of(&facts, None, secs), (quiet_words(agent, secs), true), "{secs} s: a quiet agent, with the Stop beside the notice");
    }
    for secs in [STALL_FROM, STALL_FROM + 60] {
        assert_eq!(silence_of(&facts, None, secs), (stalled_words(agent, secs), true), "{secs} s: the stall, with the Stop beside it, and for as long as the silence goes on");
    }
}

// ---- what a stream is --------------------------------------------------------------------------------------------------------------

#[test]
fn only_the_agents_own_stream_is_a_stream() {
    for (what, who, told, stream) in cases() {
        assert_eq!(facts_in(&thread_of(who, told)).stream, stream, "{what}");
    }
}

#[test]
fn what_is_not_a_stream_is_never_said_to_be_a_stalled_connection_however_long_it_takes() {
    for (what, who, told, stream) in cases().into_iter().filter(|case| !case.3) {
        let facts = facts_in(&thread_of(who, told));
        assert!(!stream && !facts.stream, "{what}");
        let (said, _) = silence_of(&facts, None, 20 * 60);
        assert_ne!(said, stalled_words(facts.agent, 20 * 60), "{what}: twenty minutes are no stall of a stream");
    }
}

#[test]
fn the_stalls_of_every_kind_of_stream_are_said() {
    for (what, who, told, stream) in cases().into_iter().filter(|case| case.3) {
        let facts = facts_in(&thread_of(who, told));
        assert!(stream, "{what}");
        let (said, stop) = silence_of(&facts, None, STALL_FROM);
        assert_eq!((said, stop), (stalled_words(facts.agent, STALL_FROM), true), "{what}");
    }
}

// ---- when it is not said -----------------------------------------------------------------------------------------------------------

#[test]
fn a_word_of_the_agent_takes_the_stall_away_in_the_frame_that_hears_it() {
    let facts = facts_in(&thread_of("Claude", vec![thought("Let me think about the parser.")]));
    let (mut live, t0) = (Live::default(), Instant::now());
    live.lay(Some(&facts), t0, true);
    live.lay(Some(&facts), at(t0, 300), true);
    let stalled = live.lay(Some(&facts), at(t0, 200_000), true).line.expect("the line is up").line;
    assert!(stalled.quiet.is_some() && stalled.stop, "three minutes and more of silence: the words and the Stop");
    let heard = Facts { news: facts.news + 1, ..facts };
    let line = live.lay(Some(&heard), at(t0, 200_100), true).line.expect("the line is still up").line;
    assert_eq!((line.quiet, line.stop), (None, false), "the next word of the agent takes both away");
}

#[test]
fn a_run_of_pictures_and_a_turn_that_is_sent_again_say_no_stall() {
    let facts = facts_in(&thread_of("Claude", vec![thought("Let me think about the parser.")]));
    assert_eq!(silence_of(&Facts { steady: true, ..facts.clone() }, None, 400), (None, false), "a run of pictures has no time to count it on");
    let again = Some(Retrying { attempt: 1, of: 3, left: Some(8) });
    assert_eq!(silence_of(&facts, again, 400).0, None, "a turn that is sent again says that, and not that the connection stalled");
}
