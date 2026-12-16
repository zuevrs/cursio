//! Enter on the row of a file that the one search found by its name opens the file in the viewer from its top, as the quick open of an editor does (`at_line.rs`, `Workspace::run_choice`). The name of
//! the file goes to the pane in front with the other key of the row (`⌘↵`), and that key opens nothing. The window is asked as the palette asks it when a row of the files is chosen; the files are
//! those of a folder made for the test.

use super::at_revision_tests::{described, open, with};
use super::*;
use crate::palette::Choice;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A project of two files.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let lines: String = (1..=40).map(|number| format!("line {number} of the file\n")).collect();
    std::fs::write(root.join("src/lib.rs"), lines).unwrap();
    std::fs::write(root.join("notes.txt"), "one\ntwo\n").unwrap();
    (scratch, root)
}

#[gpui_kit::test]
fn enter_on_the_row_of_a_file_opens_it_from_the_top_and_the_next_file_takes_its_place(cx: &mut TestAppContext) {
    let (_keep, root) = project("found-file");
    let opened = open(cx, &root, &[]);
    let lib = root.join("src/lib.rs");
    assert!(!described(cx, &opened).contains("preview:"), "nothing is open before the row is chosen");

    with(cx, &opened, |ws, window, cx| ws.run_choice(Choice::File(lib.clone()), false, false, window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview: src/lib.rs"), "{text}");
    assert!(text.contains("text, 40 lines"), "the whole file is read: {text}");
    assert!(!text.contains("preview picked:"), "a file that was found by its name has no line that it was found at: {text}");

    // The row of another file, chosen the same way: the viewer shows that one.
    let notes = root.join("notes.txt");
    with(cx, &opened, |ws, window, cx| ws.run_choice(Choice::File(notes.clone()), false, false, window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview: notes.txt") && !text.contains("preview: src/lib.rs"), "{text}");
}

#[gpui_kit::test]
fn the_other_key_of_the_row_takes_the_name_to_the_pane_in_front_and_opens_no_file(cx: &mut TestAppContext) {
    let (_keep, root) = project("found-file-name");
    let opened = open(cx, &root, &[]);
    let lib = root.join("src/lib.rs");
    with(cx, &opened, |ws, window, cx| ws.run_choice(Choice::File(lib.clone()), true, false, window, cx));
    assert!(!described(cx, &opened).contains("preview:"), "the name is what `⌘↵` takes, and the viewer stays shut");
}
