//! `Insert recent path...` as the palette holds it (`build186`, l2): a command that opens a list, found by the words a person would say for it, with a row
//! in the table of keys and no key of its own, and the rows of its list (a folder or a file, named by its last part, with the folder that holds it under the name).
use super::*;

fn place(query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(Command::InsertRecentPath))
}

#[test]
fn the_command_is_found_by_the_words_for_it_and_first_for_its_own_title() {
    for query in ["insert recent path", "folder", "directory", "lately", "quote"] {
        assert!(place(query).is_some(), "found by {query:?}");
    }
    assert_eq!(place("insert recent path"), Some(0), "first for its own words");
}

#[test]
fn the_command_opens_a_list_has_a_row_in_the_table_of_keys_and_control_command_i() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::InsertRecentPath).count(), 1);
    assert!(Command::InsertRecentPath.opens_a_list(), "its row ends in a chevron: a list comes next");
    assert_eq!(Command::InsertRecentPath.key_id(), Some("insert-recent-path"));
    assert!(crate::keymap::table::row_of("insert-recent-path").is_some_and(|row| row.rebindable && row.default_chords() == ["ctrl-cmd-i"]));
    assert_eq!(Command::InsertRecentPath.shortcut(), Some("\u{2303}\u{2318}I"), "mended to the new fact: it had no key until a person gave it one");
    let at = |command: Command| Command::ALL.iter().position(|each| *each == command);
    assert_eq!(at(Command::InsertRecentPath), at(Command::InsertPrompt).map(|at| at + 1), "next to the other command that types something into the pane");
    assert_eq!(Choice::Command(Command::InsertRecentPath).key(), Some("cmd:Insert recent path\u{2026}".to_string()));
}

#[test]
fn a_folder_row_is_its_name_with_a_slash_and_a_file_row_its_name_and_both_carry_the_whole_path() {
    let folder = Entry::recent_path(Path::new("/Users/me/work app"), "~", true);
    assert_eq!(folder.choice, Choice::RecentPath(PathBuf::from("/Users/me/work app")));
    assert_eq!((folder.title.as_str(), folder.detail.as_deref()), ("work app/", Some("~")));
    assert_eq!(folder.copy.as_deref(), Some("/Users/me/work app"), "Shift and Return copy the whole path");
    assert!(folder.keywords.contains("/Users/me/work"), "a part of the folder it is in finds it too");
    assert_eq!(folder.logo, Some(assets::FOLDER));
    let file = Entry::recent_path(Path::new("/Users/me/work/src/main.rs"), "~/work/src", false);
    assert_eq!((file.title.as_str(), file.detail.as_deref()), ("main.rs", Some("~/work/src")));
    assert_eq!(file.logo, Some(crate::files_list::icon_of("main.rs", false, false)), "a file wears the picture that the Files tree gives its name");
    let root = Entry::recent_path(Path::new("/"), "/", true);
    assert_eq!(root.title, "/", "the root has no name of its own");
}

#[test]
fn a_row_of_the_list_is_not_found_by_the_one_search_not_kept_among_what_was_picked_and_named_for_scripts() {
    let choice = Choice::RecentPath(PathBuf::from("/a/b"));
    assert!(choice.kind().is_none(), "the one search never lists it");
    assert_eq!(choice.key(), None, "what was typed for a path is not a thing to keep among what was picked lately");
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&choice, &mut counts), "palette-recent-path-0");
    assert_eq!(probe_name(&Choice::RecentPath(PathBuf::from("/a/c")), &mut counts), "palette-recent-path-1");
}
