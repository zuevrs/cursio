//! A turn that finds every place held waits for room (`engine/room.rs`, `places.rs`): the person set how many Threads may work at once
//! (`max_working_threads`), and a message past the limit waits in its Thread's queue and begins when a Thread stops. The other Threads are places that a
//! test holds (a lock on a file is the same whoever holds it), and the limit is a number that a test changes, as the settings file does for a Thread that runs.

use super::*;
use crate::acp::places::{self, Asked, Place, Places};
use crate::testkit::scratch::Scratch;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// The limit as the settings file says it for the next turn: `0` is no limit.
fn limit_of(most: u32) -> Arc<AtomicU32> {
    Arc::new(AtomicU32::new(most))
}

fn places_in(dir: &Path, limit: &Arc<AtomicU32>) -> Places {
    let limit = Arc::clone(limit);
    Places::new(dir.to_path_buf(), move || Some(limit.load(Ordering::Relaxed)).filter(|most| *most > 0))
}

/// A Thread, up and ready, whose turns take places in `dir` as many as `limit` says.
fn thread(dir: &Path, limit: &Arc<AtomicU32>) -> Talk {
    let mut talk = Talk::new(chatty());
    talk.engine.limit_work_by(places_in(dir, limit));
    talk.up();
    talk.heard();
    talk
}

/// `count` other Threads at work: places that are held until the list is dropped (one that is dropped is one that stopped).
fn at_work(dir: &Path, limit: u32, count: usize) -> Vec<Place> {
    (0..count)
        .map(|_| match places::take(dir, limit, false) {
            Asked::Free(place) => place,
            _ => panic!("a place was free for a Thread that is at work"),
        })
        .collect()
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: vec![] });
}

/// Time goes by, as it does between the looks that a message which waits makes, and the engine is told.
fn looks(talk: &mut Talk) {
    talk.later(Duration::from_millis(600));
    talk.ev(Ev::Tick);
}

/// What the window was told of the wait, in order: how many work and how many may, or `None` where nothing waits any more.
fn waits(told: &[chat::Event]) -> Vec<Option<(u32, u32)>> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::WorkWait { wait } => Some(wait.map(|wait| (wait.working, wait.limit))),
            _ => None,
        })
        .collect()
}

fn worked_since(talk: &Talk, from: usize) -> bool {
    talk.told[from..].iter().any(|told| told.state == Some(AgentState::Working))
}

#[test]
fn a_message_past_the_limit_waits_in_the_queue_and_begins_when_a_thread_stops() {
    let scratch = Scratch::new("room-waits");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(2);
    let mut busy = at_work(&dir, 2, 2);
    let mut talk = thread(&dir, &limit);
    let before = talk.told.len();
    say(&mut talk, "write the notes");
    let told = talk.heard();
    // It is shown as a message that waits, in the Thread's own queue, and the agent was sent nothing.
    assert!(told.contains(&chat::Event::User { text: "write the notes".into(), queued: true, files: vec![] }), "{told:?}");
    assert_eq!(talk.engine.queued_words(), ["write the notes"]);
    assert!(prompts_sent(&talk).is_empty(), "{:?}", talk.sent_methods());
    // The window is told what it waits for: two work, and two may.
    assert_eq!(waits(&told), [Some((2, 2))], "{told:?}");
    // The Thread is no Thread at work: no turn began and nothing says that one ended, the program says no state of it, and it is at rest.
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Started | chat::Event::Working { .. } | chat::Event::Done { .. } | chat::Event::Over)), "{told:?}");
    assert!(talk.told[before..].iter().all(|told| told.state.is_none()), "no state is told of a Thread that waits: {:?}", &talk.told[before..]);
    assert!(talk.engine.rests() && talk.engine.waits_for_room() && !talk.engine.holds_a_place());
    // Looks that find the places held again change nothing, and say nothing again.
    looks(&mut talk);
    looks(&mut talk);
    let told = talk.heard();
    assert!(waits(&told).is_empty() && !told.iter().any(|event| matches!(event, chat::Event::Started | chat::Event::User { .. })), "{told:?}");
    assert!(prompts_sent(&talk).is_empty());
    // One of the Threads at work stops: the next look begins the message.
    drop(busy.pop());
    looks(&mut talk);
    assert_eq!(prompts_sent(&talk), ["write the notes"]);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::Started), "{told:?}");
    assert_eq!(waits(&told), [None], "it waits no more, and the window is told so: {told:?}");
    assert!(talk.engine.queued_words().is_empty() && !talk.engine.waits_for_room() && talk.engine.holds_a_place());
    assert!(worked_since(&talk, before), "now the Thread works");
}

#[test]
fn with_no_limit_a_turn_begins_as_it_always_did_and_nothing_is_asked_of_the_disk() {
    let scratch = Scratch::new("room-off");
    let dir = scratch.create().join("places");
    let limit = limit_of(0);
    let mut talk = thread(&dir, &limit);
    say(&mut talk, "one");
    assert_eq!(prompts_sent(&talk), ["one"]);
    let told = talk.heard();
    assert!(waits(&told).is_empty() && told.contains(&chat::Event::Started), "{told:?}");
    assert!(!dir.exists(), "no place is made while nothing is limited");
    assert!(!talk.engine.holds_a_place() && !talk.engine.waits_for_room());
}

#[test]
fn a_turn_holds_its_place_until_it_is_over_and_the_messages_behind_it_go_on_at_once_in_that_place() {
    let scratch = Scratch::new("room-chain");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let (mut first, mut second) = (thread(&dir, &limit), thread(&dir, &limit));
    say(&mut first, "first");
    say(&mut first, "and then this");
    say(&mut second, "second");
    assert_eq!(prompts_sent(&first), ["first"]);
    assert!(prompts_sent(&second).is_empty() && second.engine.waits_for_room());
    assert!(first.engine.holds_a_place());
    // The first turn is over: the message that waited behind it goes on at once, and the other Thread finds the place held again.
    prompt_ends(&mut first);
    assert_eq!(prompts_sent(&first), ["first", "and then this"]);
    looks(&mut second);
    assert!(prompts_sent(&second).is_empty(), "the Thread that has more to do is the one that works");
    // That one is over too, and nothing waits behind it: the place is let go of, and the other Thread's message goes.
    prompt_ends(&mut first);
    assert!(!first.engine.holds_a_place(), "a Thread at rest holds no place");
    looks(&mut second);
    assert_eq!(prompts_sent(&second), ["second"]);
}

#[test]
fn the_window_is_told_how_many_work_only_when_that_moves_and_a_window_that_comes_late_is_told_it_too() {
    let scratch = Scratch::new("room-told");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(3);
    let busy = at_work(&dir, 3, 3);
    let mut talk = thread(&dir, &limit);
    say(&mut talk, "go");
    assert_eq!(waits(&talk.heard()), [Some((3, 3))]);
    looks(&mut talk);
    assert!(waits(&talk.heard()).is_empty(), "the same numbers are not told again");
    // The limit is lowered below what is at work: the window is told, once, how it stands.
    limit.store(2, Ordering::Relaxed);
    looks(&mut talk);
    assert_eq!(waits(&talk.heard()), [Some((3, 2))]);
    // A window that comes later asks for all that was said, and is told what the message waits for.
    talk.says(chat::Input::Resend);
    assert_eq!(waits(&talk.heard()), [Some((3, 2))]);
    // The limit is lifted in the settings: the message goes at the next look, with the Threads at work still at work.
    limit.store(0, Ordering::Relaxed);
    looks(&mut talk);
    let told = talk.heard();
    assert_eq!(waits(&told), [None], "{told:?}");
    assert_eq!(prompts_sent(&talk), ["go"]);
    // A window that comes later is told nothing of a wait that is over.
    talk.says(chat::Input::Resend);
    assert!(waits(&talk.heard()).is_empty());
    drop(busy);
}

#[test]
fn send_now_on_a_message_that_waits_sends_it_whatever_the_limit_says_and_the_others_count_it() {
    let scratch = Scratch::new("room-now");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let busy = at_work(&dir, 1, 1);
    let mut talk = thread(&dir, &limit);
    say(&mut talk, "urgent");
    assert!(prompts_sent(&talk).is_empty());
    talk.says(chat::Input::SendNow { at: 0, text: "urgent".into() });
    assert_eq!(prompts_sent(&talk), ["urgent"], "the person's word goes at once");
    assert_eq!(waits(&talk.heard()).last(), Some(&None));
    assert!(talk.engine.holds_a_place());
    // It is counted for as long as it works: a Thread that asks after it finds two at work, with the limit at one, and waits.
    let mut next = thread(&dir, &limit);
    say(&mut next, "next");
    assert_eq!(waits(&next.heard()), [Some((2, 1))]);
    // The Thread that held the place of the limit stops, and the one that went beyond is still at work: nothing is let in yet.
    drop(busy);
    looks(&mut next);
    assert!(prompts_sent(&next).is_empty());
    prompt_ends(&mut talk);
    looks(&mut next);
    assert_eq!(prompts_sent(&next), ["next"]);
}

#[test]
fn a_stop_gives_back_what_waits_for_room_and_ends_the_wait() {
    let scratch = Scratch::new("room-stop");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let busy = at_work(&dir, 1, 1);
    let mut talk = thread(&dir, &limit);
    let before = talk.told.len();
    say(&mut talk, "mine");
    talk.heard();
    talk.says(chat::Input::Cancel);
    let told = talk.heard();
    assert!(told.contains(&chat::Event::QueueDropped { part: None, texts: vec!["mine".into()], files: vec![] }), "{told:?}");
    assert_eq!(waits(&told), [None]);
    assert!(talk.engine.queued_words().is_empty() && !talk.engine.waits_for_room());
    // Nothing goes when a place is free: the message is back in the field.
    drop(busy);
    looks(&mut talk);
    assert!(prompts_sent(&talk).is_empty() && !worked_since(&talk, before));
}

#[test]
fn a_message_that_is_taken_back_leaves_the_wait_to_the_next_and_the_last_one_ends_it() {
    let scratch = Scratch::new("room-back");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let busy = at_work(&dir, 1, 1);
    let mut talk = thread(&dir, &limit);
    say(&mut talk, "one");
    say(&mut talk, "two");
    assert_eq!(talk.engine.queued_words(), ["one", "two"], "a message that comes while one waits waits behind it");
    talk.heard();
    talk.says(chat::Input::Unqueue { at: 0, text: "one".into() });
    looks(&mut talk);
    assert!(talk.engine.waits_for_room(), "the next message waits for the same room");
    assert!(waits(&talk.heard()).is_empty());
    talk.says(chat::Input::Unqueue { at: 0, text: "two".into() });
    looks(&mut talk);
    assert_eq!(waits(&talk.heard()), [None], "nothing waits, and the window is told");
    assert!(!talk.engine.waits_for_room());
    drop(busy);
}

#[test]
fn the_first_prompt_of_a_thread_waits_too_and_the_pane_is_not_told_that_it_works() {
    let scratch = Scratch::new("room-first");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let busy = at_work(&dir, 1, 1);
    let mut talk = Talk::new(Options { prompt: Some("start here".into()), ..chatty() });
    talk.engine.limit_work_by(places_in(&dir, &limit));
    talk.up();
    let told = talk.heard();
    assert!(told.contains(&chat::Event::User { text: "start here".into(), queued: true, files: vec![] }), "{told:?}");
    assert_eq!(waits(&told), [Some((1, 1))]);
    // A Thread that holds its first message is told to the pane as at work from its start (`tell_first_prompt`), and a Manager that waits for it
    // would read a Thread that sits still as stalled: one that has no room to work in tells no state.
    assert!(prompts_sent(&talk).is_empty() && !worked_since(&talk, 0), "{:?}", talk.told);
    drop(busy);
    looks(&mut talk);
    assert_eq!(prompts_sent(&talk), ["start here"]);
    assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Working) && told.task.as_deref() == Some("start here")), "{:?}", talk.told);
}

#[test]
fn a_first_prompt_that_finds_room_holds_it_from_the_start_and_the_others_count_it_while_the_agent_comes_up() {
    let scratch = Scratch::new("room-first-free");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let mut talk = Talk::new(Options { prompt: Some("start here".into()), ..chatty() });
    talk.engine.limit_work_by(places_in(&dir, &limit));
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}}));
    assert!(talk.engine.holds_a_place(), "a Thread that holds its first message is at work from its start");
    assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Working)), "{:?}", talk.told);
    let mut other = thread(&dir, &limit);
    say(&mut other, "me too");
    assert!(prompts_sent(&other).is_empty() && other.engine.waits_for_room(), "the one that is starting counts");
    // The session opens and the first turn begins in the place that it holds: the other Thread goes on waiting until that turn is over.
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    assert_eq!(prompts_sent(&talk), ["start here"]);
    looks(&mut other);
    assert!(prompts_sent(&other).is_empty());
    prompt_ends(&mut talk);
    assert!(!talk.engine.holds_a_place());
    looks(&mut other);
    assert_eq!(prompts_sent(&other), ["me too"]);
}
