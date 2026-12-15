//! The palette's three words for what a card of the Board has a button for: `Fix CI`, `Merge` and `Bring back`. Each is ONE command, in the list once, with no key of its own and a row on the keyboard
//! page to give it one, found by what a person types for it and by the name of its button, and called in scripts by a name that leaves the places of the other rows as they were. When each is listed
//! and what it does is read in `workspace/overview/acts_by_name_tests.rs`. The words are read from the command, and no test here pins a word of the window.
use super::*;

const THREE: [(Command, &str, &str); 3] = [
    (Command::BoardFixCi, "board-fix-ci", "palette-fix-ci"),
    (Command::BoardMerge, "board-merge", "palette-merge"),
    (Command::BoardBringBack, "board-bring-back", "palette-bring-back"),
];

/// What the ranker finds for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn each_is_in_the_list_once_has_no_key_and_a_row_on_the_keyboard_page_named_as_its_button_is_to_a_script() {
    for (command, bind, _) in THREE {
        assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "{command:?} is in the table of commands once");
        assert_eq!(command.shortcut(), None, "Cursio gives {command:?} no key");
        assert_eq!(command.key_id(), None, "the table writes no row for {command:?}");
        assert_eq!(command.bind_id(), Some(bind), "its row is its name in the code as words joined by hyphens, which is the name that a script knows its button by");
        assert!(command.has_rebindable_key(), "a person can give {command:?} a key from the Keyboard page or the `[keys]` table");
        assert!(!command.opens_a_list(), "{command:?} does its work when it is chosen");
        assert!(!command.only_on_a_mac() && command.listed_with(true, true) && command.listed_with(false, true), "{command:?} is a row of every platform");
    }
}

#[test]
fn the_title_of_each_finds_it_first_and_the_words_for_its_work_find_it() {
    for (command, words) in [
        (Command::BoardFixCi, &["fix", "ci", "failing", "checks"][..]),
        (Command::BoardMerge, &["merge", "squash", "pull request"][..]),
        (Command::BoardBringBack, &["bring", "back", "helper", "worker", "restart"][..]),
    ] {
        let choice = Choice::Command(command);
        assert_eq!(found(command.title()).first(), Some(&choice), "its own title finds it first");
        for query in words {
            assert!(found(query).contains(&choice), "{query:?} finds {command:?}");
        }
    }
}

#[test]
fn their_names_in_scripts_leave_the_places_of_the_other_rows_as_they_were() {
    let mut counts = HashMap::new();
    for (command, _, name) in THREE {
        assert_eq!(probe_name(&Choice::Command(command), &mut counts), name);
    }
    assert!(counts.is_empty(), "they are not counted among the commands");
}
