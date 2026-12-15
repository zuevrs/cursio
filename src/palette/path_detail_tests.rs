//! The second line of a file's row is its folders, and only such a line is read as a place that is cut in the middle when it is long (`rows::is_path`): the sentence that says what a command is
//! for, or how a Thread stands, is cut at its end.

use super::*;

#[test]
fn the_folders_of_a_file_are_a_place_and_no_other_second_line_is() {
    let path = std::path::Path::new("/project/src/lib/stop.ts");
    let file = Entry::file(path, "src/lib");
    assert_eq!(file.detail.as_deref(), Some("src/lib"));
    assert!(rows::is_path(&file.choice));
    let found = Entry::text_file(path, "src/lib", 3, 2);
    assert!(rows::is_path(&found.choice), "the head of a file that says the words has its folders under its name too");
    let line = Choice::Text { path: path.to_path_buf(), line: 3, head: false };
    assert!(!rows::is_path(&line), "a line of a file's text is code and not a place");
    let folder = std::path::Path::new("/project/src");
    assert!(rows::is_path(&Entry::recent_directory(folder, "/project").choice));
    assert!(rows::is_path(&Choice::GoToFolder(folder.to_path_buf())));
    for choice in [Choice::History("ls".into()), Choice::Tab(0), Choice::Pane(1), Choice::Prefix(Narrow::Files)] {
        assert!(!rows::is_path(&choice), "{choice:?} says something else on its second line");
    }
}
