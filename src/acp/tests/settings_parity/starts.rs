//! What a new Thread starts with. A Thread that begins asks its agent for nothing of its own: the chips say what the agent's answer to `session/new` said, and the first message is
//! run by the agent in just that. Where a start names a model, an effort or a mode (a profile's `--model`, `--effort`, `--mode`, which the Settings page of each agent offers from its
//! card), the word is one the agent listed, and the Thread asks for it in the agent's own words before anything is said; a word that the agent does not list ends the start, and the
//! page must not offer one.

use super::kit::*;
use super::modes::modes_of_agent;
use super::*;
use crate::agent_page::starts::{profile_menus, Part};
use crate::vendors::VendorId;

/// A word of a start that its agent's Thread refuses, with the reason it is offered all the same. Each line is one fact about one agent's page.
const REFUSED: [(VendorId, &str, &str, &str); 11] = [
    (VendorId::Codex, "effort", "minimal", "Codex lists levels for a model after that model is chosen, and the recorded model lists none; a start that names a model and a level asks for the level before the model's answer"),
    (VendorId::Codex, "effort", "low", "as `minimal`"),
    (VendorId::Codex, "effort", "medium", "as `minimal`"),
    (VendorId::Codex, "effort", "high", "as `minimal`"),
    (VendorId::Codex, "effort", "xhigh", "as `minimal`"),
    (VendorId::Pi, "effort", "minimal", "pi lists the levels of the model it is on, and the recorded model lists only `off`"),
    (VendorId::Pi, "effort", "low", "as `minimal`"),
    (VendorId::Pi, "effort", "medium", "as `minimal`"),
    (VendorId::Pi, "effort", "high", "as `minimal`"),
    (VendorId::Pi, "effort", "xhigh", "as `minimal`"),
    (VendorId::Antigravity, "mode", "auto", "its `--mode` flag takes `auto` and the list of its session names default, accept-edits and plan"),
];

#[test]
fn a_new_thread_asks_its_agent_for_nothing_and_shows_what_the_agent_said_it_begins_in() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let asked: Vec<String> = thread.talk.sent_methods().into_iter().filter(|method| CHANGES.contains(&method.as_str())).collect();
        if !asked.is_empty() {
            faults.push(format!("{name}: a new Thread asked its agent for {asked:?} before any person chose anything"));
        }
        for offered in rec.options() {
            let shown = thread.setting(&offered.id).map(|setting| setting.current.clone());
            if shown.is_some_and(|shown| shown != offered.current) {
                faults.push(format!("{name}: {} begins at {:?} for the agent and shows another value", offered.id, offered.current));
            }
        }
        if let Some(list) = modes_of_agent(shape.agent, &rec) {
            let shown = thread.footer().mode.and_then(|mode| mode.rows.iter().find(|row| row.current).map(|row| row.value.clone()));
            if shown.as_deref() != Some(list.current.as_str()) {
                faults.push(format!("{name}: the agent begins in the mode {:?} and the Thread shows {shown:?}", list.current));
            }
        }
    }
    no_faults(faults, "a Thread that begins in another place than its agent");
}

/// How a start that names `word` for `part` ends: nothing said against it, or the sentence that the Thread ends with.
fn started_with(agent: VendorId, rec: &Recording, part: Part, word: &str) -> Result<Vec<Value>, String> {
    let (effort, mode) = if part == Part::Effort { (Some(word.to_string()), None) } else { (None, Some(word.to_string())) };
    crate::acp::options::remember_parsed_choices(effort, mode);
    let thread = begin(agent, rec);
    // A start that did not take what it was given leaves nothing behind for the next one.
    crate::acp::options::take_parsed_choices();
    if thread.talk.exit == Some(1) {
        return Err(thread.talk.screen.trim().to_string());
    }
    Ok(thread.talk.sent.iter().filter(|message| message["method"].as_str().is_some_and(|method| CHANGES.contains(&method))).cloned().collect())
}

#[test]
fn a_start_that_names_a_level_or_a_mode_of_its_card_is_taken_by_the_agent_in_the_agents_own_words() {
    let mut faults = Vec::new();
    let mut started = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let name = shape.agent.spec().display_name;
        let models: Vec<(String, String)> = rec.options().iter().filter(|offered| offered.category == "model").flat_map(|offered| offered.values.clone()).collect();
        for menu in profile_menus(Some(shape.agent), &models, [None; 3]).iter().filter(|menu| matches!(menu.part, Part::Effort | Part::Mode)) {
            for word in menu.choices.iter().filter_map(|choice| choice.value.as_deref()) {
                let excused = REFUSED.iter().any(|(agent, part, own, _)| *agent == shape.agent && *part == menu.part.slug() && *own == word);
                match started_with(shape.agent, &rec, menu.part, word) {
                    Ok(asked) => {
                        started += 1;
                        // The older way of asking for a mode names the mode and not an option.
                        let sent = asked.first().map(|message| {
                            let params = &message["params"];
                            match message["method"].as_str() {
                                Some("session/set_mode") => ("mode".to_string(), params["modeId"].as_str().unwrap_or_default().to_string()),
                                _ => (params["configId"].as_str().unwrap_or_default().to_string(), params["value"].as_str().unwrap_or_default().to_string()),
                            }
                        });
                        let own_id = match menu.part {
                            Part::Mode => modes_of_agent(shape.agent, &rec).map(|list| list.id),
                            _ => rec.options().into_iter().find(|offered| offered.category == "thought_level").map(|offered| offered.id),
                        };
                        match (&sent, own_id) {
                            (Some((config, value)), Some(own_id)) if *config == own_id && value.eq_ignore_ascii_case(word) => {}
                            (None, _) if asked.is_empty() => {}
                            (sent, own_id) => faults.push(format!("{name}: a start with the {} {word:?} asks {sent:?}, and the agent's own option is {own_id:?}", menu.part.slug())),
                        }
                    }
                    Err(said) if !excused => faults.push(format!("{name}: the Settings page offers to start with the {} {word:?}, and the Thread ends with: {said}", menu.part.slug())),
                    Err(_) => {}
                }
            }
        }
    }
    no_faults(faults, "a start that its own page offers and its agent refuses");
    assert!(started >= 20, "only {started} starts were tried");
}

#[test]
fn an_agent_that_says_the_model_it_is_on_and_lists_no_other_has_that_model_on_its_menu_and_chip() {
    let mut faults = Vec::new();
    let mut seen = 0;
    for shape in &CANON {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        for offered in rec.options().iter().filter(|offered| offered.category == "model" && offered.values.is_empty() && !offered.current.is_empty()) {
            seen += 1;
            let rows: Vec<(String, bool)> = thread.footer().model.map(|model| model.rows.iter().map(|row| (row.value.clone(), row.current)).collect()).unwrap_or_default();
            if rows != [(offered.current.clone(), true)] {
                faults.push(format!("{name}: the agent says it is on {:?} and lists no other, and the menu of its model has {rows:?}", offered.current));
            }
        }
    }
    assert!(seen >= 1, "no recording lists a model with nothing else to choose");
    no_faults(faults, "a model that the agent says and the Thread does not");
}
