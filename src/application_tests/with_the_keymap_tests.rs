use crate::testkit::import::{check_commands, everything};
use crate::keymap::edit::Token;
use crate::keymap::table::ROWS;

fn rebindable(id: &str) -> bool {
    ROWS.iter().any(|row| row.id == id && row.rebindable)
}

#[test]
fn every_word_a_reader_gives_is_a_key_that_the_keymap_reads_back_as_it_is() {
    for (name, read) in everything() {
        assert!(read.mapped() > 0, "{name}");
        for one in read.plans.iter().filter(|one| one.is_mapped()) {
            let word = one.line.as_deref().unwrap_or_default();
            let token = Token::parse(word).unwrap_or_else(|| panic!("{name}: {word:?} is no key of the keymap ({one:?})"));
            assert_eq!(token.unparse(), word, "{name}: the keymap writes {word:?} another way");
            let id = one.ours.unwrap_or_default();
            assert!(rebindable(id), "{name}: {id} is not a command that can be rebound ({one:?})");
        }
        for prefix in read.prefix.iter().filter_map(|prefix| prefix.word.as_deref()) {
            assert_eq!(Token::parse(prefix).map(|token| token.unparse()).as_deref(), Some(prefix), "{name}: the prefix {prefix:?}");
        }
    }
}

#[test]
fn every_command_in_a_table_of_words_is_one_that_can_be_rebound() {
    check_commands(rebindable);
}
