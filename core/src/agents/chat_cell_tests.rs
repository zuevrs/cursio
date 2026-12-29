//! Which agents the palette starts as a Thread unless the settings say otherwise (b3242): the cell `starts_as_thread` of the card says it, and `starts_as_chat_unless_told` reads the cell. A pair of
//! names did before, and the cell of one of the two said the other thing, so that what `cursio doctor` printed of an agent was not what the window did with it.

use super::*;
use crate::vendors::VendorId;

#[test]
fn the_card_says_what_the_palette_does_for_every_agent_that_has_a_card() {
    for id in VendorId::ALL {
        let card = id.spec();
        assert_eq!(
            starts_as_chat_unless_told(card.display_name),
            card.starts_as_thread,
            "{}: the cell `starts_as_thread` of its card and the start of its entry in the palette disagree",
            card.key
        );
    }
}

#[test]
fn a_card_is_found_by_its_name_whatever_the_case_and_nothing_else_is_taken_for_it() {
    for id in VendorId::ALL {
        let card = id.spec();
        for name in [card.display_name.to_ascii_uppercase(), card.display_name.to_ascii_lowercase()] {
            assert_eq!(starts_as_chat_unless_told(&name), card.starts_as_thread, "{name}");
        }
    }
    // The name of the chat form of an agent, the name that the user gives to an agent of their own, and no name are no card's name.
    for name in ["omp (ACP)", "dsh (ACP)", "omp 14.2", "My own agent", " omp", ""] {
        assert!(!starts_as_chat_unless_told(name), "{name:?} is no card's name");
    }
}

#[test]
fn the_agents_that_start_as_a_thread_in_a_new_tab_are_the_ones_that_speak_acp_themselves() {
    // A card that starts as a Thread has a way to be started over ACP that is its own (`omp --mode rpc`, `dsh --profile acp`): a Thread of it is not a wrapper round another program.
    for id in VendorId::ALL {
        let card = id.spec();
        if card.starts_as_thread {
            assert!(card.default_acp_command.is_some(), "{}: it starts as a Thread, so it has a command to be started as one", card.key);
        }
    }
}
