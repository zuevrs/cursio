//! The model of a Codex helper, for the label of its card. Codex's adapter (`codex-acp` 2.6.0, and 2.12.1 in a real run) announces a child with `subagent_update` and then says the
//! model that it runs as a `config_option_update` on the CHILD's session (`CodexSubagentEventRouter.reportModel`: the option `model`, category `model`, one choice, the current one).
//! The engine kept from a child session only its calls and its frames, so the card of every helper had no model where omp's has one. The option is kept for the label and nothing
//! else that a child says of itself is: its words and thoughts stay out, and its options are never the Thread's own. No real agent runs.

use super::*;

const CHILD: &str = "s1:subagent:019a1b2c-7d3e";
const OTHER: &str = "s1:subagent:019a1b2d-0001";

fn at_work() -> (Talk, chat::ChatLog) {
    let command = vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()];
    let mut talk = Talk::new(Options { command, prompt: Some("look at the tests with a helper".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    (talk, log)
}

fn news(talk: &mut Talk, log: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in &told {
        log.apply(event.clone());
    }
    told
}

fn announced(child: &str, name: &str, role: &str) -> Value {
    json!({"sessionUpdate": "subagent_update", "sessionId": child, "capabilities": {}, "title": name, "description": role})
}

/// `createSubagentModelConfigOption`: what the adapter says of the model of a child.
fn model_option(model: &str) -> Value {
    json!({
        "sessionUpdate": "config_option_update",
        "configOptions": [{
            "id": "model", "name": "Model", "description": "Model Codex uses for the subagent", "category": "model", "type": "select",
            "currentValue": model, "options": [{"value": model, "name": model, "description": null}]
        }]
    })
}

fn models(log: &chat::ChatLog) -> Vec<(&str, Option<&str>)> {
    log.subagents.iter().map(|sub| (sub.id.as_str(), sub.glance.as_ref().and_then(|glance| glance.model.as_deref()))).collect()
}

#[test]
fn the_model_that_codex_says_a_child_runs_is_the_model_of_its_roster_row_and_stays_through_what_comes_after() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    talk.update(announced(OTHER, "kepler", "worker"));
    news(&mut talk, &mut log);
    assert_eq!(models(&log), [(CHILD, None), (OTHER, None)], "nothing is told of a model before the adapter says it");
    in_session(&mut talk, CHILD, model_option("gpt-5.4"));
    news(&mut talk, &mut log);
    assert_eq!(models(&log), [(CHILD, Some("gpt-5.4")), (OTHER, None)], "the child that it was said of has it, and the other has none");
    // The adapter learns the model better as the child works and says it again: the label follows. What the child's state says next leaves it as it is.
    in_session(&mut talk, CHILD, model_option("gpt-5.4-mini"));
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "state": {"state": "running"}}));
    talk.update(json!({"sessionUpdate": "subagent_update", "sessionId": CHILD, "state": {"state": "idle", "stopReason": "end_turn"}}));
    news(&mut talk, &mut log);
    assert_eq!(models(&log), [(CHILD, Some("gpt-5.4-mini")), (OTHER, None)]);
    assert_eq!(log.subagents[0].status, plan::AgentStatus::Completed, "and the state was taken as it was before");
}

#[test]
fn a_childs_options_are_not_the_threads_and_a_child_that_was_never_announced_is_no_helper() {
    let (mut talk, mut log) = at_work();
    news(&mut talk, &mut log);
    talk.update(announced(CHILD, "hubble", "explorer"));
    news(&mut talk, &mut log);
    let own_before = log.settings.clone();
    in_session(&mut talk, CHILD, model_option("gpt-5.4"));
    // A session that is no helper of this Thread, and one that is a child by its name but was not announced: neither makes a roster row.
    in_session(&mut talk, "elsewhere", model_option("gpt-9"));
    in_session(&mut talk, OTHER, model_option("gpt-5.4"));
    // What else a child says on its session is still left out, as it was.
    in_session(&mut talk, CHILD, said("what the child thinks aloud"));
    let told = news(&mut talk, &mut log);
    assert_eq!(models(&log), [(CHILD, Some("gpt-5.4"))], "only the announced child has a row: {told:?}");
    assert_eq!(log.settings, own_before, "the child's model option is not the Thread's model: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Settings { .. } | chat::Event::Said { .. } | chat::Event::Thought { .. })), "nothing of the child's reaches the Thread: {told:?}");
    // An option that is not a model says nothing for the label.
    in_session(&mut talk, CHILD, json!({"sessionUpdate": "config_option_update", "configOptions": [{"id": "reasoning_effort", "name": "Reasoning", "category": "thought_level", "type": "select", "currentValue": "high", "options": [{"value": "high", "name": "High"}]}]}));
    news(&mut talk, &mut log);
    assert_eq!(models(&log), [(CHILD, Some("gpt-5.4"))], "the model stays and the effort is not kept");
}
