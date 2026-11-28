//! The two palette commands that put the lens of a text on a command block (`JsonLens`, `StacktraceLens`): where they stand among the commands of the other two
//! lenses, that no key and no list of choices belongs to them, and the words that find them. When they are listed and what they do is in `workspace::text_lens_tests`.
use super::*;

#[test]
fn the_two_lenses_of_a_text_stand_beside_the_two_of_a_program_and_are_nothing_but_commands() {
    let at = |command: Command| Command::ALL.iter().position(|found| *found == command).expect("a command of the list");
    assert_eq!(at(Command::JsonLens), at(Command::ListingLens) + 1, "next to the table, where the person looks for what to do with a block's output");
    assert_eq!(at(Command::StacktraceLens), at(Command::JsonLens) + 1);
    for command in [Command::JsonLens, Command::StacktraceLens] {
        assert_eq!(Command::ALL.iter().filter(|found| **found == command).count(), 1, "{command:?} is listed once");
        assert!(command.shortcut().is_none() && !command.opens_a_list(), "{command:?} has no key and no list of its own");
        assert!(!command.title().is_empty(), "{command:?} has a title");
    }
    assert_ne!(Command::JsonLens.title(), Command::StacktraceLens.title());
}

#[test]
fn a_person_who_types_what_the_lens_does_finds_its_command() {
    for (command, wanted) in [(Command::JsonLens, ["json", "format", "pretty"]), (Command::StacktraceLens, ["stack", "trace", "backtrace"])] {
        let words = command.keywords();
        for word in wanted {
            assert!(words.split_whitespace().any(|known| known == word), "{word} finds {command:?}: {words}");
        }
    }
}
