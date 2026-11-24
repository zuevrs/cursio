//! `Go to recent folder...` as the palette holds it: a command that opens a list, found by the words that a person says for changing the folder of a shell, with a row in
//! the table of keys that has Command-G where the shell of a pane waits for a command, and the rows of its list (a folder, named by its last part, with the folder that holds it).
use super::*;

fn place(query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(Command::GoToRecentDirectory))
}

#[test]
fn the_command_is_found_by_the_words_that_are_said_for_changing_the_folder() {
    for query in ["cd", "directory", "folder", "change", "lately", "jump"] {
        assert!(place(query).is_some(), "found by {query:?}");
    }
}

#[test]
fn the_command_opens_a_list_and_its_key_is_command_g_in_the_context_of_a_shell_that_waits_for_a_command() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::GoToRecentDirectory).count(), 1);
    assert!(Command::GoToRecentDirectory.opens_a_list(), "its row ends in a chevron: a list comes next");
    assert_eq!(Command::GoToRecentDirectory.key_id(), Some("go-to-recent-directory"));
    let row = crate::keymap::table::row_of("go-to-recent-directory").expect("it has a row in the table of keys");
    assert!(row.rebindable, "a person may give it another key, or none");
    let places: Vec<(&str, &[&str])> = row.binds.iter().map(|bind| (bind.context, bind.chords)).collect();
    assert_eq!(places, [(crate::keymap::table::PROMPT, &["cmd-g"][..])], "Command-G where a shell waits, and Find next keeps it everywhere else");
    assert_eq!(Command::GoToRecentDirectory.shortcut(), Some("\u{2318}G"));
    let at = |command: Command| Command::ALL.iter().position(|each| *each == command);
    assert_eq!(at(Command::GoToRecentDirectory), at(Command::InsertRecentPath).map(|at| at + 1), "next to the other list of folders and paths");
    assert_eq!(Choice::Command(Command::GoToRecentDirectory).key(), Some(format!("cmd:{}", Command::GoToRecentDirectory.title())));
}

#[test]
fn a_row_of_the_list_is_a_folder_that_carries_its_whole_path_and_is_not_one_of_the_paths_that_are_typed() {
    let folder = Entry::recent_directory(Path::new("/Users/me/work app"), "~");
    assert_eq!(folder.choice, Choice::RecentDirectory(PathBuf::from("/Users/me/work app")));
    assert!(folder.title.starts_with("work app"), "named by its last part: {}", folder.title);
    assert_eq!(folder.detail.as_deref(), Some("~"), "with the folder that holds it under the name");
    assert_eq!(folder.copy.as_deref(), Some("/Users/me/work app"), "Shift and Return copy the whole path");
    assert!(folder.keywords.contains("/Users/me/work"), "a part of the way finds it too");
    assert_eq!(folder.logo, Some(assets::FOLDER));
    assert_ne!(folder.choice, Choice::RecentPath(PathBuf::from("/Users/me/work app")), "Return goes there and does not type the path");
    let root = Entry::recent_directory(Path::new("/"), "/");
    assert_eq!(root.title, "/", "the root has no name of its own");
}

#[test]
fn a_row_of_the_list_is_not_found_by_the_one_search_not_kept_among_what_was_picked_and_named_for_scripts() {
    let choice = Choice::RecentDirectory(PathBuf::from("/a/b"));
    assert!(choice.kind().is_none(), "the one search never lists it");
    assert_eq!(choice.key(), None, "the folder that was gone to is not a thing to keep among what was picked lately");
    let mut counts = HashMap::new();
    assert_eq!(probe_name(&choice, &mut counts), "palette-recent-directory-0");
    assert_eq!(probe_name(&Choice::RecentDirectory(PathBuf::from("/a/c")), &mut counts), "palette-recent-directory-1");
}
