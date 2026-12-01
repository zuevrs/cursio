//! `undo_in` where the import made the config (there is no backup of one): the file goes if it is still what the import left, and what is in it is looked at and the file removed in one step (b4626), so
//! that a save of the person's in the moment between the two is kept and not taken away with the rest. Each test has a folder of its own.

use super::*;
use crate::testkit::scratch;

const MADE: &str = "[font]\nsize = 14\n";

#[test]
fn a_config_that_is_still_what_the_import_left_is_taken_away() {
    let dir = scratch::fresh("import-undo-left");
    let config = dir.join("config.toml");
    std::fs::write(&config, MADE).unwrap();
    let after = crate::sha256::hex(MADE.as_bytes());
    assert_eq!(take_away_what_the_import_made(&config, Some(&after), || {}), Ok(true));
    assert!(!config.exists(), "the file that the import made is gone");
}

#[test]
fn a_config_that_its_person_saves_between_the_look_and_the_removal_is_kept() {
    let dir = scratch::fresh("import-undo-saved");
    let config = dir.join("config.toml");
    std::fs::write(&config, MADE).unwrap();
    let after = crate::sha256::hex(MADE.as_bytes());
    let mine = "[font]\nsize = 16  # my own\n";
    // The look finds what the import left; the person saves before the file is removed.
    let went = take_away_what_the_import_made(&config, Some(&after), || std::fs::write(&config, mine).unwrap());
    assert_eq!(went, Ok(false), "a file that moved after it was looked at is not the one that was looked at");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), mine, "the person's words are still in it");
}

#[test]
fn a_config_that_is_not_what_the_import_left_when_it_is_looked_at_is_kept_and_one_that_is_not_there_is_no_error() {
    let dir = scratch::fresh("import-undo-changed");
    let config = dir.join("config.toml");
    std::fs::write(&config, "[font]\nsize = 11\n").unwrap();
    let after = crate::sha256::hex(MADE.as_bytes());
    assert_eq!(take_away_what_the_import_made(&config, Some(&after), || {}), Ok(false));
    assert!(config.exists(), "a config that was changed since is left as it is");
    std::fs::remove_file(&config).unwrap();
    assert_eq!(take_away_what_the_import_made(&config, Some(&after), || {}), Ok(false), "nothing to take away, and nothing to say about it");
}
