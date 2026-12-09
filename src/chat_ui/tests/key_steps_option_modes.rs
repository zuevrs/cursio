//! The key that steps the mode (`key_steps`) never steps into the mode that asks about nothing, and finds that mode as the menu of the mode finds the kind of a row: by the values of the `Mode`
//! setting and, for an agent whose mode is an option of its own, by the values of that option under its id. It looked only under the first, so an agent whose card names the second had no mode passed over.

use crate::chat_ui::key_steps::{after, opens_everything};
use crate::vendors::{ModeKind, ModeLook};

const LOOK: ModeLook = ModeLook {
    modes: &[("bypass", ModeKind::FullAccess), ("careful", ModeKind::AsksFirst)],
    others: &[("autonomy", "open", ModeKind::FullAccess), ("autonomy", "reads", ModeKind::ReadOnly)],
};

#[test]
fn the_mode_that_asks_nothing_is_found_under_either_list_of_the_card() {
    assert!(opens_everything(LOOK, "mode", "bypass"), "a value of the `Mode` setting");
    assert!(opens_everything(LOOK, "autonomy", "open"), "a value of the option that is the mode");
    assert!(!opens_everything(LOOK, "autonomy", "reads"), "a mode that only reads is not one that asks nothing");
    assert!(!opens_everything(LOOK, "mode", "careful"));
    assert!(!opens_everything(LOOK, "model", "open"), "the same value of another setting is nobody's");
    assert!(!opens_everything(LOOK, "autonomy", "unknown"));
}

#[test]
fn the_walk_of_the_key_goes_round_the_rows_of_an_option_that_is_the_mode_and_passes_over_the_one_that_asks_nothing() {
    let values = ["reads", "open", "careful-not-named"];
    let passed = |place: usize| opens_everything(LOOK, "autonomy", values[place]);
    assert_eq!(after(values.len(), Some(0), passed), Some(2), "from the first the key goes past `open` to the third");
    assert_eq!(after(values.len(), Some(2), passed), Some(0), "and round to the first after the last");
    assert_eq!(after(values.len(), Some(1), passed), Some(2), "a mode that is on and is passed over is stepped away from all the same");
}
