//! The AIR extensions of the two bridges that Cursio starts (`claude-agent-acp`, `codex-acp`; `acp::air`, `build317_air_extensions_first`).
//!
//! A bridge that is told in `initialize` that the client takes its extensions says more: the goal of the session, what the person writes next, a typed record of a
//! failure, the value it recommends for a setting, the numbers of a compaction. Each is read by its exact key, an agent with no such bridge is told nothing and its request
//! is what it was, and a value that is not well made reads as none. A stand-in agent is a list of messages, never a real one.

use super::*;

const CLAUDE: &str = "claude-agent-acp";
const CODEX: &str = "codex-acp";

/// What Claude Code's bridge says of itself in `initialize`: its goal takes `set` and `clear`.
fn claude_air() -> Value {
    json!({"version": 1, "capabilities": ["sessionFailure", "recommendedValue", "contextCompaction"], "goal": {"version": 1, "controlMethod": "_session/goal", "actions": ["set", "clear"]}})
}

/// What Codex's says: its goal takes all four.
fn codex_air() -> Value {
    json!({"version": 1, "capabilities": ["sessionFailure", "recommendedValue"], "goal": {"version": 1, "controlMethod": "_session/goal", "actions": ["set", "pause", "resume", "clear"]}})
}

fn started(program: &str) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into()], ..chatty() });
    talk.ev(Ev::Start);
    talk
}

/// A Thread of `program` that is up, with the answers of the bridge: `air` is what its `initialize` says of its extensions and `session` is what `session/new` answers.
fn bridge_with(program: &str, air: Value, session: Value, prompt: Option<&str>) -> Talk {
    let mut talk = Talk::new(Options { command: vec![program.into()], prompt: prompt.map(str::to_string), ..chatty() });
    talk.ev(Ev::Start);
    talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": program, "version": "1"},
        "agentCapabilities": {},
        "authMethods": [],
        "_meta": {"jetbrains": {"air": air}},
    }}));
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": session}));
    talk
}

/// `bridge_with` for a Thread that is asked nothing: what it told while it came up is let go of.
fn bridge(program: &str, air: Value) -> Talk {
    let mut talk = bridge_with(program, air, json!({"sessionId": "s1"}), None);
    talk.heard();
    talk
}

/// What a window made of what it was told, as it keeps it.
fn log_of(events: Vec<chat::Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in events {
        log.apply(event);
    }
    log
}

fn info(meta: Value) -> Value {
    json!({"sessionUpdate": "session_info_update", "_meta": meta})
}

fn goal_update(goal: Value) -> Value {
    info(json!({"jetbrains": {"air": {"goal": goal}}}))
}

fn suggestion_update(list: Value) -> Value {
    info(json!({"promptSuggestions": {"suggestions": list}}))
}

fn failure_meta(id: &str, revision: u64, severity: &str, title: &str) -> Value {
    json!({"jetbrains": {"air": {"sessionFailure": {
        "id": id, "revision": revision, "category": "limit", "severity": severity, "title": title, "details": "resets at 5pm", "actions": ["retry", "login", "teleport", "retry"],
    }}}})
}

fn goal_told(told: &[chat::Event]) -> Option<Option<chat::Goal>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Goal { goal } => Some(goal.clone()),
        _ => None,
    })
}

fn suggestion_told(told: &[chat::Event]) -> Option<Option<String>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Suggestion { text } => Some(text.clone()),
        _ => None,
    })
}

// ---- item 1: what is said in `initialize`

#[test]
fn the_two_bridges_are_told_which_extensions_the_thread_takes() {
    for program in [CLAUDE, CODEX] {
        let talk = started(program);
        assert_eq!(talk.sent[0]["method"], "initialize");
        // Mended to the new fact: Claude Code's card names `backgroundSubagents` besides, for its adapter then answers a prompt at the turn's result while a helper goes on
        // (`claude_background_helpers.rs`); Codex's list is as it was.
        let named = if program == CLAUDE {
            json!(["sessionFailure", "recommendedValue", "asyncTasks", "diffPatch", "backgroundSubagents"])
        } else {
            json!(["sessionFailure", "recommendedValue", "asyncTasks", "diffPatch"])
        };
        assert_eq!(
            talk.sent[0]["params"]["clientCapabilities"]["_meta"]["jetbrains"],
            // b2482 (the NEW fact): `asyncTasks` is named too, for the roster reads its frames (`async_tasks.rs`); the first two are as they were.
            // b2200 (the NEW fact): `diffPatch` is named too, for the card of a change reads the exact patch of it (`diff_patch.rs`); the three before it are as they were.
            json!({"air": {"version": 1, "capabilities": named}}),
            "{program}: only what something in the Thread reads"
        );
        // What was said before stays as it was beside it.
        assert_eq!(talk.sent[0]["params"]["clientCapabilities"]["_meta"]["parameterizedModelPicker"], json!(true));
    }
}

#[test]
fn an_agent_with_no_such_bridge_is_told_nothing_of_them_and_its_request_is_what_it_was() {
    let cards: Vec<&'static crate::vendors::VendorSpec> = crate::vendors::all().iter().map(|id| id.spec()).collect();
    let (with, without): (Vec<&'static crate::vendors::VendorSpec>, Vec<&'static crate::vendors::VendorSpec>) =
        cards.into_iter().partition(|card| !card.air.is_empty());
    assert_eq!(with.len(), 2, "two agents have a bridge with these extensions");
    // Mended to the new fact (the card of Droid): the cards are ten, and the card of Droid has no bridge of this kind.
    // Mended to the new fact: Hermes Agent is the eleventh card and has no bridge of this kind either, so the agents that are told nothing are nine, not eight.
    // Mended to the new fact: Antigravity is the twelfth card and has no such bridge either, so the ones that are told nothing are ten.
    // Mended to the new fact (the card of Devin CLI): the thirteenth card has no such bridge either, so none is told anything of the eleven.
    assert_eq!(without.len(), 11, "the other eleven are told nothing");
    for card in without {
        let talk = started(card.binaries[0]);
        let line = talk.sent[0].to_string();
        assert!(!line.contains("jetbrains") && !line.contains("\"air\""), "{}: {line}", card.display_name);
        let meta = talk.sent[0]["params"]["clientCapabilities"]["_meta"].as_object().expect("the meta that was always said");
        for key in meta.keys() {
            assert!(["parameterizedModelPicker", "subagents", "terminal-auth"].contains(&key.as_str()), "{}: a key that was not said before: {key}", card.display_name);
        }
    }
}

#[test]
fn only_codex_is_told_that_the_thread_takes_the_output_of_a_command_as_it_is_printed() {
    // SEEN on `codex-acp` 2.12.1 and 2.13.0 (the adapter alone, one `echo`): told the AIR extensions and not this key, it sends the row of a command with no output anywhere.
    let said = |program: &str| started(program).sent[0]["params"]["clientCapabilities"]["_meta"]["terminal_output_delta"].clone();
    assert_eq!(said(CODEX), json!(true), "Codex's adapter has no other channel for the output of a command");
    // Claude Code's rows carry their output already and its list is as it was; no other card says the key either, so every request but Codex's is what it was.
    assert_eq!(said(CLAUDE), Value::Null, "Claude Code is told nothing more");
    for card in crate::vendors::all().iter().map(|id| id.spec()).filter(|card| card.key != "codex") {
        assert_eq!(said(card.binaries[0]), Value::Null, "{}: a key that was not said before", card.display_name);
    }
}

#[test]
fn a_command_of_codex_whose_update_holds_only_the_streamed_output_and_the_exit_is_a_finished_row_with_its_text() {
    // The wire of `codex-acp` 2.13.0 when told that the client takes the output (one `echo`): the call opens with the id of its terminal and no output, and its one update says completed with the
    // output and the exit together, each in an object that names the terminal. No `content` and no `rawOutput` anywhere in it.
    let mut talk = bridge(CODEX, codex_air());
    talk.update(json!({
        "sessionUpdate": "tool_call", "toolCallId": "call_x", "title": "echo HELLO-ROW-OUT", "kind": "execute", "status": "in_progress",
        "content": [{"type": "terminal", "terminalId": "call_x"}],
        "_meta": {"terminal_info": {"cwd": "/work/project", "terminal_id": "call_x"}}
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "call_x", "status": "completed",
        "_meta": {
            "terminal_output_delta": {"data": "HELLO-ROW-OUT\n", "terminal_id": "call_x"},
            "terminal_exit": {"exit_code": 0, "signal": null, "terminal_id": "call_x"}
        }
    }));
    let events = talk.heard();
    assert!(
        events.iter().any(|event| matches!(event, chat::Event::ToolEnded { id, ok: true, details, .. } if id == "call_x" && details.contains(&Detail::Output("HELLO-ROW-OUT".into())))),
        "the row of the command ends with its output: {events:?}"
    );
}

#[test]
fn what_the_agent_says_of_its_goal_is_kept_for_the_session_and_only_what_cursio_speaks() {
    let talk = bridge(CLAUDE, claude_air());
    assert_eq!(talk.engine.air.capabilities, ["sessionFailure", "recommendedValue", "contextCompaction"]);
    assert!(talk.engine.air.takes_goal("set") && talk.engine.air.takes_goal("clear"), "{:?}", talk.engine.air);
    assert!(!talk.engine.air.takes_goal("pause") && !talk.engine.air.takes_goal("resume"), "Claude Code lists no pause: no button for it");
    let talk = bridge(CODEX, codex_air());
    assert!(["set", "pause", "resume", "clear"].iter().all(|action| talk.engine.air.takes_goal(action)), "{:?}", talk.engine.air);
    // Nothing said, a goal that is no object, a method that is not Cursio's, an action that Cursio does not send, a list that is none: no action is taken.
    let none = [
        ("null", Value::Null),
        ("no goal", json!({"capabilities": []})),
        ("a goal that is no object", json!({"goal": 3})),
        ("another method", json!({"goal": {"controlMethod": "other/goal", "actions": ["set", "clear"]}})),
        ("an action Cursio does not send", json!({"goal": {"controlMethod": "_session/goal", "actions": ["teleport", 7, null]}})),
        ("a list that is none", json!({"goal": {"controlMethod": "_session/goal", "actions": "clear"}})),
        ("capabilities that are no list", json!({"capabilities": "x"})),
    ];
    for (how, air) in none {
        let talk = bridge(CODEX, air);
        assert!(["set", "pause", "resume", "clear"].iter().all(|action| !talk.engine.air.takes_goal(action)), "{how}: {:?}", talk.engine.air);
    }
}

// ---- item 2: the goal of the session

#[test]
fn a_goal_snapshot_is_the_goal_of_the_session_and_null_takes_it_away() {
    let mut talk = bridge(CODEX, codex_air());
    talk.update(goal_update(json!({"objective": "ship the release", "status": "active", "tokenBudget": 50_000, "tokensUsed": 12_400, "timeUsedSeconds": 80})));
    let goal = goal_told(&talk.heard()).flatten().expect("the goal is told");
    assert_eq!((goal.objective.as_str(), goal.status.as_str()), ("ship the release", "active"));
    assert_eq!((goal.token_budget, goal.tokens_used, goal.time_used_seconds), (Some(50_000), Some(12_400), Some(80)));
    assert_eq!(goal.actions, Some(["set", "pause", "resume", "clear"].map(String::from).to_vec()), "the actions that the agent listed stand with it");
    assert_eq!(goal.rail_words(), "Goal (active \u{b7} 12.4k / 50k \u{b7} 1m 20s): ship the release");
    // The five statuses are all read, and null takes it away.
    for status in ["active", "paused", "blocked", "limited", "complete"] {
        talk.update(goal_update(json!({"objective": "ship", "status": status})));
        assert_eq!(goal_told(&talk.heard()).flatten().map(|goal| goal.status), Some(status.to_string()));
    }
    talk.update(goal_update(Value::Null));
    assert_eq!(goal_told(&talk.heard()), Some(None), "null clears");
}

#[test]
fn a_goal_that_is_not_well_made_is_not_read() {
    let mut talk = bridge(CODEX, codex_air());
    let bad = [
        ("a string", json!("ship")),
        ("a list", json!([1, 2])),
        ("no objective", json!({"status": "active"})),
        ("a blank objective", json!({"objective": "  ", "status": "active"})),
        ("an objective that is no text", json!({"objective": 3, "status": "active"})),
        ("no status", json!({"objective": "ship"})),
        ("a status that is none of the five", json!({"objective": "ship", "status": "running"})),
        ("a status that is no text", json!({"objective": "ship", "status": true})),
    ];
    for (how, goal) in bad {
        talk.update(goal_update(goal));
        assert_eq!(goal_told(&talk.heard()), None, "{how}: the window keeps what it had");
    }
    // A number that is not a whole count is no number: the goal is read without it.
    talk.update(goal_update(json!({"objective": "ship", "status": "active", "tokenBudget": -5, "tokensUsed": "many", "timeUsedSeconds": 1.5})));
    let goal = goal_told(&talk.heard()).flatten().expect("a goal with no numbers");
    assert_eq!((goal.token_budget, goal.tokens_used, goal.time_used_seconds), (None, None, None));
}

#[test]
fn a_goal_is_state_of_the_session_and_no_work_of_the_turn() {
    let mut talk = bridge_with(CODEX, codex_air(), json!({"sessionId": "s1"}), Some("go"));
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    talk.update(goal_update(json!({"objective": "ship the release", "status": "active"})));
    let log = log_of(talk.heard());
    let goal = log.goal.as_ref().expect("the goal is held");
    assert!(goal.is_session_state() && !goal.goes_on(), "an active goal of the session is not work that goes on: {goal:?}");
    assert!(log.working.is_none(), "the live line and Stop do not follow the goal");
    assert_eq!(talk.told.last().map(|told| told.state), Some(Some(crate::wire::AgentState::Done)), "the rail says the agent is done, not at work");
}

#[test]
fn pause_resume_and_clear_go_to_the_agent_by_its_own_method_and_only_those_it_listed() {
    let mut talk = bridge(CODEX, codex_air());
    talk.update(goal_update(json!({"objective": "ship", "status": "active"})));
    for (op, action) in [("pause", "pause"), ("resume", "resume"), ("drop", "clear")] {
        let before = talk.sent.len();
        talk.says(chat::Input::Goal { op: op.into(), objective: None });
        assert_eq!(talk.sent.len(), before + 1, "{op}: one request");
        assert_eq!(talk.sent[before]["method"], "_session/goal", "{op}");
        assert_eq!(talk.sent[before]["params"], json!({"sessionId": "s1", "action": action}), "{op}");
    }
    // Claude Code lists `set` and `clear`: a press of a button that is not drawn sends nothing, and `clear` goes.
    let mut talk = bridge(CLAUDE, claude_air());
    talk.update(goal_update(json!({"objective": "ship", "status": "active"})));
    for op in ["pause", "resume"] {
        let before = talk.sent.len();
        talk.says(chat::Input::Goal { op: op.into(), objective: None });
        assert_eq!(talk.sent.len(), before, "{op}: the agent did not list it");
    }
    let before = talk.sent.len();
    talk.says(chat::Input::Goal { op: "drop".into(), objective: None });
    assert_eq!(talk.sent[before]["params"], json!({"sessionId": "s1", "action": "clear"}));
    // Nothing is changed before the agent says it: the goal is the one it told.
    assert!(goal_told(&talk.heard()).flatten().is_some_and(|goal| goal.status == "active"));
}

#[test]
fn a_goal_that_is_not_the_agents_own_goes_the_way_it_always_went() {
    // omp's goal is no goal of the session: it is work that goes on, it has the three buttons it always had, and `_session/goal` is not asked of it.
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(json!({"sessionUpdate": "goal_updated", "goal": {"id": "g1", "objective": "ship it", "status": "active"}}));
    let goal = goal_told(&talk.heard()).flatten().expect("omp's goal is told");
    assert!(goal.actions.is_none() && !goal.is_session_state() && goal.goes_on(), "{goal:?}");
    assert!(["pause", "resume", "drop"].iter().all(|action| goal.takes(action)), "three buttons, as it always had");
    let before = talk.sent.len();
    talk.says(chat::Input::Goal { op: "pause".into(), objective: None });
    assert!(talk.sent[before..].iter().all(|line| line["method"] != "_session/goal"), "{:?}", &talk.sent[before..]);
}

#[test]
fn a_refused_action_on_the_goal_says_so_once_in_the_agents_words() {
    let mut talk = bridge(CODEX, codex_air());
    talk.update(goal_update(json!({"objective": "ship", "status": "active"})));
    talk.heard();
    talk.says(chat::Input::Goal { op: "pause".into(), objective: None });
    let id = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "No goal to pause"}}));
    let said = notes(&talk.heard());
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].1 && said[0].0.contains("did not pause the goal: No goal to pause"), "{said:?}");
    // An answer that took it says nothing: the new state comes as an update of its own.
    talk.says(chat::Input::Goal { op: "resume".into(), objective: None });
    let id = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {}}));
    assert!(notes(&talk.heard()).is_empty());
}

// ---- item 3: what the person writes next

#[test]
fn the_first_prediction_that_is_not_blank_is_told_and_an_empty_list_takes_it_back() {
    let mut talk = bridge(CLAUDE, claude_air());
    talk.update(suggestion_update(json!([{"text": "   "}, {"text": "run the tests\n  again"}, {"text": "other"}])));
    assert_eq!(suggestion_told(&talk.heard()), Some(Some("run the tests again".into())), "the first that is not blank, as one line");
    talk.update(suggestion_update(json!([{"text": "run the tests again"}])));
    assert_eq!(suggestion_told(&talk.heard()), None, "the window is told what changed");
    talk.update(suggestion_update(json!([])));
    assert_eq!(suggestion_told(&talk.heard()), Some(None), "the agent takes it back");
    talk.update(suggestion_update(json!([])));
    assert_eq!(suggestion_told(&talk.heard()), None);
    // What is not a list says nothing of it.
    talk.update(suggestion_update(json!("run the tests")));
    talk.update(info(json!({"promptSuggestions": 3})));
    talk.update(info(json!({"promptSuggestions": {"suggestions": null}})));
    assert_eq!(suggestion_told(&talk.heard()), None);
}

#[test]
fn a_message_that_is_sent_spends_the_prediction_and_nothing_is_ever_sent_by_itself() {
    let mut talk = bridge(CODEX, codex_air());
    talk.update(suggestion_update(json!([{"text": "commit it"}])));
    assert_eq!(suggestion_told(&talk.heard()), Some(Some("commit it".into())));
    let before = talk.sent.len();
    assert_eq!(talk.sent.iter().filter(|line| line["method"] == "session/prompt").count(), 0, "the prediction alone sends no prompt");
    talk.says(chat::Input::Say { text: "something else".into(), files: Vec::new() });
    assert_eq!(suggestion_told(&talk.heard()), Some(None), "a new prompt clears it");
    assert_eq!(prompts_sent(&talk), ["something else"], "only what the person said went");
    assert!(talk.sent.len() > before);
    // The prediction works for a window as an item of the log's: its seq is when it was told.
    let mut log = log_of(vec![chat::Event::Suggestion { text: Some("commit it".into()) }]);
    assert_eq!(log.suggestion.as_ref().map(|(_, text)| text.as_str()), Some("commit it"));
    log.apply(chat::Event::Suggestion { text: None });
    assert!(log.suggestion.is_none());
}

// ---- item 4: a failure as one entry

#[test]
fn a_failure_record_is_one_entry_for_its_id_and_only_a_higher_revision_takes_its_place() {
    let mut talk = bridge(CLAUDE, claude_air());
    talk.update(info(failure_meta("inc-1", 1, "warning", "Usage limit reached")));
    talk.update(info(failure_meta("inc-1", 1, "warning", "the same revision, other words")));
    talk.update(info(failure_meta("inc-1", 0, "warning", "a revision that is none")));
    talk.update(info(failure_meta("inc-1", 2, "error", "Back in 3 hours")));
    talk.update(info(failure_meta("inc-1", 1, "warning", "a lower one after")));
    talk.update(info(failure_meta("inc-2", 1, "warning", "Another incident")));
    let log = log_of(talk.heard());
    let rows: Vec<&chat::Failure> = log
        .items
        .iter()
        .filter_map(|item| match item {
            chat::Item::Failure(failure) => Some(failure),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 2, "one row for each id: {rows:?}");
    assert_eq!((rows[0].id.as_str(), rows[0].revision, rows[0].title.as_str()), ("inc-1", 2, "Back in 3 hours"));
    assert!(rows[0].error && rows[0].kind == chat::FailureKind::Limit, "{:?}", rows[0]);
    assert_eq!(rows[0].details, "resets at 5pm");
    assert_eq!(rows[0].actions, [chat::FailureAction::Retry, chat::FailureAction::Login], "the ways that the window can run, in the agent's order, each once: none made up");
    assert_eq!(rows[1].title, "Another incident");
}

#[test]
fn a_record_of_a_failure_that_is_not_well_made_is_not_read() {
    let mut talk = bridge(CLAUDE, claude_air());
    let record = |edit: &dyn Fn(&mut Value)| {
        let mut meta = failure_meta("inc-1", 1, "warning", "Usage limit reached");
        edit(&mut meta["jetbrains"]["air"]["sessionFailure"]);
        meta
    };
    let bad: Vec<(&str, Value)> = vec![
        ("no id", record(&|r| drop(r.as_object_mut().unwrap().remove("id")))),
        ("a blank id", record(&|r| r["id"] = json!("  "))),
        ("no revision", record(&|r| drop(r.as_object_mut().unwrap().remove("revision")))),
        ("a revision that is not whole", record(&|r| r["revision"] = json!(1.5))),
        ("a severity that is neither", record(&|r| r["severity"] = json!("fatal"))),
        ("no title", record(&|r| drop(r.as_object_mut().unwrap().remove("title")))),
        ("a blank title", record(&|r| r["title"] = json!("   "))),
        ("a record that is no object", json!({"jetbrains": {"air": {"sessionFailure": "it broke"}}})),
    ];
    for (how, meta) in bad {
        talk.update(info(meta));
        assert!(log_of(talk.heard()).items.iter().all(|item| !matches!(item, chat::Item::Failure(_))), "{how}: no row");
    }
    // A category that is none of the five is `unknown`, and a record with no ways out has none.
    talk.update(info(record(&|r| {
        r["category"] = json!("weather");
        r["actions"] = json!([]);
        drop(r.as_object_mut().unwrap().remove("details"));
    })));
    let log = log_of(talk.heard());
    let Some(chat::Item::Failure(failure)) = log.items.iter().find(|item| matches!(item, chat::Item::Failure(_))) else { panic!("a row") };
    assert_eq!((failure.kind, failure.actions.len(), failure.details.as_str()), (chat::FailureKind::Unknown, 0, ""));
}

#[test]
fn the_record_that_comes_with_the_end_of_a_turn_is_read_and_a_warning_does_not_end_one() {
    let mut talk = bridge_with(CODEX, codex_air(), json!({"sessionId": "s1"}), Some("go"));
    // The turn is on (the prompt is request 3); a warning in the middle of it is a row, and the turn goes on.
    talk.update(info(failure_meta("inc-1", 1, "warning", "Connection is slow")));
    let log = log_of(talk.heard());
    assert!(log.items.iter().any(|item| matches!(item, chat::Item::Failure(failure) if !failure.error)), "{:?}", log.items);
    assert_eq!(talk.exit, None);
    // The answer to the prompt carries the record of the failure that ended it: the row is there before the turn's end.
    let mut meta = failure_meta("inc-2", 1, "error", "Request was refused");
    meta["jetbrains"]["air"]["sessionFailure"]["category"] = json!("request");
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn", "_meta": meta}}));
    let told = talk.heard();
    let at_failure = told.iter().position(|event| matches!(event, chat::Event::Failure { .. })).expect("the record is told");
    let at_end = told.iter().position(|event| matches!(event, chat::Event::Done { .. })).expect("the turn is over");
    assert!(at_failure < at_end, "{told:?}");
}

// ---- item 5: the value that the agent recommends

fn select(id: &str, current: &str, values: &[&str], recommended: Option<&str>) -> Value {
    let options: Vec<Value> = values.iter().map(|value| json!({"value": value, "name": value.to_uppercase()})).collect();
    let mut option = json!({"id": id, "name": id, "type": "select", "currentValue": current, "options": options});
    if let Some(recommended) = recommended {
        option["_meta"] = json!({"jetbrains": {"air": {"recommendedValue": recommended}}});
    }
    option
}

fn recommended_told(told: &[chat::Event]) -> Option<Vec<(String, String)>> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Recommended { values } => Some(values.clone()),
        _ => None,
    })
}

#[test]
fn the_recommended_value_is_told_where_it_names_a_value_of_the_option() {
    let session = json!({"sessionId": "s1", "configOptions": [
        select("model", "sonnet", &["sonnet", "opus"], Some("opus")),
        // A value that the option does not list is nobody's recommendation.
        select("effort", "high", &["low", "high"], Some("turbo")),
        select("mode", "default", &["default", "plan"], None),
    ]});
    let mut talk = bridge_with(CLAUDE, claude_air(), session, None);
    let told = talk.heard();
    assert_eq!(recommended_told(&told), Some(vec![("model".to_string(), "opus".to_string())]), "{told:?}");
    // A snapshot of the options that says the same tells nothing again; one that takes the recommendation away does.
    let options = |recommended: Option<&str>| json!({"sessionUpdate": "config_option_update", "configOptions": [select("model", "sonnet", &["sonnet", "opus"], recommended)]});
    talk.update(options(Some("opus")));
    assert_eq!(recommended_told(&talk.heard()), None);
    talk.update(options(None));
    assert_eq!(recommended_told(&talk.heard()), Some(Vec::new()));
}

// ---- item 6: the numbers of a compaction

fn compaction(status: &str, said: Value) -> Value {
    json!({"sessionUpdate": "compaction_update", "compactionId": "c1", "status": status, "_meta": {"jetbrains": {"air": {"contextCompaction": said}}}})
}

/// What a Thread of `program` says in its rows when the agent reports `update`.
fn compacted(program: &str, update: Value) -> Vec<(String, bool)> {
    let mut talk = bridge(program, if program == CLAUDE { claude_air() } else { codex_air() });
    talk.update(update);
    notes(&talk.heard())
}

#[test]
fn a_compaction_that_says_its_numbers_says_them_and_one_that_does_not_is_what_it_was() {
    let said = json!({"version": 1, "trigger": "automatic", "preTokens": 84_000, "postTokens": 22_000, "durationMs": 4_100});
    assert_eq!(compacted(CLAUDE, compaction("completed", said)), [("compacted: 84k \u{2192} 22k tokens".to_string(), false)]);
    // Codex says only `version`: the row is the one the engine wrote before.
    assert_eq!(compacted(CODEX, compaction("completed", json!({"version": 1}))), [("Context compacted".to_string(), false)]);
    // Another version, numbers that are not numbers, and a record that is none: no numbers.
    for said in [json!({"version": 2, "preTokens": 84_000, "postTokens": 22_000}), json!({"version": 1, "preTokens": "lots", "postTokens": -1}), json!("x")] {
        assert_eq!(compacted(CLAUDE, compaction("completed", said.clone())), [("Context compacted".to_string(), false)], "{said}");
    }
    // omp's own words for the same are read first, as they were.
    let omp = json!({"sessionUpdate": "compaction_update", "status": "completed", "tokensBefore": 84_000, "tokensAfter": 22_000});
    assert_eq!(compacted(CLAUDE, omp), [("compacted: 84k -> 22k".to_string(), false)]);
}

#[test]
fn a_failed_compaction_says_the_reason_that_the_agent_put_in_its_record_when_it_gave_none_besides() {
    let failed = compaction("failed", json!({"version": 1, "error": "the model refused the summary"}));
    assert_eq!(compacted(CLAUDE, failed), [("Context compaction failed: the model refused the summary".to_string(), true)]);
    // The reason that the update itself gives is the one that is said.
    let mut own = compaction("failed", json!({"version": 1, "error": "the record's words"}));
    own["message"] = json!("the update's words");
    assert_eq!(compacted(CLAUDE, own), [("Context compaction failed: the update's words".to_string(), true)]);
}
