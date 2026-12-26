//! A start by a profile (build150 t2, research31d R10): `cursio acp --model M --effort E --mode D` asks the agent for the three once its session is up
//! and before anything is said to it, as a person's own picks in the Thread's menu would, and a model or a mode that the agent does not offer ends the start
//! with the list that it does offer (a Thread that was asked to be in `plan` and is not in it is not left to its work). An effort that it does not offer
//! changes nothing of what it may do, so the effort is left out, the agent begins at its own level and one quiet line says so. The stand-in is the same
//! frames that `model_start.rs` hears; no agent runs.

use super::*;

mod model_wire { include!("../engine/model_wire.rs"); }

/// The agent's three settings as `session/new` tells them, the model, the effort (`thought_level`) and the mode, each with the one it begins in.
fn session_with(options: Vec<Value>) -> Value {
    json!({ "jsonrpc": "2.0", "id": 2, "result": { "sessionId": "sess-1", "configOptions": options } })
}

fn select(id: &str, name: &str, category: &str, current: &str, values: &[(&str, &str)]) -> Value {
    json!({
        "id": id,
        "name": name,
        "category": category,
        "type": "select",
        "currentValue": current,
        "options": values.iter().map(|(value, shown)| json!({ "value": value, "name": shown })).collect::<Vec<_>>(),
    })
}

fn three() -> Vec<Value> {
    vec![
        select("model", "Model", "model", "sonnet", &[("sonnet", "Sonnet"), ("opus", "Opus")]),
        select("effort", "Effort", "thought_level", "medium", &[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
        select("mode", "Mode", "mode", "default", &[("default", "Default"), ("plan", "Plan Mode"), ("acceptEdits", "Accept Edits")]),
    ]
}

/// A Thread that is started and has heard `session/new`'s answer with `options`, given the prompt that a profile start would carry.
fn up_with(options: Vec<Value>) -> Talk {
    let mut talk = Talk::new(Options { prompt: Some("check the build".into()), ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.sent[0]["method"], "initialize");
    talk.hears(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": { "protocolVersion": PROTOCOL, "agentInfo": { "name": "claude", "title": "Claude Code" } }
    }));
    assert_eq!(talk.sent[1]["method"], "session/new");
    talk.hears(session_with(options));
    talk
}

fn set_of(sent: &Value) -> (String, String) {
    assert_eq!(sent["method"], "session/set_config_option", "{sent}");
    (sent["params"]["configId"].as_str().unwrap_or_default().to_string(), sent["params"]["value"].as_str().unwrap_or_default().to_string())
}

#[test]
fn an_offered_effort_and_mode_are_asked_after_the_model_and_before_the_first_prompt() {
    super::super::options::remember_parsed_model(Some("opus".into()));
    super::super::options::remember_parsed_choices(Some("high".into()), Some("plan".into()));
    // The effort is now judged after the model acknowledges the switch.
    let mut talk = up_with(three());
    assert_eq!(set_of(&talk.sent[2]), ("model".to_string(), "opus".to_string()));
    assert_eq!(set_of(&talk.sent[3]), ("mode".to_string(), "plan".to_string()));
    assert_eq!(talk.sent.len(), 4);
    talk.hears(json!({"jsonrpc":"2.0", "id":talk.sent[2]["id"], "result":{}}));
    assert_eq!(set_of(&talk.sent[4]), ("effort".to_string(), "high".to_string()));
    assert_eq!(talk.sent[5]["method"], "session/prompt", "the work comes after all three: {:?}", talk.sent);
    assert_eq!(talk.sent.len(), 6);
    assert_eq!(talk.exit, None);
    // Each is asked once: what was said is gone, so a second session of the same process (a resume) is not told again by this line.
    assert_eq!(super::super::options::take_parsed_choices(), (None, None));
}

#[test]
fn an_effort_is_taken_by_the_name_it_is_shown_by_and_in_any_case_and_the_one_the_agent_is_in_is_not_asked_again() {
    // `HIGH` is the level `high`: the effort does not change what the agent may do, so a near word is taken for it.
    super::super::options::remember_parsed_choices(Some("HIGH".into()), Some("plan".into()));
    let talk = up_with(three());
    assert_eq!(set_of(&talk.sent[2]), ("effort".to_string(), "high".to_string()));
    assert_eq!(set_of(&talk.sent[3]), ("mode".to_string(), "plan".to_string()));
    assert_eq!(talk.sent[4]["method"], "session/prompt");

    // Both are what the agent begins with: there is nothing to ask.
    super::super::options::remember_parsed_choices(Some("medium".into()), Some("default".into()));
    let talk = up_with(three());
    assert_eq!(talk.sent[2]["method"], "session/prompt", "{:?}", talk.sent);
    assert_eq!(talk.sent.len(), 3);
}

#[test]
fn a_mode_is_the_agents_id_word_for_word_and_neither_its_name_nor_another_case_is_taken_for_it() {
    // The power of a start is read from the very word of the line (`vendors/power_profile_tests.rs`): a mode that the reading does not see is not
    // started in. `Plan Mode` is the name of `plan`, and `PLAN` and `Plan` are other words; the agent is refused with the ids it does offer.
    for near in ["Plan Mode", "PLAN", "Plan"] {
        super::super::options::remember_parsed_choices(None, Some(near.into()));
        let talk = up_with(three());
        assert_eq!(talk.sent.len(), 2, "no request for {near}: {:?}", talk.sent);
        assert_eq!(talk.exit, Some(1), "{near}");
        let said = format!("mode `{near}` is not offered by Claude Code (offered: default, plan, acceptEdits)");
        assert!(talk.screen.contains(&said), "screen: {}", talk.screen);
    }
}

/// Where the Thread was told that it is up (`Hello`, which takes back the quiet notes told before it), and each note it was told that names `word`, with its place among what it was
/// told and whether it is a red one.
fn up_and_told_of(talk: &Talk, word: &str) -> (usize, Vec<(usize, String, bool)>) {
    let hello = talk.chat.iter().position(|event| matches!(event, chat::Event::Hello { ready: true, .. })).expect("the Thread was told that it is up");
    let said = talk
        .chat
        .iter()
        .enumerate()
        .filter_map(|(at, event)| match event {
            chat::Event::Note { text, bad } if text.contains(word) => Some((at, text.clone(), *bad)),
            _ => None,
        })
        .collect();
    (hello, said)
}

// MENDED to the new fact: this pin said that an effort that the agent does not offer ends the start with the levels it does offer (exit 1, nothing else sent, an Error told). An effort never
// changes what the agent may do, so the Thread now begins at the agent's own level: no request for the effort, the mode that was asked still asked, and one quiet line, told after the
// `Hello`, that says the effort was left out and which levels the agent has.
#[test]
fn an_effort_that_the_agent_does_not_offer_is_left_out_and_the_thread_begins_at_its_own_level_with_one_line_that_says_so() {
    super::super::options::remember_parsed_choices(Some("max".into()), Some("plan".into()));
    let talk = up_with(three());
    assert_eq!(talk.exit, None, "the start goes on: {}", talk.screen);
    assert_eq!(set_of(&talk.sent[2]), ("mode".to_string(), "plan".to_string()), "no request for the effort, and the mode is asked: {:?}", talk.sent);
    assert_eq!(talk.sent[3]["method"], "session/prompt", "{:?}", talk.sent);
    assert_eq!(talk.sent.len(), 4, "{:?}", talk.sent);
    assert!(!talk.told.iter().any(|t| t.state == Some(AgentState::Error)), "told: {:?}", talk.told);
    let (hello, said) = up_and_told_of(&talk, "`max`");
    let [(at, text, bad)] = &said[..] else { panic!("one line and no more: {said:?}") };
    assert!(*at > hello && !*bad, "told after the Hello, and quiet: {:?}", talk.chat);
    assert!(text.contains("Claude Code") && ["low", "medium", "high"].iter().all(|level| text.contains(level)), "it names the agent and the levels that it has: {text}");
    assert!(talk.screen.contains(text.as_str()), "the program's own screen says the same line: {}", talk.screen);
}

#[test]
fn a_mode_that_the_agent_does_not_offer_refuses_with_the_modes_it_does_and_so_does_an_agent_that_has_none() {
    super::super::options::remember_parsed_choices(None, Some("bypassPermissions".into()));
    let talk = up_with(three());
    assert_eq!(talk.sent.len(), 2, "{:?}", talk.sent);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.screen.contains("mode `bypassPermissions` is not offered by Claude Code (offered: default, plan, acceptEdits)"), "screen: {}", talk.screen);

    // An effort that is left out is no reason to say more: the start that ends says the mode and nothing of the effort, which a Thread that is not up has no line for.
    super::super::options::remember_parsed_choices(Some("max".into()), Some("bypassPermissions".into()));
    let talk = up_with(three());
    assert_eq!((talk.exit, talk.sent.len()), (Some(1), 2), "{:?}", talk.sent);
    assert!(talk.screen.contains("mode `bypassPermissions` is not offered by Claude Code") && !talk.screen.contains("`max`"), "screen: {}", talk.screen);

    // An agent that has no mode at all says that, and does not list nothing.
    super::super::options::remember_parsed_choices(None, Some("plan".into()));
    let talk = up_with(vec![select("model", "Model", "model", "sonnet", &[("sonnet", "Sonnet")])]);
    assert_eq!(talk.exit, Some(1));
    assert!(talk.screen.contains("mode `plan` is not offered by Claude Code (it offers no mode)"), "screen: {}", talk.screen);
    assert_eq!(talk.sent.len(), 2);
}

// MENDED to the new fact: the second half of the old test of a mode that is not offered said that an agent that has no effort at all ends the start with `(it offers no effort)`. It begins as it is
// now, with nothing asked of it and one quiet line after the `Hello`.
#[test]
fn an_agent_that_has_no_effort_at_all_begins_as_it_is_and_one_line_says_the_effort_was_not_asked_for() {
    super::super::options::remember_parsed_choices(Some("high".into()), None);
    let talk = up_with(vec![select("model", "Model", "model", "sonnet", &[("sonnet", "Sonnet")])]);
    assert_eq!(talk.exit, None, "the start goes on: {}", talk.screen);
    assert_eq!(talk.sent[2]["method"], "session/prompt", "nothing is asked of an agent that has no effort: {:?}", talk.sent);
    assert_eq!(talk.sent.len(), 3, "{:?}", talk.sent);
    assert!(!talk.told.iter().any(|t| t.state == Some(AgentState::Error)), "told: {:?}", talk.told);
    let (hello, said) = up_and_told_of(&talk, "`high`");
    let [(at, text, bad)] = &said[..] else { panic!("one line and no more: {said:?}") };
    assert!(*at > hello && !*bad, "told after the Hello, and quiet: {:?}", talk.chat);
    assert!(text.contains("Claude Code"), "it names the agent: {text}");
    assert!(talk.screen.contains(text.as_str()), "the program's own screen says the same line: {}", talk.screen);

    // Said once: what was asked is gone, so the next session of the same process (a resume) has no line of it.
    assert_eq!(super::super::options::take_parsed_choices(), (None, None));
}

#[test]
fn a_start_with_no_effort_and_no_mode_is_as_it_was() {
    super::super::options::remember_parsed_choices(None, None);
    let talk = up_with(three());
    assert_eq!(talk.sent[2]["method"], "session/prompt", "{:?}", talk.sent);
    assert_eq!(talk.sent.len(), 3);
    assert_eq!(talk.exit, None);
}

#[test]
fn parse_args_reads_effort_and_mode_as_said_and_rejects_the_others_and_a_second_line_forgets_the_first() {
    let line = |words: &[&str]| -> Vec<String> { words.iter().map(|word| word.to_string()).collect() };
    parse_args(&line(&["--effort", "high", "--mode", "acceptEdits", "--", "claude"]), false, false, 80).unwrap();
    assert_eq!(super::super::options::take_parsed_choices(), (Some("high".to_string()), Some("acceptEdits".to_string())));

    // The last of two is the one that stands, as `vendors::power` reads them; a line with none leaves none behind from the one before.
    parse_args(&line(&["--mode", "bypassPermissions", "--mode", "plan", "--", "claude"]), false, false, 80).unwrap();
    assert_eq!(super::super::options::take_parsed_choices(), (None, Some("plan".to_string())));
    parse_args(&line(&["--mode", "plan", "--", "claude"]), false, false, 80).unwrap();
    parse_args(&line(&["--", "claude"]), false, false, 80).unwrap();
    assert_eq!(super::super::options::take_parsed_choices(), (None, None));

    // A word is the agent's own, with nothing around it: a space or a control character makes it another word than the one that is read in the card.
    for bad in [&["--effort", "  ", "--", "claude"][..], &["--mode", "", "--", "claude"], &["--effort"], &["--mode", "pl\u{7}an", "--", "claude"], &["--mode", " plan", "--", "claude"], &["--mode", "plan ", "--", "claude"]] {
        assert!(parse_args(&line(bad), false, false, 80).is_err(), "{bad:?}");
    }
    // And the agent follows a `--`: with none, no reading could tell which agent a mode is of.
    for bad in [&["--mode", "plan", "claude"][..], &["--effort", "high", "claude"]] {
        let said = parse_args(&line(bad), false, false, 80).unwrap_err();
        assert!(said.contains("the agent follows a `--`"), "{said}");
    }
}

#[test]
fn the_usage_says_the_three_words_that_a_profile_is() {
    for said in ["--model MODEL", "--effort LEVEL", "--mode MODE"] {
        assert!(USAGE.contains(said), "{said}");
    }
}

#[test]
fn only_a_codex_task_edit_can_take_the_workspace_preset_in_place_of_auto() {
    fn start(name: &str, task: bool, mode: &str, offered: &[&str]) -> Talk {
        let mut line = vec!["--name", name, "--mode", mode];
        if task {
            line.push("--task-edit");
        }
        line.extend(["--", "fake-agent"]);
        let args: Vec<_> = line.into_iter().map(String::from).collect();
        let opts = parse_args(&args, true, false, 80).unwrap();
        let mut talk = Talk::new(Options { chat: true, prompt: Some("review the example".into()), ..opts });
        talk.ev(Ev::Start);
        talk.hears(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": PROTOCOL, "agentInfo": {"name": name}}}));
        let choices: Vec<_> = offered.iter().map(|value| (*value, *value)).collect();
        talk.hears(session_with(vec![select("mode", "Mode", "mode", "read-only", &choices)]));
        talk
    }

    let current = ["read-only", "workspace-write", "full-access"];
    let mut job = start("Codex", true, "auto", &current);
    assert_eq!(job.exit, None);
    assert_eq!(set_of(&job.sent[2]), ("mode".into(), "workspace-write".into()));
    assert_eq!(job.sent.len(), 3, "the brief waits for confirmation");
    let ack = |value| json!({"jsonrpc":"2.0","id":3,"result":{"configOptions":[select("mode","Mode","mode",value,&[("workspace-write","Project"), ("full-access","Full")])]}});
    job.hears(ack("workspace-write"));
    assert_eq!(job.sent[3]["method"], "session/prompt");
    assert_eq!(job.sent.len(), 4);
    for failure in [ack("full-access"), json!({"jsonrpc":"2.0","id":3,"error":{"code":-32602,"message":"not allowed"}})] {
        let mut denied = start("Codex", true, "auto", &current);
        denied.hears(failure);
        assert_eq!(denied.exit, Some(1));
        assert_eq!(denied.sent.len(), 3, "the brief was not sent");
    }
    let mut silent = start("Codex", true, "auto", &current);
    silent.later(CHANGE_WITHIN + Duration::from_secs(1));
    silent.ev(Ev::Tick);
    assert_eq!(silent.exit, Some(1));
    assert_eq!(silent.sent.len(), 3);
    let older = start("Codex", true, "auto", &["read-only", "auto", "workspace-write"]);
    assert_eq!(set_of(&older.sent[2]), ("mode".into(), "auto".into()));
    for refused in [
        start("Codex", false, "auto", &current),
        start("Codex", true, "auto", &["read-only", "agent", "full-access"]),
        start("Codex", true, "read-only", &["workspace-write", "full-access"]),
        start("Claude Code", true, "auto", &current),
    ] {
        assert_eq!(refused.exit, Some(1));
        assert_eq!(refused.sent.len(), 2, "no mode change or prompt on refusal: {:?}", refused.sent);
    }
}
