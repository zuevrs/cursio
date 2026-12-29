//! A change that a person asks for in a Thread, and the three ways an agent can answer it: with its options as they stand after it, with a refusal, or not at all. What the Thread
//! asks is in the agent's own words (its option id, a value from its own list), a refusal puts the chip back where it was and says why in the agent's words, an answer that
//! never comes is taken back after the wait, and an agent that has no such method is told so once and is not asked again. Held against all thirteen agents' recorded starts, and
//! against the changes that the window really asked for in the recordings that hold some.

use super::kit::*;
use super::offered::{controls_vs_settings, lit_vs_current};
use super::*;
use crate::acp::engine::CHANGE_WITHIN;

/// What a change is tried on in a Thread: a setting that a row of the footer sends a value for that it is not at. The mode first (every agent that has one takes a change of it),
/// then the model, then how much it thinks. `(setting id, what it is at, the other value)`.
fn trial(thread: &Thread) -> Option<(String, String, String)> {
    let rows = sendable(&thread.footer());
    ["mode", "model", "thought_level"].iter().find_map(|category| {
        rows.iter().find_map(|(id, value, _)| {
            let setting = thread.setting(id)?;
            let is = setting.category == *category || (setting.category.is_empty() && setting.id == *category);
            (is && setting.current != *value).then(|| (id.clone(), setting.current.clone(), value.clone()))
        })
    })
}

/// A Thread that has asked for one change and has not been answered.
struct Waiting {
    thread: Thread,
    id: String,
    before: String,
    other: String,
    request: Value,
}

/// A Thread of `shape`, up, that asks for the first change `trial` finds. A fault that stops the trial is said in `faults` and gives no Thread.
fn ask(shape: &Shape, faults: &mut Vec<String>) -> Option<Waiting> {
    let rec = Recording::read(shape.file);
    let mut thread = begin(shape.agent, &rec);
    let name = thread.name();
    let Some((id, before, other)) = trial(&thread) else {
        // An agent whose every setting has one value (Grok lists a single model and a single mode) has nothing to change; one that has more and offers no row for them is a fault.
        if thread.settings.iter().any(|setting| setting.choices.len() > 1) {
            faults.push(format!("{name}: no setting of its footer can be changed to another value"));
        }
        return None;
    };
    let asked = thread.talk.sent.len();
    let request = thread.set(&id, &other);
    if thread.talk.sent.len() == asked {
        faults.push(format!("{name}: choosing {other} for {id} asks the agent for nothing"));
        return None;
    }
    let chip = thread.setting(&id).map(|setting| setting.current.clone());
    if chip.as_deref() != Some(other.as_str()) {
        faults.push(format!("{name}: after {other} was chosen for {id} the chip says {chip:?}, not what was chosen"));
    }
    Some(Waiting { thread, id, before, other, request })
}

/// What `waiting` shows after the change was taken back: the chip is where it was, every control is still of a value the agent listed, and a red note says why.
fn taken_back(waiting: &mut Waiting, told: &[chat::Event], why: &str, faults: &mut Vec<String>) {
    let name = waiting.thread.name();
    let Waiting { thread, id, before, other, .. } = waiting;
    let chip = thread.setting(id).map(|setting| setting.current.clone());
    if chip.as_deref() != Some(before.as_str()) {
        faults.push(format!("{name}: the chip of {id} says {chip:?} after the change to {other} did not happen, and the agent is at {before:?}"));
    }
    let red: Vec<String> = notes(told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect();
    if !red.iter().any(|text| text.contains(id.as_str()) && text.contains(other.as_str()) && text.contains(why)) {
        faults.push(format!("{name}: no red note that says {id} did not change to {other} for {why:?}: {red:?}"));
    }
    faults.extend(controls_vs_settings(thread).into_iter().map(|line| format!("{name}: after the change was taken back: {line}")));
    faults.extend(lit_vs_current(thread).into_iter().map(|line| format!("{name}: after the change was taken back: {line}")));
}

fn answered_with(request: &Value, error: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": request["id"].clone(), "error": error})
}

#[test]
fn a_change_that_an_agent_refuses_puts_the_chip_back_and_says_why_in_the_agents_words() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let Some(mut waiting) = ask(shape, &mut faults) else { continue };
        let refusal = answered_with(&waiting.request, json!({"code": -32602, "message": "Invalid params: not on this plan"}));
        waiting.thread.talk.hears(refusal);
        let told = waiting.thread.hear();
        taken_back(&mut waiting, &told, "not on this plan", &mut faults);
    }
    no_faults(faults, "a refused change that the Thread keeps showing, or does not say");
}

#[test]
fn a_change_that_no_answer_comes_for_is_taken_back_after_the_wait_with_the_reason_no_answer() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let Some(mut waiting) = ask(shape, &mut faults) else { continue };
        waiting.thread.talk.later(CHANGE_WITHIN - Duration::from_secs(1));
        waiting.thread.talk.ev(Ev::Tick);
        let early = waiting.thread.hear();
        if notes(&early).iter().any(|(_, bad)| *bad) {
            faults.push(format!("{}: the change was taken back before the wait was over", waiting.thread.name()));
        }
        waiting.thread.talk.later(Duration::from_secs(2));
        waiting.thread.talk.ev(Ev::Tick);
        let told = waiting.thread.hear();
        taken_back(&mut waiting, &told, "no answer", &mut faults);
    }
    no_faults(faults, "a change that nobody answered, kept on the chip");
}

/// The first change of one of the three kinds that the Thread keeps a note of what the agent cannot do (the model, how much it thinks, going into the mode that plans) that a footer row sends: `(setting id,
/// what it is at, the other value)`.
fn trial_of(thread: &Thread, kind: &str) -> Option<(String, String, String)> {
    sendable(&thread.footer()).iter().find_map(|(id, value, _)| {
        let setting = thread.setting(id)?;
        let is = match kind {
            "model" => setting.category == "model" || setting.id == "model",
            "effort" => setting.category == "thought_level" || setting.id == "thought_level",
            _ => (setting.category == "mode" || setting.id == "mode") && ["plan", "spec"].iter().any(|word| value.eq_ignore_ascii_case(word)),
        };
        (is && setting.current != *value).then(|| (id.clone(), setting.current.clone(), value.clone()))
    })
}

#[test]
fn an_agent_that_has_no_such_method_for_the_model_the_level_or_the_plan_is_said_to_have_none_once_and_is_not_asked_again() {
    let mut faults = Vec::new();
    let mut tried = 0;
    for shape in &CANON {
        for kind in ["model", "effort", "plan"] {
            let rec = Recording::read(shape.file);
            let mut thread = begin(shape.agent, &rec);
            let name = thread.name();
            let Some((id, before, other)) = trial_of(&thread, kind) else { continue };
            let asked = thread.talk.sent.len();
            let request = thread.set(&id, &other);
            if thread.talk.sent.len() == asked {
                faults.push(format!("{name}: choosing {other} for {id} asks the agent for nothing"));
                continue;
            }
            tried += 1;
            thread.talk.hears(answered_with(&request, json!({"code": -32601, "message": "Method not found"})));
            let told = thread.hear();
            let red: Vec<String> = notes(&told).into_iter().filter(|(_, bad)| *bad).map(|(text, _)| text).collect();
            if !red.iter().any(|text| text.contains("does not support this")) {
                faults.push(format!("{name}: after {kind} {other} was answered with no such method no red note says that the agent does not support this: {red:?}"));
            }
            // The setting is left out of what the Thread knows once its column is a no, or it is back where it was: never at the value that was asked for.
            let chip = thread.setting(&id).map(|setting| setting.current.clone());
            if chip.as_deref().is_some_and(|chip| chip != before.as_str()) {
                faults.push(format!("{name}: the chip of {id} says {chip:?} after the agent said it has no such method for {kind}, and it is at {before:?}"));
            }
            // The model and the level lose their control altogether; the mode loses the row of the plan.
            let left = sendable(&thread.footer());
            let still = if kind == "plan" { left.iter().any(|(own, value, _)| *own == id && *value == other) } else { left.iter().any(|(own, _, _)| *own == id) };
            if still {
                faults.push(format!("{name}: a row still sends {id}={other} after the agent said it has no such method for {kind}"));
            }
            let asked = thread.talk.sent.len();
            thread.set(&id, &other);
            if thread.talk.sent.len() != asked {
                faults.push(format!("{name}: asked for {id}={other} again after the agent said it has no such method for {kind}"));
            }
        }
    }
    assert!(tried >= 20, "only {tried} changes were answered with no such method");
    no_faults(faults, "an agent that said it has no such method, and was asked again");
}

/// The value of a request's params as the agent's list words it: a text, or `true` and `false` for a switch.
fn sent_value(params: &Value) -> String {
    match &params["value"] {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[test]
fn every_row_of_every_footer_asks_in_the_agents_own_option_and_a_value_from_its_own_list() {
    let mut faults = Vec::new();
    let mut asked_in_all = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let mut thread = begin(shape.agent, &rec);
        let name = thread.name();
        let options = rec.options();
        let (modes, _) = rec.legacy_modes();
        let (models, _) = rec.legacy_models();
        for (id, value, place) in sendable(&thread.footer()) {
            if thread.setting(&id).is_some_and(|setting| setting.current == value) {
                continue;
            }
            let before = thread.talk.sent.len();
            let request = thread.set(&id, &value);
            if thread.talk.sent.len() == before {
                faults.push(format!("{name}: the row {value} of {id} ({place}) asks the agent for nothing"));
                continue;
            }
            asked_in_all += 1;
            let (method, params) = (request["method"].as_str().unwrap_or_default().to_string(), &request["params"]);
            let line = format!("{name}: the row {value} of {id} ({place}) asks {method} {params}");
            match method.as_str() {
                "session/set_config_option" => {
                    let config = params["configId"].as_str().unwrap_or_default();
                    match options.iter().find(|offered| offered.id == config) {
                        None => faults.push(format!("{line}, and the agent listed no option {config}")),
                        Some(offered) if offered.boolean => {
                            if !params["value"].is_boolean() || params["type"] != "boolean" {
                                faults.push(format!("{line}, which is no switch value for the switch {config}"));
                            }
                        }
                        Some(offered) if !offered.has(&sent_value(params)) => faults.push(format!("{line}, and {config} has no such value in the agent's list")),
                        Some(_) => {}
                    }
                }
                "session/set_mode" if !modes.iter().any(|mode| params["modeId"] == mode.as_str()) => faults.push(format!("{line}, and the agent listed no such mode")),
                "session/set_model" | "session/set_session_model" if !models.iter().any(|model| params["modelId"] == model.as_str()) => {
                    faults.push(format!("{line}, and the agent listed no such model"));
                }
                "session/set_mode" | "session/set_model" | "session/set_session_model" => {}
                other => faults.push(format!("{line}, which is none of the agent's methods for a setting ({other})")),
            }
            thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": {}}));
            thread.hear();
        }
    }
    assert!(asked_in_all > 100, "the table asked for only {asked_in_all} changes: the footers it reads are empty");
    no_faults(faults, "a row that asks for what the agent did not list, or in a method it does not have");
}

#[test]
fn the_changes_in_the_recordings_are_asked_as_the_window_asked_them_and_taken_as_the_agent_answered() {
    let mut faults = Vec::new();
    let mut replayed = 0;
    for shape in &CHANGED {
        let rec = Recording::read(shape.file);
        let mut thread = begin(shape.agent, &rec);
        let name = thread.name();
        let file = shape.file.rsplit('/').next().unwrap_or(shape.file);
        for change in &rec.changes {
            let Some(id) = change.params["configId"].as_str() else {
                faults.push(format!("{name} ({file}): a change by {} is not one this table reads", change.method));
                continue;
            };
            let value = sent_value(&change.params);
            if thread.setting(id).is_some_and(|setting| setting.current == value) {
                continue;
            }
            let before = thread.talk.sent.len();
            let request = thread.set(id, &value);
            if thread.talk.sent.len() == before {
                faults.push(format!("{name} ({file}): the Thread cannot ask for {value} of {id}, as the window did"));
                continue;
            }
            replayed += 1;
            let bare = |params: &Value| {
                let mut params = params.clone();
                if let Some(object) = params.as_object_mut() {
                    object.remove("sessionId");
                }
                params
            };
            if request["method"] != change.method.as_str() || bare(&request["params"]) != bare(&change.params) {
                faults.push(format!("{name} ({file}): asked {} {} where the recording has {} {}", request["method"], request["params"], change.method, change.params));
            }
            thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": change.answer.clone()}));
            thread.hear();
            let chip = thread.setting(id).map(|setting| setting.current.clone());
            if chip.as_deref() != Some(value.as_str()) {
                faults.push(format!("{name} ({file}): after the agent's answer the chip of {id} says {chip:?}, not {value}"));
            }
            faults.extend(controls_vs_settings(&thread).into_iter().map(|line| format!("{name} ({file}): after the change: {line}")));
            faults.extend(lit_vs_current(&thread).into_iter().map(|line| format!("{name} ({file}): after the change: {line}")));
        }
    }
    assert!(replayed >= 4, "only {replayed} recorded changes were replayed");
    no_faults(faults, "a recorded change that the Thread would ask for differently, or show differently");
}
