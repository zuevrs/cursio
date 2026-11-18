//! What the model's chip opens in a Thread that the window can switch to another agent, as data (`model_menu::opens_in_thread`; his A994 on b2224, b2257 and b2320): the first menu with its row
//! of tabs for an agent that has one list to show wherever the tabs are, for an agent with nothing to choose while the first menu is wished, and the chip as the agent's own rows make it
//! where they are not.

use crate::chat_ui::model_menu::{Opens, Part, opens_in_thread};

#[test]
fn an_agent_with_one_list_has_the_first_menu_where_the_tabs_are_and_its_list_where_they_are_not() {
    let list = Opens::List(Part::Model);
    // Tabs: the first menu, wished or not (the rule that one list is a chip of its own gave way: b2320).
    assert_eq!(opens_in_thread(list, Some(true), false), Opens::Menu);
    assert_eq!(opens_in_thread(list, Some(true), true), Opens::Menu);
    // One agent is ready, or the button has not been asked yet: the list at once, as it was.
    assert_eq!(opens_in_thread(list, Some(false), false), list);
    assert_eq!(opens_in_thread(list, Some(false), true), list);
    assert_eq!(opens_in_thread(list, None, false), list);
    assert_eq!(opens_in_thread(list, None, true), list);
}

#[test]
fn an_agent_with_nothing_to_choose_has_the_first_menu_only_while_it_is_wished_and_only_where_the_tabs_are() {
    // The wish of a switch is for every agent (b2224): the menu while it stands, the label again once it is shut.
    assert_eq!(opens_in_thread(Opens::Nothing, Some(true), true), Opens::Menu);
    assert_eq!(opens_in_thread(Opens::Nothing, Some(true), false), Opens::Nothing);
    assert_eq!(opens_in_thread(Opens::Nothing, Some(false), true), Opens::Nothing);
    assert_eq!(opens_in_thread(Opens::Nothing, None, true), Opens::Nothing);
}

#[test]
fn the_first_menu_is_the_first_menu_whatever_else_is_said() {
    for tabbed in [None, Some(false), Some(true)] {
        for wished in [false, true] {
            assert_eq!(opens_in_thread(Opens::Menu, tabbed, wished), Opens::Menu, "{tabbed:?} {wished}");
        }
    }
}
