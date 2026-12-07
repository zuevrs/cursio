//! `Open a link on the screen...` as the palette holds it (b3628): a command that opens a list, found by the words a person would say for it, with a row in the table of keys, and the rows of
//! its list (the words as the screen has them, where a link goes when that is another thing, and what Shift and Return copy).
use super::*;
use crate::links::FileAt;
use crate::links::screen::Found;

fn place(query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(Command::OpenScreenLink))
}

fn address(uri: &str) -> Found {
    Found { uri: uri.to_string(), file: None, shown: uri.to_string() }
}

#[test]
fn the_command_is_found_by_the_words_for_it_and_first_for_its_own_title() {
    // Cursor calls it `Open Detected Link`, so a person who knows that name finds it too.
    for query in ["open a link on the screen", "detected link", "url", "visit"] {
        assert!(place(query).is_some(), "found by {query:?}");
    }
    assert_eq!(place("open a link on the screen"), Some(0), "first for its own words");
}

#[test]
fn the_command_opens_a_list_and_has_a_row_in_the_table_of_keys_for_shift_command_h() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::OpenScreenLink).count(), 1);
    assert!(Command::OpenScreenLink.opens_a_list(), "its row ends in a chevron: a list comes next");
    assert_eq!(Command::OpenScreenLink.key_id(), Some("open-screen-link"));
    let row = crate::keymap::table::row_of("open-screen-link").expect("the command has a row");
    assert!(row.rebindable && !row.quiet, "a person can change its key, and as the other lists' it is heard with the palette open");
    assert_eq!(row.default_chords(), ["cmd-shift-h"]);
    assert_eq!(Choice::Command(Command::OpenScreenLink).key(), Some("cmd:Open a link on the screen\u{2026}".to_string()));
}

#[test]
fn the_row_of_an_address_is_the_address_with_nothing_under_it_and_both_keys_copy_it() {
    let entry = Entry::screen_link(&address("https://example.com/a"), None);
    assert_eq!(entry.choice, Choice::ScreenLink(address("https://example.com/a")));
    assert_eq!((entry.title.as_str(), entry.detail.as_deref()), ("https://example.com/a", None), "it says the one thing once");
    assert_eq!(entry.copy.as_deref(), Some("https://example.com/a"), "Shift and Return copy the address");
    assert!(entry.keywords.contains("example.com"), "the address finds it, as the words do");
    assert_eq!(entry.logo, Some(assets::GLOBE));
}

#[test]
fn the_row_of_a_link_that_a_program_marked_says_where_it_goes_under_its_words() {
    let marked = Found { uri: "https://docs.example/guide".into(), file: None, shown: "the guide".into() };
    let entry = Entry::screen_link(&marked, None);
    assert_eq!((entry.title.as_str(), entry.detail.as_deref()), ("the guide", Some("https://docs.example/guide")));
    assert!(entry.keywords.contains("docs.example"), "where it goes finds it, though the screen does not say it");
    // The link of another program is no web page: it has the link's own mark.
    assert_eq!(Entry::screen_link(&address("vscode://file/a.rs"), None).logo, Some(assets::LINK));
}

#[test]
fn the_row_of_a_file_is_the_path_as_written_with_the_folder_that_holds_it_and_copies_the_whole_path() {
    let path = PathBuf::from("/Users/me/work/src/main.rs");
    let found = Found { uri: format!("{}:12", path.display()), file: Some(FileAt { path: path.clone(), line: Some(12), column: None }), shown: "src/main.rs:12".into() };
    let entry = Entry::screen_link(&found, Some(Path::new("/Users/me")));
    assert_eq!((entry.title.as_str(), entry.detail.as_deref()), ("src/main.rs:12", Some("~/work/src")));
    assert_eq!(entry.copy.as_deref(), Some("/Users/me/work/src/main.rs"), "the whole path, with no line, is what is copied");
    assert_eq!(entry.logo, Some(crate::files_list::icon_of("main.rs", false, false)), "a file wears the picture that the Files tree gives its name");
    assert_eq!(Entry::screen_link(&found, None).detail.as_deref(), Some("/Users/me/work/src"), "with no home folder known the folder is said whole");
}

#[test]
fn a_row_of_the_list_is_not_found_by_the_one_search_not_kept_among_what_was_picked_and_named_for_scripts() {
    let choice = Choice::ScreenLink(address("https://example.com/a"));
    assert!(choice.kind().is_none(), "the one search never lists it");
    assert_eq!(choice.key(), None, "a link of one screen is not a thing to keep among what was picked lately");
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&choice, &mut counts), "palette-screen-link-0");
    assert_eq!(probe_name(&Choice::ScreenLink(address("https://example.com/b")), &mut counts), "palette-screen-link-1");
}
