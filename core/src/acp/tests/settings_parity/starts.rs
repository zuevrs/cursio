//! What a new Thread starts with. A Thread that begins asks its agent for nothing of its own: the chips say what the agent's answer to `session/new` said, and the first message is
//! run by the agent in just that. Where a start names a model, an effort or a mode (a profile's `--model`, `--effort`, `--mode`), the word is one the agent listed, and the Thread asks for
//! it in the agent's own words before anything is said; a model or a mode that the agent does not list ends the start, and an effort that it does not list is left out. Which words the Settings page of an agent offers is the window's to hold
//! against these lists: a test of the engine does not name the page.

use super::kit::*;
use super::modes::modes_of_agent;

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
