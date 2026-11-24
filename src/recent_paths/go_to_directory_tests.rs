//! The line that makes a shell that waits for a command go to a folder (`Go to recent folder...`): what it puts away, what it says and how it ends, and that a name that
//! could cut the line short or run a second command gives none.

use super::*;
use crate::testkit::whole;

/// What the line is made of apart from the folder: the key that puts the typed line away, `cd `, and Return.
fn around(folder: &str) -> String {
    format!("\u{15}cd {folder}\r")
}

#[test]
fn the_line_puts_away_what_was_being_typed_then_changes_the_folder_whole_and_ends_with_return() {
    let plain = PathBuf::from(whole("/Users/me/work/app"));
    assert_eq!(cd_input(&plain), Some(around(&typed(&plain, false))), "the path is quoted as the list of recent paths quotes it, and not typed twice");
    let blank = PathBuf::from(whole("/Users/me/work app"));
    let line = cd_input(&blank).expect("a name with a blank is typed");
    assert_eq!(line, around(&typed(&blank, false)));
    assert_ne!(typed(&blank, false), blank.display().to_string(), "a blank is kept in one word by the quotes, so the shell does not go to `/Users/me/work`");
}

#[test]
fn a_name_with_a_mark_of_the_shell_in_it_is_one_word_and_the_line_has_no_key_but_the_two_it_needs() {
    let tricky = PathBuf::from(whole("/tmp/it's a $(touch x) `y` ; z & w"));
    let line = cd_input(&tricky).expect("quotes keep it whole");
    let keys: Vec<char> = line.chars().filter(|ch| ch.is_control()).collect();
    assert_eq!(keys, ['\u{15}', '\r'], "the key that puts the line away and Return, and no key of the name's: {line:?}");
    assert!(line.starts_with('\u{15}') && line.ends_with('\r'));
}

#[test]
fn a_name_that_holds_a_key_gives_no_line() {
    for hostile in ["/tmp/a\nrm -rf x", "/tmp/a\rb", "/tmp/a\u{3}b", "/tmp/a\u{1b}b", "/tmp/a\u{7f}b", "/tmp/a\u{15}b"] {
        assert_eq!(cd_input(Path::new(&whole(hostile))), None, "{hostile:?}: it would reach the shell as a key");
    }
}
