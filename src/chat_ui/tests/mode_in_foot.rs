//! The chip of the mode stands in the foot line, and the menu of the model says the mode a second time only where the chip is not there (the owner's A933d: «режим
//! повторяется в меню модели»). The row of the mode below the second hairline is the way to it for a pane whose foot line has no room for the chip, which is then
//! behind the overflow of that line (`slots::Plan::behind`); where the chip stands, the row is gone. As data, with no window: every agent of `chat_options::fixtures`.

use super::form_calm_rule::{agents, footer_of};
use crate::chat_options::Footer;
use crate::chat_ui::calm::{self, Calm, Facts, Lower};
use crate::chat_ui::slots::Slot;

/// What the rule says of a Thread that has told nothing but its settings, when the foot line left `behind` its overflow.
fn plan_with(footer: &Footer, behind: &[Slot]) -> Calm {
    calm::plan(&Facts { footer, usage: None, left: None, door: None, plugins: &[], foot_behind: behind })
}

#[test]
fn where_the_foot_line_holds_the_chip_of_the_mode_the_menu_of_the_model_has_no_row_of_it_and_where_it_has_no_room_the_row_is_the_way_to_it() {
    let mut with_a_mode = 0;
    for (case, who, said) in agents() {
        let footer = footer_of(who, &said);
        if footer.mode.is_none() {
            continue;
        }
        with_a_mode += 1;
        // The chip stands in the foot line (nothing of it is behind the overflow): one door to the mode, and it is the chip.
        let held = plan_with(&footer, &[]);
        assert!(held.has(Slot::Mode), "{case}: the chip is in the foot line");
        assert!(!held.lower.contains(&Lower::Mode), "{case}: the chip is there, so the menu of the model has no second door to the mode: {:?}", held.lower);
        // Other controls behind the overflow leave the chip where it is.
        let others = plan_with(&footer, &[Slot::Other(0), Slot::Ring, Slot::Voice]);
        assert!(!others.lower.contains(&Lower::Mode), "{case}: it is the chip that has no room that is told, not any control: {:?}", others.lower);
        // The chip has no room: it is a menu in the list behind the overflow, and the row of the model's menu is a way to it as well, where it was, first of the rows.
        let lost = plan_with(&footer, &[Slot::Mode]);
        assert!(lost.has(Slot::Mode), "{case}: the rule still has the chip: it is the foot line that has no room for it");
        assert_eq!(lost.lower.contains(&Lower::Mode), footer.model.is_some(), "{case}: no chip, so the menu of the model has the row: {:?}", lost.lower);
        if footer.model.is_some() {
            assert_eq!(lost.lower.first(), Some(&Lower::Mode), "{case}: first of the rows below the second hairline, where it stood");
        }
    }
    assert!(with_a_mode >= 8, "most of the agents of the fixtures have a mode: {with_a_mode}");
}
