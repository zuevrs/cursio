//! The notes that `.worktreeinclude` gives a person (`include::find` and `select`) are said in the window's language (b4889): they come to a person as the notes of a new Task, and a window that
//! spoke Russian said them in English. The name of the file is a name, and stands as it is in both.

use super::*;
use crate::i18n::{Lang, forced};
use crate::testkit::scratch::Scratch;

/// What `find` says is wrong with a project whose file is made as `make` says, in a window that speaks `lang`.
fn trouble_in(lang: Lang, name: &str, make: impl Fn(&Path)) -> Option<String> {
    let scratch = Scratch::new(&format!("include-words-{name}"));
    let top = scratch.create().join("app");
    fs::create_dir_all(&top).unwrap();
    make(&top);
    let _speaking = forced::speak(lang);
    find(&top).trouble
}

/// What `select` says of a listing that is more than it takes, in a window that speaks `lang`.
fn cut_in(lang: Lang, lines: &str, listing: &[String]) -> Option<String> {
    let _speaking = forced::speak(lang);
    select(&parse(lines).0, listing.to_vec(), |_| Vec::new()).trouble
}

#[test]
fn a_file_that_cannot_be_used_is_said_in_the_words_of_the_window_with_the_name_of_the_file_as_it_is() {
    let a_folder = |top: &Path| fs::create_dir(top.join(FILE)).unwrap();
    assert_eq!(trouble_in(Lang::En, "folder", a_folder).as_deref(), Some(".worktreeinclude is not a plain file"));
    let russian = trouble_in(Lang::Ru, "folder", a_folder).expect("a note");
    assert!(russian.starts_with(".worktreeinclude ") && russian.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter)), "{russian}");

    let a_book = |top: &Path| fs::write(top.join(FILE), vec![b'#'; MOST_READ as usize + 1]).unwrap();
    assert_eq!(trouble_in(Lang::En, "book", a_book).as_deref(), Some(".worktreeinclude is too big to be a list of patterns"));
    let russian = trouble_in(Lang::Ru, "book", a_book).expect("a note");
    assert!(russian.starts_with(".worktreeinclude ") && !russian.contains("too big"), "{russian}");

    // Rules that only leave out ask git nothing, so that this is the whole of what is said.
    let too_many = |top: &Path| {
        let lines: String = (0..MOST_RULES + 3).map(|ix| format!("!keep{ix}\n")).collect();
        fs::write(top.join(FILE), lines).unwrap();
    };
    assert_eq!(trouble_in(Lang::En, "many", too_many).as_deref(), Some(".worktreeinclude has more than 128 patterns: the rest are not used"));
    let russian = trouble_in(Lang::Ru, "many", too_many).expect("a note");
    assert!(russian.contains(".worktreeinclude") && russian.contains("128") && !russian.contains("patterns"), "{russian}");
}

#[test]
fn the_notes_of_a_listing_that_is_cut_are_said_in_the_words_of_the_window_with_the_numbers_as_they_are() {
    let files: Vec<String> = (0..MOST_FILES + 5).map(|ix| format!("k{ix:04}.pem")).collect();
    assert_eq!(cut_in(Lang::En, "*.pem\n", &files).as_deref(), Some(".worktreeinclude names more than 128 files: the first are taken"));
    let russian = cut_in(Lang::Ru, "*.pem\n", &files).expect("a note");
    assert!(russian.contains(".worktreeinclude") && russian.contains("128") && !russian.contains("names"), "{russian}");

    let folders: Vec<String> = (0..MOST_FOLDERS + 2).map(|ix| format!("f{ix:02}/")).collect();
    assert_eq!(cut_in(Lang::En, "f*/\n", &folders).as_deref(), Some(".worktreeinclude names more than 16 folders: the first are taken"));
    let russian = cut_in(Lang::Ru, "f*/\n", &folders).expect("a note");
    assert!(russian.contains(".worktreeinclude") && russian.contains("16") && !russian.contains("folders"), "{russian}");

    // A folder in a folder, a thousand at each: the reading stops, and the note says to name the folder.
    let looked = |lang: Lang| {
        let _speaking = forced::speak(lang);
        select(&parse("d/**/x.pem\n").0, vec!["d/".to_string()], |_| (0..1000).map(|ix| format!("f{ix}/")).collect()).trouble
    };
    assert_eq!(looked(Lang::En).as_deref(), Some(".worktreeinclude names files in folders that hold too many entries to be looked through: name the folder"));
    let russian = looked(Lang::Ru).expect("a note");
    assert!(russian.contains(".worktreeinclude") && !russian.contains("entries"), "{russian}");
}
