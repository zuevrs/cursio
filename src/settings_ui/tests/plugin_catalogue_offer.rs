//! What the line of a catalogue entry offers at its right (`plugins_list::offer`): a button for what can be done, and for a plugin that is here and up to date a word for its state and no button.

use super::*;
use plugins_list::{offer, Offer};

#[test]
fn only_a_plugin_that_is_here_and_up_to_date_and_idle_has_a_word_in_place_of_a_button() {
    // What stands for what can be done is a button; a plugin that has nothing to be done with it says `Installed` and is not given a button that cannot be pressed.
    for bits in 0..16u8 {
        let (installed, behind, installing, updating) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
        let said = offer(installed, behind, installing, updating);
        let nothing_to_do = installed && !behind && !installing && !updating;
        assert_eq!(said == Offer::Here, nothing_to_do, "installed {installed}, newer one out {behind}, installing {installing}, updating {updating}: {said:?}");
    }
}

#[test]
fn each_state_of_an_entry_offers_the_one_thing_that_fits_it() {
    // (here, a newer one is out, being put in now, being updated now) and what the line offers.
    let table = [
        ((false, false, false, false), Offer::Install),
        ((true, false, false, false), Offer::Here),
        ((true, true, false, false), Offer::Update),
        ((false, false, true, false), Offer::Installing),
        ((true, true, false, true), Offer::Updating),
        // A job that runs is said first, even for a plugin that stands up to date, so the line does not say `Installed` while it is being put in again.
        ((true, false, true, false), Offer::Installing),
        ((true, false, false, true), Offer::Updating),
    ];
    for ((installed, behind, installing, updating), want) in table {
        assert_eq!(offer(installed, behind, installing, updating), want, "installed {installed}, newer one out {behind}, installing {installing}, updating {updating}");
    }
}
