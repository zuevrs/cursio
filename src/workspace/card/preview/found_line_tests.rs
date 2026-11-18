//! A line that the one search found in the text of the files is opened in the viewer at that line (b1620, his A994, `at_line.rs`): the file that the path
//! names is read whole and the line is the one that is picked, a second line of the file that is open is the one that is picked then, and a line that is
//! not a line picks nothing. The window is asked as the palette asks it when a row of the found lines is chosen; the files are those of a folder made for the test.

use super::at_revision_tests::{described, open, with};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A project of a file of forty lines.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let lines: String = (1..=40).map(|number| format!("line {number} of the file\n")).collect();
    std::fs::write(root.join("src/lib.rs"), lines).unwrap();
    (scratch, root)
}

#[gpui_kit::test]
fn a_line_that_the_search_of_the_text_found_is_opened_in_the_viewer_and_picked(cx: &mut TestAppContext) {
    let (_keep, root) = project("found-line");
    let opened = open(cx, &root, &[]);
    let path = root.join("src/lib.rs");

    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 12, window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview: src/lib.rs"), "{text}");
    assert!(text.contains("text, 40 lines"), "the whole file is read, not only the line: {text}");
    assert!(text.contains("preview picked: L12\n"), "the line that the search found is the one picked: {text}");

    // Another line of the same file, as the next row of the search is chosen: the one that is picked is the new one.
    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 30, window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview picked: L30") && !text.contains("preview picked: L12\n"), "{text}");

    // The first line is a line, and line 0 is not: it picks nothing and the file is shown as it is.
    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 1, window, cx));
    assert!(described(cx, &opened).contains("preview picked: L1\n"));
    with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, 0, window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview: src/lib.rs") && !text.contains("preview picked:"), "{text}");
}
