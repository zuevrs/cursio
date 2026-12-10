//! The turn that Claude Code's adapter begins by itself says that it is open: with the name `asyncTasks` it opens a task of the kind `turn` ("Claude is working") when the model's cycle begins and ends it with the
//! cycle's result (the frames of a real run are in `captures/claude-background-command.jsonl`). A model that thinks for longer than the quiet between two of its steps has not finished, so the Thread does not say
//! Done in the middle of its thought; a cycle that the adapter has ended is over a quiet after, as any turn of the agent's own is. No real agent runs here.

use super::async_tasks::state;
use super::*;

/// The id that the adapter gives the task of a cycle (a real one is `autonomous-turn-` and a long number).
const CYCLE: &str = "autonomous-turn-S2";

/// A Claude Code Thread that is up with nothing at work, with the names in its `initialize` that make its adapter say its own cycles.
fn up() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["claude-agent-acp".into()], ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "claude-agent-acp", "version": "0.112.0"},
        "agentCapabilities": {"loadSession": true},
        "authMethods": [],
        "_meta": {"jetbrains": {"air": {"version": 1, "capabilities": ["sessionFailure", "asyncTasks", "backgroundSubagents"]}}, "steering": {"supported": true}},
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "s1"}}));
    talk.heard();
    talk
}

/// A cycle that the model begins with no prompt open: the adapter says its task, and the model's first words come after it.
fn cycle_begins(talk: &mut Talk) {
    talk.update(json!({
        "sessionUpdate": "async_task_spawned", "asyncTaskId": CYCLE, "name": "Claude is working", "taskType": "turn",
        "description": "Background command finished", "showInTranscript": false, "canStop": true,
    }));
    talk.update(said("The background command has finished."));
    talk.heard();
}

/// What the agent says at the result of a cycle.
fn usage() -> Value {
    json!({"sessionUpdate": "usage_update", "used": 22430, "size": 200000})
}

/// Lets `by` pass, and the engine is ticked once.
fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

#[test]
fn a_model_that_thinks_for_longer_than_the_quiet_does_not_end_a_turn_that_the_adapter_says_is_open() {
    let mut talk = up();
    cycle_begins(&mut talk);
    assert!(talk.engine.in_own_turn());

    // The model thinks for half a minute and says nothing: the adapter has not said that the cycle ended, so the turn is at work and is not told as done.
    pass(&mut talk, Duration::from_secs(30));
    let told = talk.heard();
    assert!(dones(&told).is_empty(), "the turn is not over while the adapter says that it works: {told:?}");
    assert!(talk.engine.in_own_turn());
    assert_eq!(talk.told.iter().rev().find_map(|told| told.state), Some(AgentState::Working), "the rail still hears that the agent works");

    // It goes on, and at the result the adapter says the usage and ends its task: the turn is over a moment after, with no wait for the quiet.
    talk.update(said(" Here is what it printed."));
    talk.update(usage());
    talk.update(state(CYCLE, "completed", None));
    pass(&mut talk, Duration::from_secs(2));
    let told = talk.heard();
    assert_eq!(dones(&told).len(), 1, "the end of the cycle ends the turn: {told:?}");
    assert!(!talk.engine.in_own_turn());
}

#[test]
fn a_cycle_that_the_adapter_has_ended_is_over_when_the_agent_is_quiet_as_a_turn_of_its_own_was() {
    let mut talk = up();
    cycle_begins(&mut talk);
    talk.update(state(CYCLE, "completed", None));
    pass(&mut talk, Duration::from_secs(5));
    assert!(dones(&talk.heard()).is_empty(), "the quiet is waited for");
    pass(&mut talk, Duration::from_secs(8));
    assert_eq!(dones(&talk.heard()).len(), 1, "and the turn is over a quiet after the last word");
    assert!(!talk.engine.in_own_turn());
}

#[test]
fn a_cycle_that_the_adapter_never_ends_holds_the_turn_for_the_longest_silence_and_no_longer() {
    let mut talk = up();
    cycle_begins(&mut talk);
    pass(&mut talk, Duration::from_secs(590));
    assert!(dones(&talk.heard()).is_empty(), "ten minutes are not yet gone");
    pass(&mut talk, Duration::from_secs(15));
    assert_eq!(dones(&talk.heard()).len(), 1, "a turn is not waited for for ever");
    assert!(!talk.engine.in_own_turn());
}

#[test]
fn the_newest_task_decides_whether_the_turn_is_open_and_an_older_one_that_nobody_ended_holds_no_later_turn() {
    let mut talk = up();
    // A cycle whose task the adapter never ended: the turn it held is over by the longest silence, and its task still runs in the roster.
    cycle_begins(&mut talk);
    pass(&mut talk, Duration::from_secs(605));
    assert_eq!(dones(&talk.heard()).len(), 1);
    // The next cycle has a task of its own, and that one says whether this turn is open: it has ended, so the quiet ends the turn.
    talk.update(json!({"sessionUpdate": "async_task_spawned", "asyncTaskId": "autonomous-turn-S3", "name": "Claude is working", "taskType": "turn", "canStop": true}));
    talk.update(said("Second."));
    assert!(talk.engine.in_own_turn());
    talk.update(state("autonomous-turn-S3", "completed", None));
    pass(&mut talk, Duration::from_secs(13));
    assert_eq!(dones(&talk.heard()).len(), 1, "the older task that still runs does not hold it");
    assert!(!talk.engine.in_own_turn());
}
