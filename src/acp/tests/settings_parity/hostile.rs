//! A list that changes under the Thread's feet. An agent may take a value away from one of its options while the Thread is open (a plan that ends, a model that goes), add one
//! (a new level), say that it has no options any more, or say them only after the session began. In each case what the Thread shows is what the agent last said: no row asks for a
//! value that went, a value that came has its row, nothing stands for what the agent no longer lists, and a list that comes late makes the same controls as one that came with the
//! session. The lists are the recorded ones of the agents that list their settings as options, edited the way the case says; an agent that lists only its modes and models the
//! older way (a `modes` or `models` object in its answer to `session/new`) has no message that changes them, so none of these cases can happen to it.

use super::kit::*;
use super::offered::{controls_vs_settings, learned_vs_offered, lit_vs_current};
use super::*;

/// The `session/update` that says `options` as the agent's whole list.
fn update_of(options: &Value) -> Value {
    json!({"sessionUpdate": "config_option_update", "configOptions": options})
}

/// `rec` with the options of its start replaced by `options`.
fn with_options(rec: &Recording, options: &Value) -> Recording {
    let mut rec = rec.clone();
    rec.opened["configOptions"] = options.clone();
    rec
}

/// The list that holds an option's values: its own, or the last group's where the agent groups them.
fn values_of(option: &mut Value) -> Option<&mut Vec<Value>> {
    let list = option.get_mut("options")?.as_array_mut()?;
    if list.last().is_some_and(|item| item.get("options").is_some()) {
        return list.last_mut()?.get_mut("options")?.as_array_mut();
    }
    Some(list)
}

/// The option as the agent would say it after it lost its last value (the current one is moved to the first that is left, as an agent that took it away would).
fn lose_last(option: &mut Value) {
    if option["type"] == "boolean" {
        return;
    }
    let (gone, first) = {
        let Some(list) = values_of(option) else { return };
        if list.len() < 2 {
            return;
        }
        let gone = list.pop().map(|item| item["value"].clone()).unwrap_or(Value::Null);
        (gone, list.first().map(|item| item["value"].clone()).unwrap_or(Value::Null))
    };
    if option["currentValue"] == gone {
        option["currentValue"] = first;
    }
}

/// The value that an agent adds in the case of `gain_one`.
const NEW_VALUE: &str = "a-value-it-added-later";

/// The option as the agent would say it after it gained a value at the end.
fn gain_one(option: &mut Value) {
    if option["type"] == "boolean" {
        return;
    }
    if let Some(list) = values_of(option) {
        list.push(json!({"value": NEW_VALUE, "name": "Added later"}));
    }
}

/// The recorded options of a start as a list that can be edited: none for an agent that lists its settings only the older way.
fn options_of(rec: &Recording) -> Option<Value> {
    let options = rec.opened.get("configOptions")?;
    options.as_array().filter(|list| !list.is_empty()).map(|_| options.clone())
}

/// The three checks of every state: what the agent last listed is what was learned, every learned value has its row and no row stands for another, and the lit rows are where the agent is.
fn consistent(thread: &Thread, rec: &Recording, after: &str, faults: &mut Vec<String>) {
    let name = thread.name();
    faults.extend(learned_vs_offered(thread, rec).into_iter().map(|line| format!("{name}: {after}: {line}")));
    faults.extend(controls_vs_settings(thread).into_iter().map(|line| format!("{name}: {after}: {line}")));
    faults.extend(lit_vs_current(thread).into_iter().map(|line| format!("{name}: {after}: {line}")));
}

#[test]
fn a_list_that_loses_a_value_loses_its_row_and_no_chip_shows_the_value_that_went() {
    let mut faults = Vec::new();
    let mut tried = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let Some(mut options) = options_of(&rec) else { continue };
        options.as_array_mut().into_iter().flatten().for_each(lose_last);
        let mut thread = begin(shape.agent, &rec);
        thread.talk.update(update_of(&options));
        thread.hear();
        tried += 1;
        consistent(&thread, &with_options(&rec, &options), "after the agent took a value away", &mut faults);
    }
    assert!(tried >= 8, "only {tried} agents list options as options");
    no_faults(faults, "a Thread that still offers, or shows, what its agent took away");
}

#[test]
fn a_list_that_gains_a_value_gets_a_row_that_asks_for_it_in_the_agents_own_words() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let Some(mut options) = options_of(&rec) else { continue };
        let before = begin(shape.agent, &rec);
        let shown_before = sendable(&before.footer());
        options.as_array_mut().into_iter().flatten().for_each(gain_one);
        let mut thread = begin(shape.agent, &rec);
        thread.talk.update(update_of(&options));
        thread.hear();
        let name = thread.name();
        consistent(&thread, &with_options(&rec, &options), "after the agent added a value", &mut faults);
        // Where the Thread draws a control for the option at all, the new value is a row of it, and choosing it asks the agent for that very value.
        let rows = sendable(&thread.footer());
        for option in options.as_array().into_iter().flatten().filter(|option| option["type"] != "boolean") {
            let id = option["id"].as_str().unwrap_or_default();
            if option["options"].as_array().is_none_or(|list| list.is_empty()) || !shown_before.iter().any(|(shown, _, _)| shown == id) {
                continue;
            }
            if !rows.iter().any(|(shown, value, _)| shown == id && value == NEW_VALUE) {
                faults.push(format!("{name}: no row asks for the value that {id} gained"));
            }
        }
    }
    no_faults(faults, "a Thread that does not offer what its agent added");
}

#[test]
fn a_list_that_comes_back_empty_leaves_no_row_for_a_value_the_agent_never_listed() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let Some(options) = options_of(&rec) else { continue };
        let mut thread = begin(shape.agent, &rec);
        let name = thread.name();
        // MENDED to the new fact: the value that the agent says is on is said too, even by an option that lists no values (Devin's model lists none, and its row is made from the value that is on).
        let listed: Vec<(String, String)> = rec
            .options()
            .iter()
            .flat_map(|offered| offered.values.iter().map(|(value, _)| value.clone()).chain(std::iter::once(offered.current.clone())).map(|value| (offered.id.clone(), value)).collect::<Vec<_>>())
            .collect();
        thread.talk.update(update_of(&json!([])));
        thread.hear();
        faults.extend(controls_vs_settings(&thread).into_iter().map(|line| format!("{name}: after an empty list: {line}")));
        faults.extend(lit_vs_current(&thread).into_iter().map(|line| format!("{name}: after an empty list: {line}")));
        for (id, value, place) in sendable(&thread.footer()) {
            if !listed.iter().any(|(own, listed_value)| *own == id && *listed_value == value) && !options.as_array().into_iter().flatten().any(|option| option["id"] == id.as_str() && option["type"] == "boolean") {
                faults.push(format!("{name}: after an empty list a row ({place}) still asks for {value} of {id}, which the agent never listed"));
            }
        }
    }
    no_faults(faults, "a Thread that is left with what the agent never said");
}

#[test]
fn a_list_that_comes_after_the_session_began_makes_the_controls_that_one_with_the_session_makes() {
    let mut faults = Vec::new();
    let mut tried = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let Some(options) = options_of(&rec) else { continue };
        let name = shape.agent.spec().display_name;
        // The session answers with nothing about its settings; the list comes as an update afterwards.
        let mut late = rec.clone();
        if let Some(opened) = late.opened.as_object_mut() {
            for key in ["configOptions", "modes", "models"] {
                opened.remove(key);
            }
        }
        let mut thread = begin(shape.agent, &late);
        if !thread.settings.is_empty() {
            faults.push(format!("{name}: the Thread shows {} settings before the agent said any", thread.settings.len()));
        }
        let before_list = sendable(&thread.footer());
        if !before_list.is_empty() {
            faults.push(format!("{name}: the footer has {} rows that send something before the agent said any setting", before_list.len()));
        }
        thread.talk.update(update_of(&options));
        thread.hear();
        tried += 1;
        consistent(&thread, &rec, "after the list came late", &mut faults);
        let together = begin(shape.agent, &rec);
        let (mine, theirs) = (sendable(&thread.footer()), sendable(&together.footer()));
        if mine != theirs {
            faults.push(format!("{name}: a list that came late makes {} rows and one that came with the session makes {}", mine.len(), theirs.len()));
        }
    }
    assert!(tried >= 8, "only {tried} agents list options as options");
    no_faults(faults, "a Thread that makes other controls from a list that comes late");
}
