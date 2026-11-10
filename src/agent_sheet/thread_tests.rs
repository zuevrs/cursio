//! What a Thread that is open holds for the keys of Codex's card that its own chips stand against (`Facts::thread_uses`): the page says it beside the
//! control (`This Thread uses X`), from the Thread's own options and from nothing in the file. No test reads the real home or starts a real agent.

use super::test_home::TestHome as Home;
use super::*;
use crate::chat::{Choose, Setting as ThreadOption};

fn choose(value: &str, name: &str) -> Choose {
    Choose { value: value.to_string(), name: name.to_string(), note: String::new(), group: String::new() }
}

fn option(id: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> ThreadOption {
    ThreadOption {
        id: id.to_string(),
        name: id.to_string(),
        category: category.to_string(),
        current: current.to_string(),
        choices: choices.iter().map(|(value, name)| choose(value, name)).collect(),
        note: String::new(),
    }
}

/// The options of a Thread of Codex's adapter, of the shapes that the adapter's own options have: a Mode that stands for approval and sandbox together,
/// and the level of reasoning.
fn adapter() -> Vec<ThreadOption> {
    vec![
        option("mode", "mode", "auto", &[("read-only", "Read Only"), ("auto", "Auto"), ("full-access", "Full Access")]),
        option("reasoning_effort", "thought_level", "high", &[("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra High")]),
    ]
}

fn uses(facts: &Facts, options: &[ThreadOption]) -> Vec<(&'static str, String)> {
    facts.thread_uses(options)
}

#[test]
fn the_mode_chip_stands_against_approval_and_sandbox_and_the_level_chip_against_the_level() {
    let home = Home::new("thread-uses");
    // The file says other things: what the Thread holds is not read from it.
    home.write(".codex/config.toml", "approval_policy = \"never\"\nsandbox_mode = \"read-only\"\nmodel_reasoning_effort = \"low\"\n");
    let facts = home.facts(VendorId::Codex);
    let said: Vec<(&str, String)> = uses(&facts, &adapter());
    assert_eq!(said, [("approval", "Auto".to_string()), ("sandbox", "Auto".to_string()), ("effort", "High".to_string())]);
    // The network switch has no chip in the Thread, and neither has the model.
    assert!(said.iter().all(|(id, _)| *id != "network" && *id != "model"), "{said:?}");
}

#[test]
fn a_chip_that_the_thread_does_not_have_gives_nothing_and_an_option_with_no_category_is_found_by_its_id() {
    let home = Home::new("thread-uses-fewer");
    let facts = home.facts(VendorId::Codex);
    assert!(uses(&facts, &[]).is_empty(), "a Thread with no options says nothing");
    let level = adapter().remove(1);
    assert_eq!(uses(&facts, std::slice::from_ref(&level)), [("effort", "High".to_string())], "only the chip that is there");
    // An agent that does not say what an option is for is found by the option's own id.
    let mut mode = adapter().remove(0);
    mode.category.clear();
    assert_eq!(uses(&facts, std::slice::from_ref(&mode)), [("approval", "Auto".to_string()), ("sandbox", "Auto".to_string())]);
    // A value that the option's choices do not list is said as it stands, and one with no words says nothing.
    mode.current = "custom".to_string();
    assert_eq!(uses(&facts, std::slice::from_ref(&mode))[0].1, "custom");
    mode.current = "  ".to_string();
    assert!(uses(&facts, std::slice::from_ref(&mode)).is_empty());
}

#[test]
fn an_agent_whose_card_has_no_key_for_a_chip_to_stand_against_has_none_whatever_the_thread_holds() {
    for vendor in VendorId::ALL {
        if vendor == VendorId::Codex || vendor.spec().settings_sheet.is_none() {
            continue;
        }
        let facts = Home::new("thread-uses-others").facts(vendor);
        assert!(uses(&facts, &adapter()).is_empty(), "{vendor:?}: only a key that is written has a chip that stands against it");
    }
}

#[test]
fn every_chip_the_card_stands_a_key_against_is_one_of_the_two_categories_that_the_window_reads() {
    // `thread` names a category of the Thread's own options. A new word here would stand against nothing; the window knows these two.
    let mut seen = Vec::new();
    for vendor in VendorId::ALL {
        let Some(sheet) = vendor.spec().settings_sheet else { continue };
        for key in sheet.keys {
            if let KeyKind::Pick(pick) = key.kind {
                if let Some(category) = pick.thread {
                    assert!(category == "mode" || category == "thought_level", "{vendor:?} {}: {category}", key.id);
                    seen.push((key.id, category));
                }
            }
        }
    }
    assert_eq!(seen, [("approval", "mode"), ("sandbox", "mode"), ("effort", "thought_level")]);
}
