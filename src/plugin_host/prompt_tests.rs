//! The question that a plugin asks a person (`ui.input`, `ui.pick`, b2918), as the engine keeps it: one open at a time in the whole host, the six reasons, the timeout, the plugin's own clock that stops
//! while it waits, and the question that goes with its plugin. A stand-in plugin is the lines that a process writes to its output, fed to the engine as its reader gives them (as the other tests of
//! the engine do); no program is started and no window is asked: what the engine asks of the windows is the effect that it returns.

use super::pictures_tests::{answers, running_demo, running_demo_with, said};
use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptReason, PromptSpec};
use crate::testkit::scratch::Scratch;

/// The questions that the effects ask the windows: (plugin, number, spec).
fn opened(effects: &[EngineEffect]) -> Vec<(&str, u64, &PromptSpec)> {
    effects.iter().filter_map(|effect| match effect { EngineEffect::PromptOpen { plugin, number, spec } => Some((plugin.as_str(), *number, spec)), _ => None }).collect()
}

/// The questions that the effects tell the windows to close.
fn closed(effects: &[EngineEffect]) -> Vec<u64> {
    effects.iter().filter_map(|effect| match effect { EngineEffect::PromptClose { number } => Some(*number), _ => None }).collect()
}

/// An answer line as (id, code of its error, its result).
fn response(line: &str) -> (Value, Option<String>, Option<Value>) {
    match RpcFrame::parse_line(line) {
        Ok(RpcFrame::Response(response)) => (response.id, response.error.map(|error| error.code), response.result),
        other => panic!("not a response: {other:?}"),
    }
}

/// The one line that the plugin was sent, read.
fn the_answer(effects: &[EngineEffect]) -> (Value, Option<String>, Option<Value>) {
    let lines = answers(effects);
    assert_eq!(lines.len(), 1, "the plugin is sent one line: {effects:?}");
    response(&lines[0])
}

/// The plugin has said hello: one that was still at its `init` would be failed at two seconds, long before a question times out.
fn hello(engine: &mut Engine, plugin: &str, now: Instant) {
    let run = engine.slots[plugin].run_id.expect("it runs");
    engine.on_stdout_line(plugin, run, &json!({ "jsonrpc": "2.0", "id": 1, "result": { "protocol": 1 } }).to_string(), now);
    assert!(engine.slots[plugin].init_deadline.is_none());
}

/// `running_demo` after its plugin has said hello.
fn greeted_demo(name: &str, t0: Instant) -> (Engine, Scratch) {
    let (mut engine, scratch) = running_demo(name, t0);
    hello(&mut engine, "demo", t0);
    (engine, scratch)
}

fn input(engine: &mut Engine, params: Value, now: Instant) -> Vec<EngineEffect> {
    said(engine, "ui.input", params, now)
}

fn pick(engine: &mut Engine, params: Value, now: Instant) -> Vec<EngineEffect> {
    said(engine, "ui.pick", params, now)
}

/// An engine with two plugins that run, `demo` (its first run) and `other` (its second), and the same declared by neither: only the line they say is different.
fn two_running(name: &str, t0: Instant) -> (Engine, Scratch) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let data = root.join("data");
    std::fs::create_dir_all(&data).expect("the engine's folder");
    let mut engine = Engine::new(Budgets::default(), data, None, false);
    let mut approvals = ApprovalStore::default();
    let mut found = Vec::new();
    for id in ["demo", "other"] {
        let dir = root.join(id);
        std::fs::create_dir_all(&dir).expect("the plugin's folder");
        let manifest = parse_manifest(&format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n"), id).expect("a manifest");
        found.push(DiscoveredPlugin { id: id.to_string(), dir, manifest_sha256: Some("sha1".to_string()), run_sha256: None, manifest: Ok(manifest) });
        approvals.approve(id, "sha1", "cli", 1);
    }
    engine.sync(found, &HashSet::from(["demo".to_string(), "other".to_string()]), &approvals, &BTreeMap::new(), t0);
    assert!(engine.slots.values().all(|slot| slot.status == PluginStatus::Running && slot.run_id.is_some()), "both run");
    hello(&mut engine, "demo", t0);
    hello(&mut engine, "other", t0);
    (engine, scratch)
}

/// A line of `other`'s (its run is the second) to the engine.
fn other_said(engine: &mut Engine, method: &str, params: Value, now: Instant) -> Vec<EngineEffect> {
    let run = engine.slots["other"].run_id.expect("it runs");
    let line = json!({ "jsonrpc": "2.0", "id": 8, "method": method, "params": params }).to_string();
    engine.on_stdout_line("other", run, &line, now).0
}

#[test]
fn a_question_is_asked_of_the_windows_and_the_plugin_waits_with_no_answer_yet() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-open", t0);
    let effects = input(&mut engine, json!({ "title": "Name the branch", "placeholder": "feature/", "value": "wip", "confirm": "Create" }), t0);
    let asked = opened(&effects);
    assert_eq!(asked.len(), 1, "{effects:?}");
    let (plugin, number, spec) = asked[0];
    assert_eq!((plugin, number), ("demo", 1));
    assert_eq!((spec.title.as_str(), spec.placeholder.as_str(), spec.value.as_str(), spec.confirm.as_str(), spec.timeout), ("Name the branch", "feature/", "wip", "Create", 300));
    assert!(answers(&effects).is_empty(), "the plugin is answered when a person has: {effects:?}");
    assert!(engine.prompt_is_open() && engine.open_prompt(1).is_some());
    assert_eq!(engine.slots["demo"].prompt.as_ref().map(|open| open.rpc.clone()), Some(json!(5)), "the answer will be the response to the request that asked");
}

#[test]
fn the_answer_of_a_window_is_the_response_to_the_request_with_what_was_typed_and_closes_nothing_else() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-text", t0);
    input(&mut engine, json!({ "title": "Name?" }), t0);
    let done = engine.prompt_answered(1, &PromptAnswer::Text { value: "main".into() }, t0 + Duration::from_secs(9));
    let (id, error, result) = the_answer(&done);
    assert_eq!((id, error, result), (json!(5), None, Some(json!({ "value": "main" }))));
    assert!(closed(&done).is_empty(), "the server closed the other windows when it took this answer");
    assert!(!engine.prompt_is_open(), "the question is over");
    // The same question can be asked again, and is a new number.
    let again = input(&mut engine, json!({ "title": "Again?" }), t0 + Duration::from_secs(10));
    assert_eq!(opened(&again).first().map(|(_, number, _)| *number), Some(2));
}

#[test]
fn a_pick_answers_with_the_ids_that_were_offered_and_never_one_that_was_not() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-pick", t0);
    pick(&mut engine, json!({ "title": "Which?", "items": [{ "id": "a", "title": "A" }, "b"], "multiple": true, "allow_other": true }), t0);
    let done = engine.prompt_answered(1, &PromptAnswer::Picked { ids: vec!["ghost".into(), "b".into(), "a".into()], text: Some("mine".into()) }, t0);
    let (_, error, result) = the_answer(&done);
    assert_eq!((error, result), (None, Some(json!({ "ids": ["b", "a"], "text": "mine" }))));
}

#[test]
fn a_question_that_the_person_closes_is_answered_cancelled_and_a_second_answer_is_nothing() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-cancel", t0);
    input(&mut engine, json!({ "title": "Name?" }), t0);
    let done = engine.prompt_answered(1, &PromptAnswer::Cancelled, t0);
    let (_, error, result) = the_answer(&done);
    assert_eq!((error.as_deref(), result), (Some("cancelled"), None));
    assert!(engine.prompt_answered(1, &PromptAnswer::Text { value: "late".into() }, t0).is_empty(), "the question was over: a late answer is not given to anyone");
    assert!(engine.prompt_answered(77, &PromptAnswer::Cancelled, t0).is_empty(), "nor one for a question that was never asked");
}

#[test]
fn an_answer_that_does_not_fit_the_question_is_answered_failed() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-failed", t0);
    pick(&mut engine, json!({ "title": "Which?", "items": ["a"] }), t0);
    let done = engine.prompt_answered(1, &PromptAnswer::Text { value: "a".into() }, t0);
    assert_eq!(the_answer(&done).1.as_deref(), Some("failed"), "a window that answers a list with a line is not the one that was asked");
}

#[test]
fn a_question_gives_up_at_its_deadline_with_timeout_and_the_windows_are_told_to_close_it() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-timeout", t0);
    input(&mut engine, json!({ "title": "Name?" }), t0);
    assert_eq!(engine.next_due(t0), Some(t0 + Duration::from_secs(300)), "the engine wakes for the question's own deadline: five minutes when none was given");
    assert!(engine.tick(t0 + Duration::from_secs(299)).is_empty(), "nothing happens before it");
    let over = engine.tick(t0 + Duration::from_secs(300));
    assert_eq!(the_answer(&over).1.as_deref(), Some("timeout"));
    assert_eq!(closed(&over), [1], "the windows close it");
    assert!(!engine.prompt_is_open());
    assert!(engine.tick(t0 + Duration::from_secs(301)).is_empty(), "and it is over once");
    // A timeout of the plugin's own is the one that counts, and an hour is the most.
    input(&mut engine, json!({ "title": "Quick?", "timeout": 20 }), t0 + Duration::from_secs(400));
    assert_eq!(engine.next_due(t0), Some(t0 + Duration::from_secs(420)));
    engine.prompt_answered(2, &PromptAnswer::Cancelled, t0 + Duration::from_secs(401));
    input(&mut engine, json!({ "title": "Long?", "timeout": 999_999 }), t0 + Duration::from_secs(500));
    assert_eq!(engine.next_due(t0), Some(t0 + Duration::from_secs(500 + 3600)));
}

#[test]
fn a_second_question_while_one_is_open_is_answered_busy_whoever_asks_and_the_first_is_left_open() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = two_running("prompt-busy", t0);
    assert_eq!(opened(&said(&mut engine, "ui.input", json!({ "title": "First?" }), t0)).len(), 1);
    // The same plugin asks again before it is answered, and so does the other one.
    let again = said(&mut engine, "ui.input", json!({ "title": "Second?" }), t0);
    assert!(opened(&again).is_empty(), "{again:?}");
    assert_eq!(the_answer(&again).1.as_deref(), Some("busy"));
    let other = other_said(&mut engine, "ui.pick", json!({ "title": "Third?", "items": ["x"] }), t0);
    assert!(opened(&other).is_empty(), "{other:?}");
    let (id, error, _) = the_answer(&other);
    assert_eq!((id, error.as_deref()), (json!(8), Some("busy")), "it is answered by the id of its own request");
    assert!(engine.open_prompt(1).is_some(), "the question that was open stays open");
    // Once it is answered the other plugin may ask.
    engine.prompt_answered(1, &PromptAnswer::Cancelled, t0);
    assert_eq!(opened(&other_said(&mut engine, "ui.pick", json!({ "title": "Third?", "items": ["x"] }), t0)).len(), 1);
}

#[test]
fn a_question_that_nobody_can_be_asked_is_answered_with_the_reason_at_once_and_is_not_left_open() {
    let t0 = Instant::now();
    for (reason, word) in [(PromptReason::NoClient, "no_client"), (PromptReason::Unsupported, "unsupported")] {
        let (mut engine, _scratch) = greeted_demo("prompt-unasked", t0);
        input(&mut engine, json!({ "title": "Name?" }), t0);
        let done = engine.prompt_unasked(1, reason, t0);
        assert_eq!(the_answer(&done).1.as_deref(), Some(word));
        assert!(!engine.prompt_is_open(), "{word}: the next question is not busy");
        assert_eq!(opened(&input(&mut engine, json!({ "title": "Again?" }), t0)).len(), 1, "{word}");
    }
}

#[test]
fn a_plugin_that_stops_takes_its_question_with_it_and_the_windows_are_told() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-stops", t0);
    input(&mut engine, json!({ "title": "Name?" }), t0);
    let failed = engine.fail_plugin("demo", 1, "boom", true, t0 + Duration::from_secs(1));
    assert_eq!(closed(&failed), [1], "{failed:?}");
    assert!(!engine.prompt_is_open());
    assert!(engine.prompt_answered(1, &PromptAnswer::Text { value: "late".into() }, t0 + Duration::from_secs(2)).is_empty(), "no one is left to be answered");
}

#[test]
fn a_question_with_a_parameter_that_is_wrong_is_bad_params_and_opens_nothing_and_a_notification_asks_nothing() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-bad", t0);
    for (method, params, word) in [("ui.pick", json!({ "title": "t" }), "items"), ("ui.input", json!({}), "title"), ("ui.input", json!({ "title": "t", "timeout": "soon" }), "timeout")] {
        let effects = said(&mut engine, method, params, t0);
        assert!(opened(&effects).is_empty());
        let line = answers(&effects).into_iter().next().expect("it is answered");
        assert!(response(&line).1.as_deref() == Some("bad_params") && line.contains(word), "{method}: {line}");
    }
    assert!(!engine.prompt_is_open());
    // With no id there is nothing for the answer to be the response to.
    let notification = json!({ "jsonrpc": "2.0", "method": "ui.input", "params": { "title": "t" } }).to_string();
    let effects = engine.on_stdout_line("demo", 1, &notification, t0).0;
    assert!(opened(&effects).is_empty() && !engine.prompt_is_open(), "{effects:?}");
}

#[test]
fn a_plugin_of_kind_luau_cannot_wait_for_a_person_and_is_answered_unsupported() {
    use crate::plugin_proto::LUAU_SINCE;
    let t0 = Instant::now();
    let scratch = Scratch::new("prompt-luau");
    let root = scratch.create().to_path_buf();
    let (data, plugin) = (root.join("data"), root.join("plugin"));
    std::fs::create_dir_all(&plugin).expect("the plugin's folder");
    std::fs::create_dir_all(&data).expect("the engine's folder");
    std::fs::write(plugin.join("plugin.toml"), format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n")).expect("a manifest");
    std::fs::write(plugin.join("init.luau"), "return 1").expect("the entry");
    let found = discover_one("demo", &plugin);
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", found.manifest_sha256.as_deref().unwrap(), "cli", 1);
    approvals.look_at_files("demo", found.manifest_sha256.as_deref(), found.run_sha256.as_deref());
    let mut engine = Engine::new(Budgets::default(), data, None, false);
    engine.sync(vec![found], &HashSet::from(["demo".to_string()]), &approvals, &BTreeMap::new(), t0);
    let call = HostCall::from_rpc("ui.input", &json!({ "title": "t" })).expect("a call");
    let mut effects = Vec::new();
    let line = engine.handle_local_call("demo", 0, Some(json!(5)), &call, t0, &mut effects).expect("the host answers").expect("at once");
    assert_eq!(response(&line).1.as_deref(), Some("unsupported"));
    assert!(opened(&effects).is_empty() && !engine.prompt_is_open());
}

#[test]
fn the_command_that_asked_is_told_done_and_a_command_pressed_meanwhile_has_no_clock_while_the_person_is_asked() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = greeted_demo("prompt-clock", t0);
    // A command is pressed, and its handler asks for an argument.
    let pressed = engine.run_command("demo", "rename", None, 41, t0).expect("a running plugin");
    assert!(!answers(&pressed).is_empty());
    let asked = input(&mut engine, json!({ "title": "New name?" }), t0 + Duration::from_millis(100));
    let done: Vec<u64> = asked.iter().filter_map(|effect| match effect { EngineEffect::CommandDone { req_token, result: Ok(_) } => Some(*req_token), _ => None }).collect();
    assert_eq!(done, [41], "the window that pressed it is told that it is done, for it waits five seconds and a person takes longer: {asked:?}");
    assert!(engine.slots["demo"].pending_commands.is_empty());
    // A second press while the question is open has no clock: two seconds go by, and a minute, and the plugin is neither failed nor is the press told that it timed out.
    engine.run_command("demo", "other", None, 42, t0 + Duration::from_secs(1)).expect("running");
    let later = engine.tick(t0 + Duration::from_secs(60));
    assert!(later.iter().all(|effect| !matches!(effect, EngineEffect::CommandDone { .. } | EngineEffect::Kill { .. })), "{later:?}");
    assert_eq!(engine.slots["demo"].status, PluginStatus::Running, "the plugin is not failed for waiting on a person");
    assert_eq!(engine.next_due(t0), Some(t0 + Duration::from_millis(100) + Duration::from_secs(300)), "the question's own deadline is what it wakes for");
    // Once the person answers, the press has its whole two seconds from then.
    let at = t0 + Duration::from_secs(61);
    engine.prompt_answered(1, &PromptAnswer::Text { value: "x".into() }, at);
    assert!(engine.tick(at + Duration::from_millis(1900)).is_empty(), "inside the budget that it has again");
    let timed_out = engine.tick(at + Duration::from_millis(2100));
    assert!(timed_out.iter().any(|effect| matches!(effect, EngineEffect::CommandDone { req_token: 42, result: Err(_) })), "{timed_out:?}");
}

#[test]
fn a_tool_that_waits_while_its_plugin_asks_has_the_whole_budget_of_the_tool_again_and_not_the_two_seconds_of_a_command() {
    let t0 = Instant::now();
    let tool = "[[tools]]\nname = \"ship\"\ndescription = \"Ships it\"\ninput_schema = \"{}\"\ntimeout_ms = 20000\n";
    let (mut engine, _scratch) = running_demo_with("prompt-tool", t0, tool);
    hello(&mut engine, "demo", t0);
    engine.call_tool("demo", "ship", json!({}), 51, t0).expect("a tool of a running plugin");
    // The tool's handler asks which one, and the person takes a minute.
    input(&mut engine, json!({ "title": "Which one?" }), t0 + Duration::from_millis(100));
    assert!(engine.tick(t0 + Duration::from_secs(30)).is_empty(), "no clock runs while the person is asked");
    let at = t0 + Duration::from_secs(60);
    engine.prompt_answered(1, &PromptAnswer::Text { value: "x".into() }, at);
    assert!(engine.tick(at + Duration::from_secs(19)).is_empty(), "the tool has its own twenty seconds again, which the two of a command would have cut short");
    let late = engine.tick(at + Duration::from_secs(21));
    assert!(late.iter().any(|effect| matches!(effect, EngineEffect::ToolDone { req_token: 51, result: Err(_) })), "{late:?}");
}

#[test]
fn the_numbers_of_the_questions_go_on_across_plugins_and_never_repeat() {
    let t0 = Instant::now();
    let (mut engine, _scratch) = two_running("prompt-numbers", t0);
    let mut seen = Vec::new();
    for round in 0..3u64 {
        let now = t0 + Duration::from_secs(round);
        let from = if round % 2 == 0 { said(&mut engine, "ui.input", json!({ "title": "t" }), now) } else { other_said(&mut engine, "ui.input", json!({ "title": "t" }), now) };
        let number = opened(&from)[0].1;
        seen.push(number);
        engine.prompt_answered(number, &PromptAnswer::Cancelled, now);
    }
    assert_eq!(seen, [1, 2, 3]);
}
