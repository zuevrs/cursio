//! `Restart agent`, the palette's word for what `/restart` and the pill of a Thread that lost its server do: ONE command, in the list once, with no key of its own and a row on the keyboard page to
//! give it one, found by what a person types for it, and called in scripts by a name that leaves the places of the other rows as they were. When it is listed and what it does to a Thread is read in
//! `workspace/restart_agent_window_tests.rs`. The words are read from the command, and no test here pins a word of the window.
use super::*;

/// What the ranker finds for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn it_is_in_the_list_once_has_no_key_and_a_row_on_the_keyboard_page_to_give_it_one() {
    let command = Command::RestartAgent;
    assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "it is in the table of commands once");
    assert_eq!(command.shortcut(), None, "Cursio gives it no key");
    assert_eq!(command.key_id(), None, "the table writes no row for it");
    assert_eq!(command.bind_id(), Some("restart-agent"), "its row is its name in the code as words joined by hyphens");
    assert!(command.has_rebindable_key(), "a person can give it a key from the Keyboard page or the `[keys]` table");
    assert!(!command.opens_a_list(), "it does its work when it is chosen");
}

#[test]
fn its_title_finds_it_first_and_the_words_for_its_work_find_it() {
    let choice = Choice::Command(Command::RestartAgent);
    assert_eq!(found(Command::RestartAgent.title()).first(), Some(&choice), "its own title finds it first");
    for query in ["restart", "reload", "reconnect", "mcp", "skills"] {
        assert!(found(query).contains(&choice), "{query:?} finds it");
    }
}

#[test]
fn its_name_in_scripts_leaves_the_places_of_the_other_rows_as_they_were() {
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&Choice::Command(Command::RestartAgent), &mut counts), "palette-restart-agent");
    assert!(counts.is_empty(), "it is not counted among the commands");
}
