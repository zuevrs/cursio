//! What the program tells of its own accord and is no part of the conversation (what the last turn used of the prompt cache, and the seconds, what is fetched and the last line printed of a start that
//! is slow) is kept by it, as the usage is, and told again with the Thread to a window that asks for it. Another window's asking begins the telling with `Reset` for every window, so a window that
//! was there for the word would lose it, and the window that asks would never have it. No program runs: the lines are those of the stand-ins of the tests beside these.

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

const SYNC_LINE: &str = "hermes: preparing dependencies for this data root...";

/// The window that was there takes what the program tells, as the log of a window does.
fn take(talk: &mut Talk, log: &mut chat::ChatLog) {
    for event in talk.heard() {
        log.apply(event);
    }
}

/// Another window asks for the Thread, and the telling goes to the window that was there and to the one that asked. What it told, in order.
fn asked_again(talk: &mut Talk, there: &mut chat::ChatLog, asked: &mut chat::ChatLog) -> Vec<chat::Event> {
    talk.says(chat::Input::Resend);
    let told = talk.heard();
    for event in &told {
        there.apply(event.clone());
        asked.apply(event.clone());
    }
    told
}

/// A Thread of Hermes Agent that has been starting for seven seconds with `line` printed on its error output, and the window that was there for it.
fn starting(line: &str) -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(thread_of(VendorId::Hermes));
    talk.ev(Ev::Start);
    talk.ev(Ev::Log(line.to_string()));
    talk.later(Duration::from_secs(7));
    talk.ev(Ev::Tick);
    let mut there = chat::ChatLog::default();
    take(&mut talk, &mut there);
    (talk, there)
}

fn start_words(told: &[chat::Event]) -> usize {
    told.iter().filter(|event| matches!(event, chat::Event::Preparing { .. } | chat::Event::Fetching { .. } | chat::Event::Printing { .. })).count()
}

#[test]
fn the_seconds_of_a_start_that_goes_on_are_told_again_to_the_window_that_was_there_and_to_the_one_that_asks() {
    let name = VendorId::Hermes.spec().display_name.to_string();
    let (mut talk, mut there) = starting(SYNC_LINE);
    assert_eq!(there.preparing, Some((name.clone(), 7)), "the window that was there has the count");
    let mut asked = chat::ChatLog::default();
    let told = asked_again(&mut talk, &mut there, &mut asked);
    assert_eq!(there.preparing, Some((name.clone(), 7)), "the window that was there did not lose the count to the asking of another: {told:?}");
    assert_eq!(asked.preparing, Some((name, 7)), "the window that asked has the count that the others have: {told:?}");
}

#[test]
fn the_last_line_the_program_printed_while_it_starts_is_told_again_in_the_same_way() {
    let (mut talk, mut there) = starting("Loading plugins");
    assert_eq!(there.printing.as_deref(), Some("Loading plugins"), "the window that was there has the line");
    let mut asked = chat::ChatLog::default();
    let told = asked_again(&mut talk, &mut there, &mut asked);
    assert_eq!(there.printing.as_deref(), Some("Loading plugins"), "the window that was there did not lose the line: {told:?}");
    assert_eq!(asked.printing.as_deref(), Some("Loading plugins"), "the window that asked has it: {told:?}");
}

#[test]
fn a_start_that_is_over_is_told_again_with_none_of_its_words() {
    let (mut talk, mut there) = starting("Loading plugins");
    let mut asked = chat::ChatLog::default();
    assert!(start_words(&asked_again(&mut talk, &mut there, &mut asked)) > 0, "the start goes on, and the telling says so");
    // The agent answers `initialize` and opens its session: the start is over for every window, and no telling again brings it back.
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {
        "protocolVersion": 1, "agentInfo": {"name": "hermes-agent", "version": "0.23.6"}, "agentCapabilities": {"loadSession": true}, "authMethods": [],
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&talk), "result": {"sessionId": "s1"}}));
    take(&mut talk, &mut there);
    assert!(there.preparing.is_none() && there.fetching.is_none() && there.printing.is_none(), "the window that was there ends the start with the answer");
    let (mut there_again, mut asked_late) = (there, chat::ChatLog::default());
    let told = asked_again(&mut talk, &mut there_again, &mut asked_late);
    assert_eq!(start_words(&told), 0, "nothing of the start is told once the agent is up: {told:?}");
    assert!(asked_late.preparing.is_none() && asked_late.printing.is_none());
}

/// The program of Claude Code's adapter as a Thread starts it, and its answer to a prompt as it sends it: the counts of the cache of the turn, tallied over its requests.
fn claude() -> Options {
    Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], ..chatty() }
}

fn answer(read: u64, written: u64) -> Value {
    json!({"stopReason": "end_turn", "usage": {"inputTokens": 12, "outputTokens": 640, "cachedReadTokens": read, "cachedWriteTokens": written, "totalTokens": 42_396}})
}

/// A turn that was said and ended with `result`, in the Thread of the window that was there.
fn turn(talk: &mut Talk, there: &mut chat::ChatLog, result: Value) {
    talk.says(chat::Input::Say { text: "go".into(), files: Vec::new() });
    take(talk, there);
    let prompt = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": result}));
    take(talk, there);
}

#[test]
fn what_the_last_turn_used_of_the_cache_is_told_again_to_the_window_that_was_there_and_to_the_one_that_asks() {
    let mut talk = Talk::new(claude());
    talk.up();
    let mut there = chat::ChatLog::default();
    take(&mut talk, &mut there);
    assert_eq!(there.cache, None, "no turn has been lived yet");
    turn(&mut talk, &mut there, answer(40_210, 1_534));
    let first = chat::CacheUsed { read: Some(40_210), written: Some(1_534), input: Some(12), kept_secs: None };
    assert_eq!(there.cache, Some(first), "the window that was there for the turn has what it used");
    let mut asked = chat::ChatLog::default();
    let told = asked_again(&mut talk, &mut there, &mut asked);
    assert_eq!(there.cache, Some(first), "the window that was there did not lose it to the asking of another: {told:?}");
    assert_eq!(asked.cache, Some(first), "the window that asked shows what the first one shows: {told:?}");
    // The next turn says its own, and a window that asks after it is told that and not the turn before.
    turn(&mut talk, &mut there, answer(500, 9));
    let second = chat::CacheUsed { read: Some(500), written: Some(9), input: Some(12), kept_secs: None };
    let mut late = chat::ChatLog::default();
    let mut other = chat::ChatLog::default();
    asked_again(&mut talk, &mut other, &mut late);
    assert_eq!(late.cache, Some(second), "the newest turn's numbers");
    assert_eq!(there.cache, Some(second));
}

#[test]
fn a_program_that_has_lived_no_turn_tells_no_cache_to_a_window_that_asks() {
    let mut talk = Talk::new(claude());
    talk.up();
    let mut there = chat::ChatLog::default();
    take(&mut talk, &mut there);
    let mut asked = chat::ChatLog::default();
    let told = asked_again(&mut talk, &mut there, &mut asked);
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Cache { .. })), "{told:?}");
    assert_eq!((there.cache, asked.cache), (None, None));
}
