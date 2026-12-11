//! The budget of each stage of a start, as a guard: the stand-in agent is given the delays that the map of what a person waits for was measured with (`initialize` at 0.3, 1, 3 and 8 seconds, a session
//! that takes two seconds to open, a session of 200 rows that is gone back to, an adapter that never answers) and the marks that the engine's start leaves for the window's clock (`Stage`) are
//! read back: the gap between two marks is the stand-in's own delay for that stage and what the engine adds to it, which is the steps of the test and nothing else (the engine sends the request that
//! comes next in the moment it has the answer, and holds nothing back). A stage that takes more than half again of its budget is a start that got slower, and the test says which stage and by how much.
//! It is a test of logic on the engine's marks and of no look: no picture, no size and no colour.

use super::start_stages::{Watched, at, update};
use super::*;
use crate::acp::engine::SESSION_WITHIN;
use crate::switch_timeline::Stage;

/// What a step of the conversation costs in the test's own time (`Talk::ev` moves the clock by this for each event that it feeds the engine).
const STEP_MS: u64 = 50;

/// What the engine may add to a stage that the stand-in takes its time over: the steps of the test that lie between two marks (the request, the answer, the next request). In the map (nine runs
/// of each delay of the stand-in, from 0.3 s to 8 s) the engine took 1 ms at the median and 2 ms at the 95th percentile to send the request that follows an answer (`load_sent`), and 2 and 3 ms to
/// say that the agent is ready; what the stand-in's own program added to the stage that it waits in was 40 ms at the median and 150 ms at the 95th percentile, which is its start and not the
/// engine's. So this is room for the test's steps and not for the engine.
const ROOM_MS: u64 = 3 * STEP_MS;

/// How much of its budget a stage may take before it is a start that got slower: its budget and half again.
fn most(budget_ms: u64) -> u64 {
    budget_ms + budget_ms / 2
}

/// Whether `took_ms` is over what a stage may take with the budget `budget_ms` (the stand-in's delay for it, and `ROOM_MS`).
fn over_budget(took_ms: u64, budget_ms: u64) -> bool {
    took_ms > most(budget_ms + ROOM_MS)
}

/// One shape of the stand-in's start: what it waits before each answer.
struct Shape {
    name: &'static str,
    /// The adapter's program is running this long after `cursio acp` began.
    spawn_ms: u64,
    /// What it waits before it answers `initialize`.
    initialize_ms: u64,
    /// What it waits before it answers `session/new`, or before the first update of a session that is gone back to.
    session_ms: u64,
    /// The rows that it replays before it answers `session/load`: none for a new session.
    replay: usize,
}

const SHAPES: [Shape; 6] = [
    Shape { name: "initialize at 0.3 s", spawn_ms: 40, initialize_ms: 300, session_ms: 0, replay: 0 },
    Shape { name: "initialize at 1 s", spawn_ms: 40, initialize_ms: 1_000, session_ms: 0, replay: 0 },
    Shape { name: "initialize at 3 s", spawn_ms: 40, initialize_ms: 3_000, session_ms: 0, replay: 0 },
    Shape { name: "initialize at 8 s", spawn_ms: 40, initialize_ms: 8_000, session_ms: 0, replay: 0 },
    Shape { name: "new session after 2 s", spawn_ms: 40, initialize_ms: 300, session_ms: 2_000, replay: 0 },
    Shape { name: "session of 200 rows gone back to, first update after 0.7 s", spawn_ms: 40, initialize_ms: 300, session_ms: 700, replay: 200 },
];

/// The stages of a start of `shape`, each with how long it took and what its budget is (without the room): `(stage gap, took, budget)`.
fn gaps(shape: &Shape) -> Vec<(&'static str, u64, u64)> {
    let back = shape.replay > 0;
    let mut run = Watched::new(if back { Options { resume: Some("sess-9".into()), ..chatty() } } else { chatty() });
    run.stages.spawned(Duration::from_millis(shape.spawn_ms));
    run.start();
    run.after(Duration::from_millis(shape.initialize_ms));
    run.agent_says(Watched::initialize_answer(json!({"loadSession": back})));
    run.after(Duration::from_millis(shape.session_ms));
    if back {
        for n in 0..shape.replay {
            run.agent_says(update("sess-9", n));
        }
        run.agent_says(json!({"jsonrpc": "2.0", "id": 2, "result": {}}));
    } else {
        run.agent_says(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    }
    let gap = |from: Stage, to: Stage| at(&run.marks, to).unwrap_or_else(|| panic!("{to:?} was not noted")).saturating_sub(at(&run.marks, from).unwrap_or_else(|| panic!("{from:?} was not noted")));
    let mut all = vec![
        ("adapter running", gap(Stage::AcpStarted, Stage::AdapterSpawned), shape.spawn_ms),
        ("initialize answered", gap(Stage::AdapterSpawned, Stage::Initialized), shape.initialize_ms),
        ("session asked for", gap(Stage::Initialized, Stage::LoadSent), 0),
    ];
    if back {
        all.push(("first update of the replay", gap(Stage::LoadSent, Stage::FirstUpdate), shape.session_ms));
        all.push(("replay told", gap(Stage::FirstUpdate, Stage::ReplayQuiet), (shape.replay as u64 - 1) * STEP_MS));
        all.push(("agent ready", gap(Stage::ReplayQuiet, Stage::Ready), 0));
    } else {
        all.push(("agent ready", gap(Stage::LoadSent, Stage::Ready), shape.session_ms));
    }
    all
}

#[test]
fn no_stage_of_a_start_takes_more_than_half_again_of_its_budget() {
    let mut slow = Vec::new();
    for shape in &SHAPES {
        for (stage, took, budget) in gaps(shape) {
            if over_budget(took, budget) {
                slow.push(format!("{}: {stage} took {took} ms where its budget is {budget} ms and {ROOM_MS} ms of room (the most is {} ms)", shape.name, most(budget + ROOM_MS)));
            }
        }
    }
    assert!(slow.is_empty(), "a start got slower:\n{}", slow.join("\n"));
}

#[test]
fn the_guard_fails_at_half_again_and_not_before() {
    assert_eq!(most(1_000), 1_500);
    assert!(!over_budget(1_000 + ROOM_MS, 1_000));
    assert!(!over_budget(most(1_000 + ROOM_MS), 1_000), "exactly half again is still inside");
    assert!(over_budget(most(1_000 + ROOM_MS) + 1, 1_000));
    assert!(over_budget(ROOM_MS * 2, 0), "a stage that has no wait of its own may not take more than half again of the room");
    // A start that held a stage back for a second, where the stand-in waited 300 ms, is what the guard is for.
    let held = gaps(&SHAPES[0]).into_iter().find(|(stage, ..)| *stage == "initialize answered").expect("a stage");
    assert!(!over_budget(held.1, held.2), "the real engine is inside: {held:?}");
    assert!(over_budget(held.1 + 1_000, held.2), "a second more is not");
}

#[test]
fn every_stage_of_every_shape_is_noted_in_the_order_of_a_start() {
    for shape in &SHAPES {
        let all = gaps(shape);
        let names: Vec<&str> = all.iter().map(|(stage, ..)| *stage).collect();
        let want: &[&str] = if shape.replay > 0 {
            &["adapter running", "initialize answered", "session asked for", "first update of the replay", "replay told", "agent ready"]
        } else {
            &["adapter running", "initialize answered", "session asked for", "agent ready"]
        };
        assert_eq!(names, want, "{}", shape.name);
    }
}

/// How long, by the clock that the test moves a second at a time as the program's own ticking does, the engine takes to give a start up where nothing answers after `asked`, counted from
/// the moment it was asked: none where it gave no word within `most`.
fn given_up_after(talk: &mut Talk, asked: Duration, most: Duration) -> Option<Duration> {
    while talk.exit.is_none() && talk.now < asked + most {
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
    }
    talk.exit.map(|_| talk.now - asked)
}

#[test]
fn an_adapter_that_never_answers_initialize_is_given_up_on_at_thirty_seconds_and_not_later_than_half_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    let asked = talk.now;
    let gave_up = given_up_after(&mut talk, asked, Duration::from_secs(120)).expect("it gave up");
    assert_eq!(talk.exit, Some(1));
    assert!(gave_up >= Duration::from_secs(30), "not before its time: {gave_up:?}");
    assert!(gave_up.as_millis() as u64 <= most(30_000 + 1_000), "the wait for `initialize` is thirty seconds, and a start that holds on for more is slower: {gave_up:?}");
}

#[test]
fn an_agent_that_never_opens_the_session_is_given_up_on_at_the_wait_for_a_session_and_not_later_than_half_again() {
    let mut talk = Talk::new(chatty());
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentInfo": {"name": "fake"}, "agentCapabilities": {}, "authMethods": []}}));
    assert_eq!(talk.sent_methods(), ["initialize", "session/new"]);
    let asked = talk.now;
    let wait = SESSION_WITHIN;
    let gave_up = given_up_after(&mut talk, asked, wait * 2).expect("it gave up");
    assert_eq!(talk.exit, Some(1));
    assert!(gave_up >= wait, "not before its time: {gave_up:?}");
    assert!(gave_up.as_millis() as u64 <= most(wait.as_millis() as u64 + 1_000), "{gave_up:?} for a wait of {wait:?}");
}
