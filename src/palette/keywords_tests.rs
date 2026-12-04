//! The words that a row of the palette is found by besides its title (`Command::keywords`, `Setup::keywords`): every command has some. The match over the commands names each one, so
//! a new command cannot be left out of it, but nothing stops it from being given an empty text, and a row with none is found by the letters of its own title alone.
use super::*;

#[test]
fn every_command_and_every_setup_row_has_words_to_be_found_by_besides_its_title() {
    let commands = Command::ALL.iter().filter(|command| command.keywords().split_whitespace().next().is_none()).map(|command| format!("{command:?} ({:?})", command.title()));
    let setups = Setup::ALL.iter().filter(|setup| setup.keywords().split_whitespace().next().is_none()).map(|setup| format!("{setup:?} ({:?})", setup.title()));
    let without: Vec<String> = commands.chain(setups).collect();
    assert!(without.is_empty(), "these rows have no words to be found by besides their title: {without:?}");
}

/// Where `command` stands among the commands for `query`; none when the query does not find it.
fn place_of(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

/// Rex Beta's palette answers `get started` and `walkthrough` with its first-run screen; ours answered `welcome`, `first run`, `setup` and `onboarding` but neither of those two.
#[test]
fn the_first_screen_is_found_by_get_started_and_by_walkthrough_as_well_as_by_the_words_it_had() {
    for query in ["get started", "started get", "walkthrough", "welcome", "first run", "onboarding", "intro"] {
        assert!(place_of(Command::OpenWelcome, query).is_some(), "the row `Set up agents` is found by {query:?}");
    }
}

#[test]
fn with_russian_the_first_screen_is_found_by_the_russian_words_for_it_and_still_by_the_english_ones() {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for query in ["начало работы", "обзор", "get started", "walkthrough", "welcome"] {
        assert!(place_of(Command::OpenWelcome, query).is_some(), "the row `Set up agents` is found by {query:?} in a Russian window");
    }
}
