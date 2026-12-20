//! A Thread that is started with its first message holds its place from the moment its program begins (`Places::for_a_launch`, which `cli::run` asks for before the adapter is put in place and the
//! agent is started, and hands to the engine as `Engine::begins_in`), and not from the moment its engine begins: a computer that is asked in between how many Threads work, and a start that is judged
//! against the limit meanwhile, have to find it. What is pinned here is that the one place is the Thread's through all that can happen between its launch and its first turn (a start that fails, a Stop,
//! a turn that is sent again, an agent that is late, an input that ends, a program that is gone): never counted twice, never kept for a Thread that has nothing to work on, and never lost to the one that asks
//! next. The places are real files in a folder of the test; no agent runs, and the frames are the stand-in's.

use super::*;
use crate::acp::places::{self, Asked, Full, Place, Places};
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

/// `count` other Threads at work: places that are held until the list is dropped (one that is dropped is one that stopped).
fn at_work(dir: &Path, limit: u32, count: usize) -> Vec<Place> {
    (0..count)
        .map(|_| match places::take(dir, limit, false) {
            Asked::Free(place) => place,
            _ => panic!("a place was free for a Thread that is at work"),
        })
        .collect()
}

/// How many places are held in `dir` now, as a computer that is asked how many Threads work says it (`dispatch::real::fit_here`).
fn held(dir: &Path) -> u32 {
    places::held_in(dir).expect("the disk knows locks")
}

/// What a start that asks for a place now is told: that the limit is reached, or `None` where there is room for it (the place that it took is let go of at once).
fn refused(dir: &Path, limit: &Arc<AtomicU32>) -> Option<Full> {
    places_in(dir, limit).ask(false).err()
}

/// A Thread as `cli::run` makes it: its program asks for a place before anything else (`launch_place`), and its engine is handed what it took before it is told to begin (`begins_in`).
fn launched(options: Options, dir: &Path, limit: &Arc<AtomicU32>) -> Talk {
    let places = places_in(dir, limit);
    let claim = crate::acp::cli::launch_place(&options, &places);
    let mut talk = Talk::new(options);
    talk.engine.limit_work_by(places);
    talk.engine.begins_in(claim);
    talk
}

/// A Thread that is started with its first message, and given its name as every start line of Cursio does.
fn starting(prompt: &str) -> Options {
    Options { prompt: Some(prompt.into()), name: Some("fake".into()), ..chatty() }
}

/// What the agent answers to `initialize`, and to the request for its session.
fn initialized() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}})
}

fn session_opened() -> Value {
    json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}})
}

/// Time goes by, as it does between the looks that a message which waits makes, and the engine is told.
fn looks(talk: &mut Talk) {
    talk.later(Duration::from_millis(600));
    talk.ev(Ev::Tick);
}

/// Time goes by and the engine is told, as the clock of the program does while the Thread counts something.
fn passes(talk: &mut Talk, secs: u64) {
    talk.later(Duration::from_secs(secs));
    talk.ev(Ev::Tick);
}

/// The agent ends the last turn that it was asked for, as `reason` says.
fn turn_ends_as(talk: &mut Talk, reason: &str) {
    let id = talk.sent.iter().rev().find(|sent| sent["method"] == "session/prompt").expect("a prompt was sent")["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": reason}}));
}

fn on() -> bool {
    true
}

#[test]
fn a_thread_that_starts_with_its_first_message_is_counted_from_its_launch_and_its_first_turn_takes_no_second_place() {
    let scratch = Scratch::new("launch-counted");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(2);
    let busy = at_work(&dir, 2, 1);
    // The program begins: its agent is not started, its engine has not run, and the computer already says that two Threads work.
    let mut talk = launched(starting("start here"), &dir, &limit);
    assert_eq!(held(&dir), 2, "the Thread that is starting is counted with the one that is at work");
    assert!(talk.engine.holds_a_place());
    // A start that is judged now finds the limit reached, though no turn has begun in the Thread that is starting.
    assert_eq!(refused(&dir, &limit), Some(Full { working: 2, limit: 2 }));
    // Its engine begins and tells the pane that it is at work: the place that it holds is the one that it has.
    talk.ev(Ev::Start);
    assert!(talk.told.iter().any(|told| told.state == Some(AgentState::Working)), "{:?}", talk.told);
    assert_eq!(held(&dir), 2, "no second place for the same Thread");
    // The agent says who it is and opens the session, and the first turn begins in that place: the computer still counts the Thread once.
    talk.hears(initialized());
    assert_eq!(held(&dir), 2);
    talk.hears(session_opened());
    assert_eq!(prompts_sent(&talk), ["start here"]);
    assert_eq!(held(&dir), 2);
    assert_eq!(refused(&dir, &limit), Some(Full { working: 2, limit: 2 }));
    // The turn is over and nothing waits behind it: the place is free for the next start.
    prompt_ends(&mut talk);
    assert!(!talk.engine.holds_a_place());
    assert_eq!(held(&dir), 1);
    assert_eq!(refused(&dir, &limit), None);
    drop(busy);
}

#[test]
fn a_launch_that_finds_every_place_held_takes_none_and_its_first_turn_waits_for_room_as_it_always_did() {
    let scratch = Scratch::new("launch-full");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let busy = at_work(&dir, 1, 1);
    let mut talk = launched(starting("start here"), &dir, &limit);
    assert!(!talk.engine.holds_a_place(), "the limit is kept: no place was free for it");
    assert_eq!(held(&dir), 1, "and the Thread is not counted for a place that it did not take");
    talk.up();
    assert!(prompts_sent(&talk).is_empty() && talk.engine.waits_for_room(), "its first message waits for room");
    assert_eq!(held(&dir), 1);
    // The Thread at work stops: the next look gives the place to the first message, and the computer counts one Thread, not two.
    drop(busy);
    looks(&mut talk);
    assert_eq!(prompts_sent(&talk), ["start here"]);
    assert!(talk.engine.holds_a_place() && !talk.engine.waits_for_room());
    assert_eq!(held(&dir), 1);
    prompt_ends(&mut talk);
    assert_eq!(held(&dir), 0);
}

#[test]
fn with_no_limit_a_launch_asks_nothing_of_the_disk_and_the_thread_begins_as_it_always_did() {
    let scratch = Scratch::new("launch-off");
    let dir = scratch.create().join("places");
    let limit = limit_of(0);
    let mut talk = launched(starting("start here"), &dir, &limit);
    assert!(!talk.engine.holds_a_place());
    talk.up();
    assert_eq!(prompts_sent(&talk), ["start here"]);
    assert!(!dir.exists(), "no place is made while nothing is limited");
}

#[test]
fn a_thread_with_no_words_to_say_takes_no_place_at_its_launch_and_is_not_counted_while_it_rests() {
    let scratch = Scratch::new("launch-quiet");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    for prompt in [None, Some(""), Some("  \n ")] {
        let mut talk = launched(Options { prompt: prompt.map(str::to_string), name: Some("fake".into()), ..chatty() }, &dir, &limit);
        assert!(!talk.engine.holds_a_place(), "{prompt:?}");
        assert_eq!(held(&dir), 0, "{prompt:?}");
        talk.up();
        assert_eq!(held(&dir), 0, "a Thread that rests is no Thread at work: {prompt:?}");
        assert_eq!(refused(&dir, &limit), None, "{prompt:?}");
    }
}

#[test]
fn a_start_that_fails_gives_its_place_back_at_once_whether_the_program_ends_or_stays_for_a_card() {
    let scratch = Scratch::new("launch-failed");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    // The agent cannot start: the program ends, and the place is free while it is on its way out, not only once it is gone.
    let mut talk = launched(starting("check the build"), &dir, &limit);
    assert_eq!(held(&dir), 1);
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32000, "message": "not signed in"}}));
    assert!(talk.exit.is_some(), "the program ends");
    assert!(!talk.engine.holds_a_place());
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
    // A Thread that goes back to a session and is not let stays for the card that offers its ways on: it works on nothing, so it holds no place for as long as the window keeps it.
    let mut staying = launched(Options { resume: Some("sess-9".into()), ..starting("go on") }, &dir, &limit);
    assert_eq!(held(&dir), 1);
    staying.ev(Ev::Start);
    staying.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {"loadSession": true}, "authMethods": []}}));
    assert_eq!(staying.sent_methods(), ["initialize", "session/load"]);
    staying.later(Duration::from_secs(12));
    staying.says(chat::Input::StopWaiting);
    assert_eq!(staying.exit, None, "the program stays for the card");
    assert!(!staying.engine.holds_a_place());
    assert_eq!(held(&dir), 0, "a Thread that only waits for the person to choose is no Thread at work");
    assert_eq!(refused(&dir, &limit), None);
    // A start that ends before its engine is made (the adapter that could not be put in place, a program that could not be run) leaves the place in the hand of `cli::run`, which drops it on its way out.
    let early = crate::acp::cli::launch_place(&starting("never begun"), &places_in(&dir, &limit));
    assert!(early.is_some());
    assert_eq!(held(&dir), 1);
    drop(early);
    assert_eq!(held(&dir), 0);
}

#[test]
fn a_stop_gives_the_place_back_at_once_in_a_start_and_when_the_agent_ends_the_turn_in_a_turn() {
    let scratch = Scratch::new("launch-stop");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    // The person gives the start up: the Thread ends, and the next start finds the place free.
    let mut starting_up = launched(starting("check the build"), &dir, &limit);
    starting_up.ev(Ev::Start);
    passes(&mut starting_up, 12);
    assert_eq!((starting_up.exit, held(&dir)), (None, 1), "twelve seconds is inside the wait, and the Thread is still counted");
    starting_up.says(chat::Input::StopWaiting);
    assert_eq!(starting_up.exit, Some(1));
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
    // The person stops the first turn: it is the agent's word that ends it, and until then the Thread works, and is counted.
    let mut turn = launched(starting("check the build"), &dir, &limit);
    turn.up();
    assert_eq!(prompts_sent(&turn), ["check the build"]);
    turn.says(chat::Input::Cancel);
    assert_eq!(held(&dir), 1, "the turn is not over until the agent says it is");
    assert_eq!(refused(&dir, &limit), Some(Full { working: 1, limit: 1 }));
    turn_ends_as(&mut turn, "cancelled");
    assert!(!turn.engine.holds_a_place());
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
}

#[test]
fn an_agent_that_is_gone_before_it_is_up_or_in_the_middle_of_the_first_turn_gives_the_place_back_at_once() {
    let scratch = Scratch::new("launch-agent-gone");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    // The agent ends before it has said who it is: the program ends with it, and the place is free while the program is on its way out.
    let mut early = launched(starting("check the build"), &dir, &limit);
    early.ev(Ev::Start);
    assert_eq!(held(&dir), 1);
    early.ev(Ev::Gone(Some(1)));
    assert_eq!(early.exit, Some(1));
    assert!(!early.engine.holds_a_place());
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
    // It ends in the middle of the first turn: the turn is over with it, and nothing is held for a Thread that has no agent.
    let mut in_turn = launched(starting("check the build"), &dir, &limit);
    in_turn.up();
    assert_eq!(prompts_sent(&in_turn), ["check the build"]);
    assert_eq!(held(&dir), 1);
    in_turn.ev(Ev::Gone(Some(137)));
    assert_eq!(in_turn.exit, Some(1));
    assert!(!in_turn.engine.holds_a_place());
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
}

#[test]
fn a_first_turn_that_is_sent_again_keeps_the_one_place_through_the_wait_and_the_next_start_is_held_back_meanwhile() {
    let scratch = Scratch::new("launch-retry");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    let mut talk = launched(starting("fix the build"), &dir, &limit);
    talk.engine.tries_again_by(on, None);
    talk.up();
    assert_eq!(prompts_sent(&talk), ["fix the build"]);
    let first = last_id(&talk);
    // The agent fails the turn in a way that may pass: the Thread waits to send it again, and is still at work, in the place that it had from its launch.
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "error": {"code": -32603, "message": "529 overloaded_error: Overloaded"}}));
    assert!(talk.engine.waits_to_retry() && !talk.engine.is_at_rest());
    assert_eq!(held(&dir), 1);
    assert_eq!(refused(&dir, &limit), Some(Full { working: 1, limit: 1 }));
    // Its time comes: the same message goes again, and the computer still counts the Thread once.
    passes(&mut talk, 11);
    assert_eq!(prompts_sent(&talk), ["fix the build", "fix the build"]);
    assert_eq!(held(&dir), 1);
    assert_eq!(refused(&dir, &limit), Some(Full { working: 1, limit: 1 }));
    prompt_ends(&mut talk);
    assert!(!talk.engine.holds_a_place());
    assert_eq!(held(&dir), 0);
}

#[test]
fn a_first_turn_that_is_late_is_counted_while_it_waits_and_a_start_that_never_comes_gives_its_place_back() {
    let scratch = Scratch::new("launch-late");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    // The agent comes up late, inside the time it is given: the Thread is at work, and counted, from its launch to the end of its turn.
    let mut talk = launched(starting("start here"), &dir, &limit);
    talk.ev(Ev::Start);
    passes(&mut talk, 12);
    assert_eq!((talk.exit, held(&dir)), (None, 1));
    assert_eq!(refused(&dir, &limit), Some(Full { working: 1, limit: 1 }));
    talk.hears(initialized());
    passes(&mut talk, 20);
    assert_eq!((talk.exit, held(&dir)), (None, 1), "the session is slow to open, and the Thread is counted meanwhile");
    assert_eq!(refused(&dir, &limit), Some(Full { working: 1, limit: 1 }));
    talk.hears(session_opened());
    assert_eq!(prompts_sent(&talk), ["start here"]);
    assert_eq!(held(&dir), 1);
    prompt_ends(&mut talk);
    assert_eq!(held(&dir), 0);
    // An agent that never answers: the engine gives the start up at its bound, and the place is free for the next.
    let mut silent = launched(starting("start here"), &dir, &limit);
    silent.ev(Ev::Start);
    passes(&mut silent, 31);
    assert_eq!(silent.exit, Some(1));
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
}

#[test]
fn a_thread_whose_input_ends_while_it_starts_works_to_the_end_of_its_turn_and_a_program_that_is_gone_holds_nothing() {
    let scratch = Scratch::new("launch-gone");
    let dir = scratch.create().to_path_buf();
    let limit = limit_of(1);
    // The lines that a Thread reads end while its agent comes up: the Thread is not over, and it is counted, until the turn that it was started with is.
    let mut talk = launched(Options { prompt: Some("start here".into()), name: Some("fake".into()), ..options(false) }, &dir, &limit);
    talk.ev(Ev::Start);
    talk.ev(Ev::InputEnd);
    assert_eq!((talk.exit, held(&dir)), (None, 1));
    talk.hears(initialized());
    talk.hears(session_opened());
    assert_eq!(prompts_sent(&talk), ["start here"]);
    assert_eq!(held(&dir), 1);
    prompt_ends(&mut talk);
    assert_eq!(talk.exit, Some(0), "the turn was the last of its work");
    assert_eq!(held(&dir), 0);
    // The program is gone, as it is when its window is closed or its computer is restarted: what it held is free, whether its first turn had begun or not.
    let before_the_agent = launched(starting("start here"), &dir, &limit);
    assert_eq!(held(&dir), 1);
    drop(before_the_agent);
    assert_eq!(held(&dir), 0);
    let mut in_its_turn = launched(starting("start here"), &dir, &limit);
    in_its_turn.up();
    assert_eq!(held(&dir), 1);
    drop(in_its_turn);
    assert_eq!(held(&dir), 0);
    assert_eq!(refused(&dir, &limit), None);
}

#[test]
fn only_a_message_with_words_in_it_is_work_that_a_launch_takes_a_place_for() {
    let scratch = Scratch::new("launch-words");
    let dir = scratch.create().to_path_buf();
    let places = places_in(&dir, &limit_of(3));
    for (prompt, takes) in [(None, false), (Some(""), false), (Some(" \n\t"), false), (Some("x"), true), (Some("  fix it  "), true)] {
        let options = Options { prompt: prompt.map(str::to_string), ..chatty() };
        let claim = crate::acp::cli::launch_place(&options, &places);
        assert_eq!(claim.is_some(), takes, "{prompt:?}");
        assert_eq!(held(&dir), u32::from(takes), "{prompt:?}");
    }
}
