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
fn the_more_of_the_agents_page_stays_shut_for_the_switch_of_naming_tabs_because_its_row_is_in_the_card_above_the_fold() {
    // Mended to the new fact: the row holds for every agent and stands in the card of the page for every agent, so it is never behind a fold and no fold opens for it.
    assert!(!opens("agents_name_tabs = true"), "Agents name their tabs is in the card, and More opens for it");
}

#[test]
fn the_more_of_the_agents_page_stays_shut_for_a_switch_of_this_pack_that_says_what_is_so_already() {
    assert!(!opens("agents_name_tabs = false"), "the default in as many words is no reason to open More");
}

// t4, mended to the NEW fact: the five lines of the note have no row on the page (the note is one switch, `Start note`), so a line that is off is no reason to open More; the file still keeps
// the line off and the note leaves it out (`config/agents_told_tests.rs`).
#[test]
fn the_more_of_the_agents_page_stays_shut_for_a_line_of_the_note_whichever_way_it_is_because_the_page_has_no_row_for_it() {
    for line in crate::hint::Line::SWITCHED {
        let key = line.key();
        assert!(!opens(&format!("{key} = false")), "{key} is off and More opens for a row that is not there");
        assert!(!opens(&format!("{key} = true")), "{key} is on, as it starts");
    }
}

// t6: the master switch of remote control is in the card of the page for every agent, above the fold, so it is never behind a fold that is shut (mended to the new fact: it was the first row of the fold).
#[test]
fn the_more_of_the_agents_page_stays_shut_for_the_master_switch_whichever_way_it_is_because_its_row_is_in_the_card() {
    assert!(!opens("remote_control = false"), "remote control is in the card, and More opens for it");
    assert!(!opens("remote_control = true"), "on is how it starts");
}
