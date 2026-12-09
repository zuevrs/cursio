//! `Go to folder in new tab...` as the palette holds it: a command that opens a list of folders and has no key of its own (Shift-Command-G stays Find previous), found by the words that
//! are said for going to a folder by its path, and the rows of its list (a folder that is opened in a new tab by Return, and is no row of the one search).
use super::*;

fn place(query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(Command::GoToFolderInNewTab))
}

#[test]
fn the_command_is_found_by_the_words_that_are_said_for_opening_a_folder_by_its_path() {
    for query in ["new tab", "path", "navigate", "browse", "typed", "jump", "directory"] {
        assert!(place(query).is_some(), "found by {query:?}");
    }
}

#[test]
fn the_command_opens_a_list_and_has_no_key_of_its_own() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::GoToFolderInNewTab).count(), 1);
    assert!(Command::GoToFolderInNewTab.opens_a_list(), "its row ends in a chevron: a list comes next");
    assert_eq!(Command::GoToFolderInNewTab.key_id(), None, "no row in the table of keys, so that Shift-Command-G stays Find previous's");
    assert_eq!(Command::GoToFolderInNewTab.shortcut(), None);
    let at = |command: Command| Command::ALL.iter().position(|each| *each == command);
    assert_eq!(at(Command::GoToFolderInNewTab), at(Command::GoToDirectory).map(|at| at + 1), "next to the other list of folders to go to");
    assert_eq!(Choice::Command(Command::GoToFolderInNewTab).key(), Some(format!("cmd:{}", Command::GoToFolderInNewTab.title())));
}

#[test]
fn a_row_of_the_list_carries_its_whole_path_and_opens_a_tab_where_the_other_lists_go_or_type() {
    let folder = Entry::folder_to_open(Path::new("/Users/me/work app"), "~");
    assert_eq!(folder.choice, Choice::OpenFolder(PathBuf::from("/Users/me/work app")));
    assert!(folder.title.starts_with("work app"), "named by its last part: {}", folder.title);
    assert_eq!(folder.detail.as_deref(), Some("~"), "with the folder that holds it under the name");
    assert_eq!(folder.copy.as_deref(), Some("/Users/me/work app"), "Shift and Return copy the whole path");
    assert_eq!(folder.logo, Some(assets::FOLDER));
    assert_ne!(folder.choice, Choice::GoToFolder(PathBuf::from("/Users/me/work app")), "Return opens a tab and does not type a cd");
    assert_ne!(folder.choice, Choice::RecentDirectory(PathBuf::from("/Users/me/work app")));
}

#[test]
fn a_folder_of_a_typed_path_is_a_row_that_opens_a_tab_and_is_named_by_its_last_part() {
    let inside = Entry::browsed_folder(Path::new("/Users/me/work/src"), None);
    assert_eq!(inside.choice, Choice::OpenFolder(PathBuf::from("/Users/me/work/src")));
    assert_eq!(inside.logo, Some(assets::FOLDER));
    assert!(inside.title.starts_with("src"), "{}", inside.title);
    let itself = Entry::browsed_folder(Path::new("/Users/me/work"), Some("This folder".into()));
    assert_eq!(itself.detail.as_deref(), Some("This folder"), "the folder that was typed is the first row, and says so");
    assert_ne!(inside.choice, Entry::browsed_path(Path::new("/Users/me/work/src"), true, None).choice, "the list of recent paths types the path");
}

#[test]
fn a_row_of_the_list_is_not_found_by_the_one_search_not_kept_among_what_was_picked_and_named_for_scripts() {
    let choice = Choice::OpenFolder(PathBuf::from("/a/b"));
    assert!(choice.kind().is_none(), "the one search never lists it");
    assert_eq!(choice.key(), None, "the folder that was opened is not a thing to keep among what was picked lately");
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&choice, &mut counts), "palette-open-folder-in-tab-0");
    assert_eq!(probe_name(&Choice::OpenFolder(PathBuf::from("/a/c")), &mut counts), "palette-open-folder-in-tab-1");
}
