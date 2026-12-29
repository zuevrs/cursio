//! The card that lists its models in its answer to `initialize` (`ModelList::Initialize`, Grok CLI): how it is planned, when it is asked, and the read through a program that stands in for
//! the agent and is asked `initialize` and nothing else. No real agent runs.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

fn words(line: &[&str]) -> Vec<String> {
    line.iter().map(|word| word.to_string()).collect()
}

fn grok() -> &'static VendorSpec {
    crate::vendors::by_key("grok").expect("grok is a card").spec()
}

/// Grok's card with another key and the way to read that the test names, so that no test of the store shares a key with the agents' own cards.
fn card_of(key: &'static str, how: ModelList) -> &'static VendorSpec {
    let mut spec = *grok();
    spec.key = key;
    spec.model_list = how;
    Box::leak(Box::new(spec))
}

#[test]
fn groks_card_reads_its_models_from_initialize_and_needs_the_line_that_starts_it() {
    let start = words(&["grok", "agent", "stdio"]);
    assert_eq!(plan(grok(), &start), Plan::Initialize { command: start.clone(), within: ONE_SHOT_WITHIN });
    assert!(matches!(plan(grok(), &[]), Plan::Nothing { .. }), "an agent that cannot be started has no tab, and nothing to ask");
}

#[test]
fn the_cards_that_list_their_models_in_initialize_are_the_ones_whose_answer_was_recorded_to_have_them() {
    // The slice is a decision about where an agent says its models: a card does not take this way without a recorded answer of the agent behind it.
    let listing: Vec<&str> = crate::vendors::all().iter().filter(|vendor| vendor.spec().model_list == ModelList::Initialize).map(|vendor| vendor.spec().key).collect();
    assert_eq!(listing, ["grok"]);
}

#[test]
fn a_read_from_initialize_makes_no_session_so_it_is_asked_again_behind_an_old_list_and_is_not_asked_for_an_agent_that_cannot_start() {
    let spec = card_of("probe-initialize-ages", ModelList::Initialize);
    assert!(ask(spec, "Grok CLI", "grok agent stdio", Some(Duration::ZERO), Vec::new()).is_none(), "a list of this run is known");
    assert!(ask(spec, "Grok CLI", "grok agent stdio", Some(STALE_AFTER - Duration::from_secs(1)), Vec::new()).is_none(), "a list that is not a week old is known");
    let job = ask(spec, "Grok CLI", "grok agent stdio", Some(STALE_AFTER), Vec::new());
    assert!(job.is_some(), "a week is old: the list is shown at once and asked again behind it, which a read that leaves a session in the agent's history is never");
    assert!(reading(spec.key));
    drop(job);
    let nowhere = card_of("probe-initialize-no-line", ModelList::Initialize);
    assert!(ask(nowhere, "Grok CLI", "", None, Vec::new()).is_none(), "an agent that cannot start is not asked");
    assert!(!reading(nowhere.key));
}

/// What the stand-in says to `initialize`: one line, with the models in `_meta.modelState`.
#[cfg(unix)]
const ANSWER: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{},"_meta":{"modelState":{"currentModelId":"grok-4.7","availableModels":[{"modelId":"grok-4.7","name":"Grok 4.7"},{"modelId":"grok-code-fast","name":"Grok Code Fast"}]}}}}"#;

#[cfg(unix)]
#[test]
fn the_plan_reads_a_program_that_lists_its_models_in_initialize_and_asks_it_for_no_session() {
    let scratch = Scratch::new("probe-read-initialize");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let body = format!("read -r init\nprintf '%s\\n' \"$init\" >> '{log}'\nprintf '%s\\n' '{ANSWER}'\nwhile read -r more; do printf '%s\\n' \"$more\" >> '{log}'; done\n", log = log.display());
    let command = crate::testkit::agent_program::staged(dir, "agent.sh", &body);
    let plan = Plan::Initialize { command, within: Duration::from_secs(20) };
    let read = read_in(&plan, "Grok CLI", &[], None);
    assert_eq!(read, Ok(vec![("grok-4.7".to_string(), "Grok 4.7".to_string()), ("grok-code-fast".to_string(), "Grok Code Fast".to_string())]));
    let told: Vec<String> = std::fs::read_to_string(&log).unwrap_or_default().lines().filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok()).filter_map(|line| line["method"].as_str().map(str::to_string)).collect();
    assert_eq!(told, ["initialize"], "no session was made: nothing was left in the agent's own history");
}

#[cfg(unix)]
#[test]
fn an_answer_with_no_models_in_it_is_no_list_and_a_job_that_read_none_says_why() {
    let scratch = Scratch::new("probe-read-initialize-none");
    let dir = scratch.create();
    let answer = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentCapabilities":{}}}"#;
    let command = crate::testkit::agent_program::staged(dir, "agent.sh", &format!("read -r init\nprintf '%s\\n' '{answer}'\nsleep 1\n"));
    let plan = Plan::Initialize { command, within: Duration::from_secs(20) };
    let why = read_in(&plan, "Grok CLI", &[], None).expect_err("no model");
    assert_eq!(why, "the agent's first answer lists no model");
}
