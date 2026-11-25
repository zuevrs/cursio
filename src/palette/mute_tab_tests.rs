//! The palette's word for muting a tab (b4152, Rex Beta's `Mute Tab`): ONE command that says the state it goes to (`Mute tab`, and `Unmute tab` while the tab in front is muted), as `Show activity in tabs` does.
//! It is in the list once, has no key of its own and can be given one, and is called in scripts by a name that leaves the places of the other rows as they were. What it does to a window is read in
//! `workspace/tab_mute_palette_tests.rs`. The command is found by its words here, so that the file reads the same before the command is made and after.
use super::*;

/// The command that is called `Mute tab` in the list, if the palette has one.
fn mute() -> Option<Command> {
    Command::ALL.iter().copied().find(|command| command.title() == "Mute tab")
}

/// The first few that the ranker puts forward for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().take(3).map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn one_command_is_in_the_list_once_and_says_the_state_it_goes_to_in_each_state() {
    let command = mute().expect("the palette has a command called `Mute tab`");
    assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "it is in the list of commands, once");
    assert_eq!(command.title_while_on(), Some("Unmute tab"), "while the tab is muted the row offers to let it speak again");
    assert!(!command.opens_a_list(), "it does its work when it is chosen");
    for other in Command::ALL.iter().filter(|other| **other != command) {
        assert_ne!(other.title(), "Unmute tab", "{other:?}");
        assert_ne!(other.title_while_on(), Some("Mute tab"), "{other:?}");
    }
}

#[test]
fn it_has_no_key_of_its_own_and_a_row_on_the_keyboard_page_to_give_it_one() {
    let command = mute().expect("the palette has a command called `Mute tab`");
    assert_eq!(command.shortcut(), None, "Cursio gives it no key");
    assert_eq!(command.key_id(), None, "the table writes no row for it: the row that is made for it is the one a key goes to");
    assert_eq!(command.bind_id(), Some("mute-tab"), "its row is its name in the code as words joined by hyphens, which does not change with the palette's wording");
    assert!(command.has_rebindable_key(), "a person can give it a key from the Keyboard page or the `[keys]` table");
    let row = crate::keymap::table::row_of("mute-tab").expect("the row of the command");
    assert_eq!(row.command, Some(command));
    assert_eq!(row.words, command.title());
    assert!(row.default_chords().is_empty(), "a command that had no key keeps having none");
}

#[test]
fn the_words_of_each_state_find_it_among_the_first_and_its_name_in_scripts_leaves_the_other_places_as_they_were() {
    let command = mute().expect("the palette has a command called `Mute tab`");
    let choice = Choice::Command(command);
    for query in ["mute tab", "unmute tab"] {
        assert!(found(query).contains(&choice), "{query:?} finds it: {:?}", found(query));
    }
    assert_eq!(found("mute tab").first(), Some(&choice), "the words of its title find it first");
    // A fixed name, as the back and forward rows of the palette have: the rows after it in the list are called by the same places as before the command was made.
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&choice, &mut counts), "palette-mute-tab");
    assert!(counts.is_empty(), "it is not counted among the commands");
}
