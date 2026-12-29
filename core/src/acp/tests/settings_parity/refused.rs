//! What a Thread that wakes does when its agent will not take what the Thread had, or says late what it began in. The chips that a person moved are asked of the agent again, once (`restore.rs`); here the agent
//! refuses, or speaks before it has answered. A model that is refused is said once, in the agent's own words, the chip goes back to the model that the agent holds, and the next wake asks nothing for it, so that
//! a refusal is no loop. A word of the agent about the model that it began in, said before it has answered the model that the Thread had, is not the agent undoing it. An access that the Thread had, narrower
//! than the one the agent comes up in, and that the agent refuses, is never replaced by the wider one in silence: what waits is held for the person (`engine/scope.rs`).
//!
//! Held against the recorded start of each agent that comes back to a session, with a stand-in that refuses in the words below. What a real agent says to a refused or a late change is not held here, and nothing
//! runs an agent.

use super::super::dialect_helpers::ends_turn;
use super::kit::*;
use super::restore::{WAKING, asked_of, choices_of, choose, is_kind, start_of, wake_saying};
use super::*;
use crate::vendors::power::{Level, mode_level};

/// What the stand-in says when it refuses a change: the agent's own sentence, which the Thread repeats.
const WORDS: &str = "that is not available on this plan";

/// The change requests that were sent from request number `from` on, in order, as `(setting id, value)`.
fn changes_since(thread: &Thread, from: usize) -> Vec<(String, String)> {
    thread.talk.sent[from..].iter().filter(|request| request["method"].as_str().is_some_and(|method| CHANGES.contains(&method))).map(asked_of).collect()
}

/// The agent refuses every change that is asked of it from request number `from` on, one answer at a time, until it is asked no more. Returns what was asked, in order.
fn refuse_changes(thread: &mut Thread, from: usize) -> Vec<(String, String)> {
    let mut asked = Vec::new();
    let mut seen = from;
    while seen < thread.talk.sent.len() {
        let request = thread.talk.sent[seen].clone();
        seen += 1;
        if request["method"].as_str().is_some_and(|method| CHANGES.contains(&method)) {
            asked.push(asked_of(&request));
            thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "error": {"code": -32602, "message": WORDS}}));
            thread.hear();
        }
    }
    asked
}

#[test]
fn a_model_that_a_woken_agent_refuses_is_said_once_in_its_words_and_the_next_wake_does_not_ask_for_it_again() {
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
        let Some(from) = wake_saying(&mut thread, &rec, &rec.opened, "again", &mut faults) else { continue };
        let asked = refuse_changes(&mut thread, from);
        if asked.iter().filter(|(own, value)| *own == id && *value == choice).count() != 1 {
            faults.push(format!("{name}: after the wake the agent was to be asked once for {choice} for {id}, and it was asked {asked:?}"));
        }
        let chip = thread.setting(&id).map(|setting| setting.current.clone());
        if chip.as_deref() != Some(original.as_str()) {
            faults.push(format!("{name}: the agent refused {choice}, and the chip of {id} says {chip:?} where the agent holds {original}"));
        }
        let lines: Vec<(String, bool)> =
            notes(&thread.events).into_iter().filter(|(text, _)| text.contains(&format!("did not change to {choice}")) && text.contains(WORDS)).collect();
        if lines.len() != 1 || !lines[0].1 {
            faults.push(format!("{name}: the refusal of {choice} is one red line in the agent's own words, and it was said {lines:?}"));
        }
        if prompts_sent(&thread.talk) != ["again"] {
            faults.push(format!("{name}: the message that woke the Thread did not go once: {:?}", prompts_sent(&thread.talk)));
        }
        // The turn ends and the agent is let go of again: what it holds is what the chips say, so nothing is left to ask of it.
        thread.talk.update(said("ok"));
        ends_turn(&mut thread.talk, "end_turn");
        thread.hear();
        let Some(from) = wake_saying(&mut thread, &rec, &rec.opened, "once more", &mut faults) else { continue };
        let again = changes_since(&thread, from);
        if !again.is_empty() {
            faults.push(format!("{name}: the next wake asked {again:?} of an agent that holds what the chips say"));
        }
        if prompts_sent(&thread.talk) != ["again", "once more"] {
            faults.push(format!("{name}: the messages that went are {:?}", prompts_sent(&thread.talk)));
        }
    }
    assert!(tried >= 4, "the agents that list more than one model were not tried: {tried}");
    no_faults(faults, "a model that a woken agent refused was claimed, said twice or asked again");
}

#[test]
fn what_a_woken_agent_says_of_the_model_it_began_in_before_it_answers_the_model_the_thread_had_does_not_undo_it() {
    let mut faults = Vec::new();
    let mut tried = 0;
    for agent in WAKING {
        let rec = start_of(agent);
        // An agent that lists its model among its options says them again as an update of them; one that lists its models the older way has no such word to say.
        let Some(options) = rec.opened.get("configOptions").cloned().filter(|options| options.as_array().is_some_and(|list| !list.is_empty())) else { continue };
        let mut thread = begin(agent, &rec);
        let name = thread.name();
        let Some((id, original, choice)) = choices_of(&thread).into_iter().find(|(id, ..)| thread.setting(id).is_some_and(|setting| is_kind(setting, "model"))) else {
            continue;
        };
        if !options.as_array().is_some_and(|list| list.iter().any(|option| option["id"] == id.as_str())) {
            continue;
        }
        tried += 1;
        choose(&mut thread, &[(id.clone(), choice.clone())], &mut faults);
        let Some(from) = wake_saying(&mut thread, &rec, &rec.opened, "again", &mut faults) else { continue };
        let Some(request) = thread.talk.sent[from..].iter().find(|request| request["method"].as_str().is_some_and(|method| CHANGES.contains(&method)) && asked_of(request) == (id.clone(), choice.clone())).cloned()
        else {
            faults.push(format!("{name}: after the wake the agent was not asked for {choice} for {id}"));
            continue;
        };
        // It says its options as it began in them, with the model that it holds, while the change waits for its answer.
        thread.talk.update(json!({"sessionUpdate": "config_option_update", "configOptions": options}));
        thread.hear();
        let chip = thread.setting(&id).map(|setting| setting.current.clone());
        if chip.as_deref() != Some(choice.as_str()) {
            faults.push(format!("{name}: the agent said that it holds {original} before it answered {choice}, and the chip of {id} says {chip:?}"));
        }
        thread.talk.hears(json!({"jsonrpc": "2.0", "id": request["id"].clone(), "result": {}}));
        thread.hear();
        let chip = thread.setting(&id).map(|setting| setting.current.clone());
        if chip.as_deref() != Some(choice.as_str()) {
            faults.push(format!("{name}: the agent took {choice}, and the chip of {id} says {chip:?}"));
        }
        if prompts_sent(&thread.talk) != ["again"] {
            faults.push(format!("{name}: the message that woke the Thread did not go once: {:?}", prompts_sent(&thread.talk)));
        }
    }
    assert!(tried >= 3, "the agents that list their model among their options were not tried: {tried}");
    no_faults(faults, "a word of a woken agent about the model it began in undid what the Thread had");
}

#[test]
fn an_access_that_the_thread_had_and_a_woken_agent_refuses_is_not_replaced_by_a_wider_one_in_silence() {
    let mut faults = Vec::new();
    let mut tried = Vec::new();
    for agent in WAKING {
        let card = agent.spec();
        if card.power.mode_power.is_empty() {
            continue;
        }
        let rec = start_of(agent);
        let mut thread = begin(agent, &rec);
        let name = thread.name();
        let Some(mode) = thread.settings.iter().find(|setting| setting.id == "mode").or_else(|| thread.settings.iter().find(|setting| setting.category == "mode")) else {
            continue;
        };
        let (id, default) = (mode.id.clone(), mode.current.clone());
        // The access that the agent comes up in is not one that the card ranks as asking for everything (a Thread that had the narrowest has no wider to be given), and the Thread had one that it does.
        if mode_level(card, &default) == Level::Safe {
            continue;
        }
        let Some(narrow) = mode.choices.iter().map(|row| row.value.clone()).find(|value| *value != default && mode_level(card, value) == Level::Safe) else { continue };
        tried.push(name);
        choose(&mut thread, &[(id.clone(), narrow.clone())], &mut faults);
        let Some(from) = wake_saying(&mut thread, &rec, &rec.opened, "again", &mut faults) else { continue };
        let asked = refuse_changes(&mut thread, from);
        if !asked.iter().any(|(own, value)| *own == id && *value == narrow) {
            faults.push(format!("{name}: after the wake the agent was to be asked for {narrow} for {id}, which the Thread had, and it was asked {asked:?}"));
        }
        let told: Vec<(String, bool)> = notes(&thread.events).into_iter().filter(|(text, _)| text.contains(" now works in ") || text.contains("does not say what access")).collect();
        if told.len() != 1 || !told[0].1 {
            faults.push(format!("{name}: the agent refused {narrow}: one red line was to say what the agent has and what the Thread had, and it said {told:?}"));
        }
        let chip = thread.setting(&id).map(|setting| setting.current.clone());
        if chip.as_deref() != Some(default.as_str()) {
            faults.push(format!("{name}: the chip of {id} says {chip:?} after the refusal, and the agent holds {default}"));
        }
        if !prompts_sent(&thread.talk).is_empty() {
            faults.push(format!("{name}: the message that woke the Thread went in an access that the agent would not take back: {:?}", prompts_sent(&thread.talk)));
        }
        if thread.talk.engine.queued_words() != ["again"] {
            faults.push(format!("{name}: the message that woke the Thread waits for the person, and the queue is {:?}", thread.talk.engine.queued_words()));
        }
        // Send now is the person's word for the access that the agent has: the message goes, once.
        thread.talk.says(chat::Input::SendNow { at: 0, text: "again".into() });
        if prompts_sent(&thread.talk) != ["again"] {
            faults.push(format!("{name}: Send now was to send the message once, and the messages that went are {:?}", prompts_sent(&thread.talk)));
        }
    }
    assert!(tried.len() >= 4, "the agents that come up in an access wider than the narrowest were not tried: {tried:?}");
    no_faults(faults, "an access that a woken agent refused was widened without a word");
}
