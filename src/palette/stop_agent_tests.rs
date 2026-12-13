//! The palette's word for stopping the agent by name (`Stop the agent`): ONE command, in the list once, with no key of its own and a row on the keyboard page to give it one, found by what a
//! person types for stopping, and called in scripts by a name that leaves the places of the other rows as they were; and the quiet row that it is while nothing runs (`Entry::off`). What it does
//! to a Thread is read in `workspace/stop_door_window_tests.rs`. The words are read from the command, and no test here pins a word of the window.
use super::*;

/// What the ranker puts first for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn it_is_in_the_list_once_has_no_key_and_a_row_on_the_keyboard_page_to_give_it_one() {
    let command = Command::StopAgent;
    assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "it is in the table of commands once");
    assert_eq!(command.shortcut(), None, "Cursio gives it no key: Escape is the field's");
    assert_eq!(command.key_id(), None, "the table writes no row for it");
    assert_eq!(command.bind_id(), Some("stop-agent"), "its row is its name in the code as words joined by hyphens");
    assert!(command.has_rebindable_key(), "a person can give it a key from the Keyboard page or the `[keys]` table");
    assert!(!command.opens_a_list(), "it does its work when it is chosen");
}

#[test]
fn the_words_of_its_title_find_it_first_and_the_words_of_stopping_find_it() {
    let choice = Choice::Command(Command::StopAgent);
    assert_eq!(found(Command::StopAgent.title()).first(), Some(&choice), "its own title finds it first");
    for query in ["interrupt", "cancel", "halt"] {
        assert!(found(query).contains(&choice), "{query:?} finds it");
    }
}

#[test]
fn its_name_in_scripts_leaves_the_places_of_the_other_rows_as_they_were() {
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&Choice::Command(Command::StopAgent), &mut counts), "palette-stop-agent");
    assert!(counts.is_empty(), "it is not counted among the commands");
}

#[test]
fn a_row_that_has_nothing_to_act_on_is_the_same_row_with_its_reason_under_it() {
    let row = Entry::command(Command::StopAgent);
    let quiet = Entry::off(row.clone(), "the reason");
    assert_eq!(quiet.choice, row.choice, "the same row: what a press does is the command's");
    assert_eq!(quiet.title, row.title);
    assert_eq!(quiet.show, Show::Off);
    assert_eq!(quiet.detail.as_deref(), Some("the reason"));
    assert_eq!(row.show, Show::Nothing, "the row as it was is not quiet");
}
