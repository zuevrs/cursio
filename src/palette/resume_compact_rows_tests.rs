//! The palette's two words for what a Thread already has a button for: `Resume when the limit resets` (the limit line's `Resume at`) and `Compact context` (the ring's tray). Each is ONE command, in
//! the list once, with no key of its own and a row on the keyboard page to give it one, found by what a person types for it, and called in scripts by a name that leaves the places of the other
//! rows as they were. When each is listed and what it does to a Thread is read in `workspace/resume_compact_doors_window_tests.rs`. The words are read from the command, and no test here pins a
//! word of the window.
use super::*;

const BOTH: [(Command, &str); 2] = [(Command::ResumeAtReset, "resume-at-reset"), (Command::CompactContext, "compact-context")];

/// What the ranker finds for a query, among every command.
fn found(query: &str) -> Vec<Choice> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().map(|hit| entries[hit.entry].choice.clone()).collect()
}

#[test]
fn each_is_in_the_list_once_has_no_key_and_a_row_on_the_keyboard_page_to_give_it_one() {
    for (command, bind) in BOTH {
        assert_eq!(Command::ALL.iter().filter(|other| **other == command).count(), 1, "{command:?} is in the table of commands once");
        assert_eq!(command.shortcut(), None, "Cursio gives {command:?} no key");
        assert_eq!(command.key_id(), None, "the table writes no row for {command:?}");
        assert_eq!(command.bind_id(), Some(bind), "its row is its name in the code as words joined by hyphens");
        assert!(command.has_rebindable_key(), "a person can give {command:?} a key from the Keyboard page or the `[keys]` table");
        assert!(!command.opens_a_list(), "{command:?} does its work when it is chosen");
    }
}

#[test]
fn the_words_of_each_title_find_it_first_and_the_words_for_its_work_find_it() {
    for (command, words) in [
        (Command::ResumeAtReset, &["resume", "continue", "limit", "reset"][..]),
        (Command::CompactContext, &["compact", "compress", "context", "summarize"][..]),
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
    assert_eq!(probe_name(&Choice::Command(Command::ResumeAtReset), &mut counts), "palette-resume-at-reset");
    assert_eq!(probe_name(&Choice::Command(Command::CompactContext), &mut counts), "palette-compact-context");
    assert!(counts.is_empty(), "they are not counted among the commands");
}
