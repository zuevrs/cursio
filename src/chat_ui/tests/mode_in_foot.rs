//! The mode is no chip of the card's row: it is the first row below the second hairline of the first menu of the model, for every agent that has one (the owner's A1399: ONE chip
//! of what the agent is set to, and the mode inside its menu). As data, with no window: every agent of `chat_options::fixtures`.

use super::form_calm_rule::{agents, footer_of};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::calm::{self, Facts, Lower};
use crate::chat_ui::slots::Slot;

#[test]
fn the_mode_is_the_first_row_below_the_second_hairline_of_the_model_menu_for_each_agent_that_has_one_and_never_a_chip_of_the_card_row() {
    let mut with_a_mode = 0;
    for (case, who, said) in agents() {
        let footer = footer_of(who, &said);
        let plan = calm::plan(&Facts { footer: &footer, usage: None, left: None, door: None, plugins: &[], access: None });
        assert!(!plan.has(Slot::Mode), "{case}: the mode is no chip of the card's row: {:?}", plan.bar);
        if footer.mode.is_none() {
            assert!(!plan.lower.contains(&Lower::Mode), "{case}: no mode, no row of it: {:?}", plan.lower);
            continue;
        }
        with_a_mode += 1;
        assert!(footer.model.is_some(), "{case}: an agent that has a mode has the chip of the model to hold it, even when it says no model");
        // MENDED to the new fact: Fast mode, where the agent has one, stands before the mode in the order of the fixed row that both are buttons of.
        let after_fast = plan.lower.iter().find(|row| **row != Lower::Fast);
        assert_eq!(after_fast, Some(&Lower::Mode), "{case}: first of the rows below the second hairline but Fast mode: {:?}", plan.lower);
    }
    assert!(with_a_mode >= 8, "most of the agents of the fixtures have a mode: {with_a_mode}");
}

#[test]
fn an_agent_that_has_a_mode_and_has_told_no_name_has_a_chip_of_the_model_that_holds_it() {
    let mode = fixtures::learned(&fixtures::claude_code());
    let footer = crate::chat_options::footer("", &mode);
    assert!(footer.mode.is_some(), "the fixture has a mode");
    assert!(footer.model.is_some(), "a nameless agent with a mode has a chip: the mode is a row of its menu and no chip of the bar");
    let plan = calm::plan(&Facts { footer: &footer, usage: None, left: None, door: None, plugins: &[], access: None });
    assert_eq!(plan.lower.iter().find(|row| **row != Lower::Fast), Some(&Lower::Mode));
}
