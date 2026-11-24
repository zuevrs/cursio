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
