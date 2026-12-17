//! `Connection help`, the palette's word for the sheet that explains a connection that does not work: ONE command, in the list once, with no key of its own and a row on the keyboard page to give it
//! one, found by what a person types when an agent is stuck or gone, and called in scripts by a name that leaves the places of the other rows as they were. What the sheet says and makes is read
//! in `connection_help`, and no test here pins a word of the window.
use super::*;

/// What the ranker finds for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn it_is_in_the_list_once_has_no_key_and_a_row_on_the_keyboard_page_to_give_it_one() {
    let command = Command::ConnectionHelp;
    assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "it is in the table of commands once");
    assert_eq!(command.shortcut(), None, "Cursio gives it no key");
    assert_eq!(command.key_id(), None, "the table writes no row for it");
    assert_eq!(command.bind_id(), Some("connection-help"), "its row is its name in the code as words joined by hyphens");
    assert!(command.has_rebindable_key(), "a person can give it a key from the Keyboard page or the `[keys]` table");
    assert!(!command.opens_a_list(), "it opens its sheet when it is chosen");
}

#[test]
fn its_title_finds_it_first_and_the_words_a_person_types_when_an_agent_is_stuck_find_it() {
    let choice = Choice::Command(Command::ConnectionHelp);
    assert_eq!(found(Command::ConnectionHelp.title()).first(), Some(&choice), "its own title finds it first");
    for query in ["connection", "offline", "timeout", "stuck", "disconnected"] {
        assert!(found(query).contains(&choice), "{query:?} finds it");
    }
}

#[test]
fn its_name_in_scripts_leaves_the_places_of_the_other_rows_as_they_were() {
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&Choice::Command(Command::ConnectionHelp), &mut counts), "palette-connection-help");
    assert!(counts.is_empty(), "it is not counted among the commands");
}
