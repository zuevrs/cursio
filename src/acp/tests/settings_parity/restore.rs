//! A Thread whose agent was let go of and is woken by a message goes back to the session with what its person chose on the chips: the agent loads the session as it keeps it, and the
//! chips that a person moved after its start are asked of it again, once, in the agent's own words, and nothing else. Held against the recorded start of each of the ten agents that
//! come back to a session (Gemini and Antigravity first), with the agent saying what it said at its start (the original profile) and the person having chosen again since (the changed one).
//! A model that the agent no longer offers is not claimed, and an access that the agent no longer offers is not asked for and widens nothing.
//!
//! Nothing here runs an agent: the answers are the recordings' own, and a stand-in takes each change. What a real agent says after a change of its mode or its model is not held here.

use super::super::dialect_helpers::{ends_turn, say};
use super::kit::*;
use super::*;
use crate::vendors::VendorId;

/// The agents that are let go of and come back to a session, Gemini and Antigravity first. omp and pi have ways of their own, and Droid's access is held with the others' in `access_scope`.
pub(super) const WAKING: [VendorId; 10] = [
    VendorId::Gemini,
    VendorId::Antigravity,
    VendorId::Claude,
    VendorId::Codex,
    VendorId::Cursor,
    VendorId::OpenCode,
    VendorId::Dsh,
    VendorId::Hermes,
    VendorId::Devin,
    VendorId::Grok,
];

/// The recording of the first start of `agent`.
pub(super) fn start_of(agent: VendorId) -> Recording {
    let shape = CANON.iter().find(|shape| shape.agent == agent).unwrap_or_else(|| panic!("no recording of the start of {}", agent.spec().display_name));
    Recording::read(shape.file)
}

/// Whether the setting is the model of the Thread, or its access.
pub(super) fn is_kind(setting: &chat::Setting, kind: &str) -> bool {
    setting.category == kind || (setting.category.is_empty() && setting.id == kind)
}

/// What a person can choose for the model and for the access of a Thread: a row of its footer that the setting is not at. `(setting id, what it is at, the choice)`.
pub(super) fn choices_of(thread: &Thread) -> Vec<(String, String, String)> {
    let rows = sendable(&thread.footer());
    ["model", "mode"]
        .iter()
        .filter_map(|kind| {
            rows.iter().find_map(|(id, value, _)| {
                let setting = thread.setting(id)?;
                (is_kind(setting, kind) && setting.current != *value).then(|| (id.clone(), setting.current.clone(), value.clone()))
            })
        })
        .collect()
}

/// What the chips say, as `(setting id, value)`.
fn chips_of(thread: &Thread) -> Vec<(String, String)> {
    thread.settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect()
}

/// The person chooses each of `choices` and the stand-in takes it.
pub(super) fn choose(thread: &mut Thread, choices: &[(String, String)], faults: &mut Vec<String>) {
    let name = thread.name();
    for (id, value) in choices {
        let before = thread.talk.sent.len();
        let request = thread.set(id, value);
        if thread.talk.sent.len() == before {
            faults.push(format!("{name}: choosing {value} for {id} asks the agent for nothing"));
            continue;
        }
        thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": {}}));
        thread.hear();
    }
}

/// The agent is let go of, a message wakes it, and it loads the session saying `answer`. Returns how many requests had been sent when it answered, so that what it is asked after that can be
/// told; none, with the fault said, where the Thread was not let go of or the agent was not asked for its session.
pub(super) fn wake_saying(thread: &mut Thread, rec: &Recording, answer: &Value, message: &str, faults: &mut Vec<String>) -> Option<usize> {
    let name = thread.name();
    let (slept, woke) = (thread.talk.sleeps, thread.talk.wakes.len());
    thread.talk.says(chat::Input::Sleep);
    if thread.talk.sleeps != slept + 1 {
        faults.push(format!("{name}: the agent of a Thread at rest was not let go of"));
        return None;
    }
    say(&mut thread.talk, message);
    if thread.talk.wakes.len() != woke + 1 {
        faults.push(format!("{name}: a message to a Thread that sleeps did not wake its agent"));
        return None;
    }
    let mut init = rec.init.clone();
    init["authMethods"] = json!([]);
    thread.talk.hears(json!({"jsonrpc": "2.0", "id": last_id(&thread.talk), "result": init}));
    let request = thread.talk.sent.last().cloned().unwrap_or(Value::Null);
    if !matches!(request["method"].as_str(), Some("session/load" | "session/resume")) {
        faults.push(format!("{name}: the agent that woke was asked {request} and not for its session"));
        return None;
    }
    let from = thread.talk.sent.len();
    let mut session = answer.clone();
    session["sessionId"] = json!("s1");
    thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": session}));
    thread.hear();
    Some(from)
}

/// What a request that changes a setting asks, as `(setting id, value)`: the `configId` and `value` of a configuration option, the `modeId` and `modelId` of the older requests.
pub(super) fn asked_of(request: &Value) -> (String, String) {
    let params = &request["params"];
    let id = match request["method"].as_str() {
        Some("session/set_mode") => "mode".to_string(),
        Some("session/set_model" | "session/set_session_model") => "model".to_string(),
        _ => params["configId"].as_str().unwrap_or_default().to_string(),
    };
    let value = ["value", "modeId", "modelId"].iter().find_map(|key| params[*key].as_str()).unwrap_or_default().to_string();
    (id, value)
}

/// The agent takes every change that is asked of it from request number `from` on, one answer at a time, until it is asked no more. Returns what was asked, in order.
pub(super) fn take_changes(thread: &mut Thread, from: usize) -> Vec<(String, String)> {
    let mut asked = Vec::new();
    let mut seen = from;
    while seen < thread.talk.sent.len() {
        let request = thread.talk.sent[seen].clone();
        seen += 1;
        if request["method"].as_str().is_some_and(|method| CHANGES.contains(&method)) {
            asked.push(asked_of(&request));
            thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": {}}));
            thread.hear();
        }
    }
    asked
}

/// `answer` as an agent says it that offers no `value` any more, in whichever list: a configuration option, or the older lists of models and modes.
fn without(answer: &Value, value: &str) -> Value {
    let mut said = answer.clone();
    for option in said.get_mut("configOptions").and_then(Value::as_array_mut).into_iter().flatten() {
        let Some(items) = option.get_mut("options").and_then(Value::as_array_mut) else { continue };
        items.retain(|item| item["value"].as_str() != Some(value));
        for group in items.iter_mut().filter_map(|item| item.get_mut("options").and_then(Value::as_array_mut)) {
            group.retain(|inner| inner["value"].as_str() != Some(value));
        }
    }
    if let Some(models) = said.get_mut("models").and_then(|models| models.get_mut("availableModels")).and_then(Value::as_array_mut) {
        models.retain(|model| model["modelId"].as_str() != Some(value));
    }
    if let Some(modes) = said.get_mut("modes").and_then(|modes| modes.get_mut("availableModes")).and_then(Value::as_array_mut) {
        modes.retain(|mode| mode["id"].as_str() != Some(value));
    }
    said
}

#[test]
fn a_thread_that_wakes_asks_its_agent_again_for_what_was_chosen_and_for_what_was_chosen_since() {
    let mut faults = Vec::new();
    let mut tried = Vec::new();
    for agent in WAKING {
        let rec = start_of(agent);
        let mut thread = begin(agent, &rec);
        let name = thread.name();
        let first = choices_of(&thread);
        if first.is_empty() {
            // Grok lists one model and no mode: nothing can be chosen, so there is nothing to ask again.
            continue;
        }
        tried.push(name);
        let tracked = !agent.spec().power.mode_power.is_empty();
        let mut chosen: Vec<(String, String)> = first.iter().map(|(id, _, choice)| (id.clone(), choice.clone())).collect();
        choose(&mut thread, &chosen, &mut faults);
        for (round, message) in [("first", "again"), ("second", "once more")] {
            if round == "second" {
                // The person chooses a third value where the list has one: what is asked of the agent now is what they chose last, and neither what it said at its start nor what they chose first.
                let rows = sendable(&thread.footer());
                let mut changed = Vec::new();
                for (id, original, was) in &first {
                    if let Some((_, third, _)) = rows.iter().find(|(row, value, _)| row == id && value != original && value != was) {
                        changed.push((id.clone(), third.clone()));
                    }
                }
                choose(&mut thread, &changed, &mut faults);
                for (id, third) in changed {
                    if let Some(held) = chosen.iter_mut().find(|(own, _)| *own == id) {
                        held.1 = third;
                    }
                }
            }
            let had = chips_of(&thread);
            let prompts = prompts_sent(&thread.talk).len();
            let Some(from) = wake_saying(&mut thread, &rec, &rec.opened, message, &mut faults) else { break };
            let held_for_access = tracked && chosen.iter().any(|(id, _)| thread.setting(id).is_some_and(|setting| is_kind(setting, "mode")));
            if held_for_access && prompts_sent(&thread.talk).len() != prompts {
                faults.push(format!("{name}: after the {round} wake the message went before the agent had taken the access that the Thread had"));
            }
            let asked = take_changes(&mut thread, from);
            for (id, value) in &chosen {
                if !asked.iter().any(|(own, said)| own == id && said == value) {
                    faults.push(format!("{name}: after the {round} wake the agent was not asked for {value} for {id}, which was chosen; it was asked {asked:?}"));
                }
                let chip = thread.setting(id).map(|setting| setting.current.clone());
                if chip.as_deref() != Some(value.as_str()) {
                    faults.push(format!("{name}: after the {round} wake the chip of {id} says {chip:?}, and {value} was chosen"));
                }
            }
            for (id, value) in &asked {
                let held = had.iter().find(|(own, _)| own == id).map(|(_, value)| value.as_str());
                if held != Some(value.as_str()) {
                    faults.push(format!("{name}: after the {round} wake the agent was asked for {value} for {id}, and the Thread had {held:?}"));
                }
                if asked.iter().filter(|(own, _)| own == id).count() > 1 {
                    faults.push(format!("{name}: after the {round} wake the agent was asked for {id} more than once: {asked:?}"));
                }
            }
            let went = prompts_sent(&thread.talk);
            if went.len() != prompts + 1 || went.last().map(String::as_str) != Some(message) {
                faults.push(format!("{name}: after the {round} wake the message {message:?} was to go once, and the messages that went are {went:?}"));
            }
            if round == "first" {
                thread.talk.update(said("ok"));
                ends_turn(&mut thread.talk, "end_turn");
                thread.hear();
            }
        }
    }
    assert!(tried.len() >= 8, "the agents that have something to choose were not tried: {tried:?}");
    no_faults(faults, "a Thread that woke did not ask its agent for what its person chose");
}

#[test]
fn a_model_that_the_agent_no_longer_offers_when_it_wakes_is_not_asked_for_and_the_chip_says_what_the_agent_holds() {
    let mut faults = Vec::new();
    let mut tried = 0;
    for agent in WAKING {
        let rec = start_of(agent);
        let mut thread = begin(agent, &rec);
        let name = thread.name();
        let Some((id, original, choice)) = choices_of(&thread).into_iter().find(|(id, ..)| thread.setting(id).is_some_and(|setting| is_kind(setting, "model"))) else {
            continue;
        };
        tried += 1;
        choose(&mut thread, &[(id.clone(), choice.clone())], &mut faults);
        let Some(from) = wake_saying(&mut thread, &rec, &without(&rec.opened, &choice), "again", &mut faults) else { continue };
        let asked = take_changes(&mut thread, from);
        if !asked.is_empty() {
            faults.push(format!("{name}: the agent was asked {asked:?} after it said it no longer offers {choice}"));
        }
        let chip = thread.setting(&id).map(|setting| setting.current.clone());
        if chip.as_deref() != Some(original.as_str()) {
            faults.push(format!("{name}: the chip of {id} says {chip:?} after {choice} was left out, and the agent holds {original}"));
        }
        let said: Vec<String> = notes(&thread.events).into_iter().filter(|(text, bad)| *bad && text.contains("is not offered by") && text.contains(&format!("`{choice}`"))).map(|(text, _)| text).collect();
        if said.len() != 1 {
            faults.push(format!("{name}: {} red lines say that {choice} is not offered: {said:?}", said.len()));
        }
        if prompts_sent(&thread.talk).len() != 1 {
            faults.push(format!("{name}: the message that woke the Thread did not go once: {:?}", prompts_sent(&thread.talk)));
        }
    }
    assert!(tried >= 6, "the agents that list more than one model were not tried: {tried}");
    no_faults(faults, "a model that the agent no longer offers was claimed");
}

#[test]
fn an_access_that_the_agent_no_longer_offers_when_it_wakes_is_not_asked_for_and_widens_nothing() {
    // The access that a person chose, which is wider by the agent's own card than the one it comes up in, and that the agent then leaves out: its policy took it away.
    let cases = [(VendorId::Gemini, "yolo"), (VendorId::Antigravity, "accept-edits"), (VendorId::Claude, "bypassPermissions"), (VendorId::Codex, "agent-full-access"), (VendorId::Devin, "bypass")];
    let mut faults = Vec::new();
    for (agent, choice) in cases {
        let rec = start_of(agent);
        let mut thread = begin(agent, &rec);
        let name = thread.name();
        let Some((id, original)) = thread.settings.iter().find(|setting| is_kind(setting, "mode")).map(|setting| (setting.id.clone(), setting.current.clone())) else {
            faults.push(format!("{name}: its recording has no access to choose"));
            continue;
        };
        if !thread.setting(&id).is_some_and(|setting| setting.choices.iter().any(|row| row.value == choice)) {
            faults.push(format!("{name}: its recording lists no {choice} for {id}"));
            continue;
        }
        choose(&mut thread, &[(id.clone(), choice.to_string())], &mut faults);
        let Some(from) = wake_saying(&mut thread, &rec, &without(&rec.opened, choice), "again", &mut faults) else { continue };
        let asked = take_changes(&mut thread, from);
        if !asked.is_empty() {
            faults.push(format!("{name}: the agent was asked {asked:?} after it said it no longer offers {choice}"));
        }
        let chip = thread.setting(&id).map(|setting| setting.current.clone());
        if chip.as_deref() != Some(original.as_str()) {
            faults.push(format!("{name}: the chip of {id} says {chip:?} after {choice} was left out, and the agent holds {original}"));
        }
        let said: Vec<(String, bool)> = notes(&thread.events).into_iter().filter(|(text, _)| text.contains(" now works in ")).collect();
        if said.len() != 1 || said[0].1 {
            faults.push(format!("{name}: a narrower access is said once and quietly, and it was said {said:?}"));
        }
        if prompts_sent(&thread.talk).len() != 1 {
            faults.push(format!("{name}: a narrower access holds nothing, and the messages that went are {:?}", prompts_sent(&thread.talk)));
        }
    }
    no_faults(faults, "an access that the agent no longer offers was claimed or widened");
}
