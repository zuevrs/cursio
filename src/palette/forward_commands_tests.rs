//! The palette's three commands for the port forwards of the Computer: `Close a port forward...`, `Close all port forwards` and `Keep a port forward...`, and the row of a forward in their lists.
//! Each is found by the words a person would say for it, has no key of its own, and the two with a list after them show the chevron; the row of a forward is found by its numbers and is never
//! kept among what was picked lately.
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn the_three_commands_are_found_by_what_a_person_would_say_for_each() {
    // The keywords are searched one word at a time: a person who looks for a command by what it does types ONE of them, and a phrase is found through the title.
    for query in ["close a port forward", "tunnel", "stop", "localhost"] {
        assert!(place(Command::ClosePortForward, query).is_some(), "close one: found by {query:?}");
    }
    for query in ["close all port forwards", "every", "tunnels"] {
        assert!(place(Command::CloseAllPortForwards, query).is_some(), "close all: found by {query:?}");
    }
    for query in ["keep a port forward", "remember", "permanent"] {
        assert!(place(Command::KeepPortForward, query).is_some(), "keep: found by {query:?}");
    }
    for (command, query) in [
        (Command::ClosePortForward, "close a port forward"),
        (Command::CloseAllPortForwards, "close all port forwards"),
        (Command::KeepPortForward, "keep a port forward"),
    ] {
        assert_eq!(place(command, query), Some(0), "first for its own title: {query:?}");
    }
}

#[test]
fn the_commands_have_no_key_and_only_the_two_that_list_forwards_open_a_list() {
    for command in [Command::ClosePortForward, Command::CloseAllPortForwards, Command::KeepPortForward] {
        assert_eq!(Command::ALL.iter().filter(|listed| **listed == command).count(), 1, "{command:?} is listed once");
        assert_eq!(command.shortcut(), None);
        assert_eq!(command.key_id(), None);
    }
    assert!(Command::ClosePortForward.opens_a_list());
    assert!(Command::KeepPortForward.opens_a_list());
    assert!(!Command::CloseAllPortForwards.opens_a_list(), "it closes them at once: no list comes next");
}

#[test]
fn the_row_of_a_forward_is_found_by_its_numbers_and_is_never_kept_among_what_was_picked_lately() {
    let entries = vec![Entry::forward(3000, "3000 to 8080", "listening, saved", false), Entry::forward(5173, "5173 to 5173", "listening, automatic", false)];
    let by_there = rank(&entries, "8080");
    assert_eq!(by_there.first().map(|hit| hit.entry), Some(0));
    assert!(by_there.iter().all(|hit| hit.entry == 0), "the other forward has no 8080 in it");
    assert_eq!(rank(&entries, "5173").first().map(|hit| hit.entry), Some(1));
    for entry in &entries {
        assert_eq!(entry.choice.key(), None, "a forward that is gone is not a thing to go back to");
    }
    assert!(matches!(entries[0].choice, Choice::Forward { local: 3000, keep: false }));
    assert!(matches!(Entry::forward(3000, "3000 to 8080", "listening, automatic", true).choice, Choice::Forward { local: 3000, keep: true }));
}
