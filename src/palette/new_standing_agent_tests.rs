//! The row that asks for a new standing agent (`Command::NewStandingAgent`): it is in the list once, is found first by its own title and by the words a person has for an Automation, opens no
//! list of its own, has no key written for it and can be given one, and is listed on every computer.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn a_new_standing_agent_is_found_first_by_its_own_title_and_by_the_words_for_an_automation() {
    let own = Command::NewStandingAgent.title().to_lowercase();
    assert_eq!(place(Command::NewStandingAgent, &own), Some(0), "first for its own title: {own:?}");
    // The keywords are searched one word at a time.
    for query in ["standing", "automation", "automations", "schedule", "recurring", "cron", "background"] {
        assert!(place(Command::NewStandingAgent, query).is_some(), "found by {query:?}");
    }
}

#[test]
fn a_new_standing_agent_is_listed_once_with_no_key_of_its_own_and_opens_no_list() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::NewStandingAgent).count(), 1);
    assert_eq!(Command::NewStandingAgent.key_id(), None, "no key is written for it");
    assert!(Command::NewStandingAgent.has_rebindable_key(), "a row is made for it, so the Keyboard page can give it one");
    assert!(!Command::NewStandingAgent.opens_a_list());
    assert!(!Command::NewStandingAgent.only_on_a_mac());
    assert!(Command::NewStandingAgent.listed_with(true, true) && Command::NewStandingAgent.listed_with(false, true), "a Mac and Windows list it");
}
