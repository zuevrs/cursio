//! The switches of the pack "agents you can name and hear" (`build105`) and the fold that holds them (`catalogue_page::more::more_is_set`):
//! the Agents `More` opens by itself for one that is not as it starts, as it does for every other row inside it, and stays shut for a file
//! that says what is so already. The file is read the way a person writes it.

use super::*;

/// Whether the fold of the page opens for what this file says.
fn opens(file: &str) -> bool {
    let config = Config::parse(file).unwrap_or_else(|error| panic!("{file:?} is a file: {error}"));
    advanced_set(Page::Agents, &config, false) == [ADVANCED_AGENTS]
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_switch_of_this_pack_that_is_on() {
    assert!(opens("agents_name_tabs = true"), "Agents name their tabs is on and More stays shut");
}

#[test]
fn the_more_of_the_agents_page_stays_shut_for_a_switch_of_this_pack_that_says_what_is_so_already() {
    assert!(!opens("agents_name_tabs = false"), "the default in as many words is no reason to open More");
}
