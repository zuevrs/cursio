//! A click on a path in a terminal's output opens the file in the viewer at the line the path named (`build100_g3`, t6, `at_line.rs`): the lines of the file come,
//! the one that was named is picked and the rest of the file is there; a line that the file does not have, line 0 and no line at all pick nothing; a Markdown file
//! is shown as its text so that the line can be seen; a second line asked of the file that is open is the one that is picked. What the pointer does in the pane is
//! in `view/path_link_window_tests.rs`; here the window is asked, as the pane asks it. The files are those of a folder made for the test.

use super::at_revision_tests::{described, open, with};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A project of a file of forty lines and a note of Markdown.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::create_dir_all(root.join("src")).unwrap();
    let lines: String = (1..=40).map(|number| format!("line {number} of the file\n")).collect();
    std::fs::write(root.join("src/lib.rs"), lines).unwrap();
    std::fs::write(root.join("notes.md"), "# Title\n\nA paragraph.\n\nMore.\n").unwrap();
    (scratch, root)
}

#[gpui_kit::test]
fn a_path_opened_at_a_line_has_that_line_picked_and_the_whole_file_is_there(cx: &mut TestAppContext) {
    let (_keep, root) = project("atline-pick");
    let opened = open(cx, &root, &[]);
    let path = root.join("src/lib.rs");

    with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, Some(12), window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview: src/lib.rs"), "{text}");
    assert!(text.contains("text, 40 lines"), "the whole file is read: {text}");
    assert!(text.contains("preview picked: L12\n"), "the line that was named is the one picked: {text}");

    // The same file asked for at another line: the line that is picked is the new one, and the file is read again for it.
    with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, Some(30), window, cx));
    let text = described(cx, &opened);
    assert!(text.contains("preview picked: L30") && !text.contains("preview picked: L12\n"), "{text}");

    // A line that the file does not have, line 0 and none at all pick nothing, and the file is shown as it is.
    for line in [Some(500), Some(41), Some(0), None] {
        with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, line, window, cx));
        let text = described(cx, &opened);
        assert!(text.contains("preview: src/lib.rs") && text.contains("text, 40 lines"), "{line:?}: {text}");
        assert!(!text.contains("preview picked:"), "{line:?} picks nothing: {text}");
    }

    // The first and the last line are lines.
    for line in [1, 40] {
        with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, Some(line), window, cx));
        assert!(described(cx, &opened).contains(&format!("preview picked: L{line}\n")), "line {line}");
    }
}

#[gpui_kit::test]
fn a_markdown_file_is_shown_as_its_text_so_that_the_line_can_be_seen(cx: &mut TestAppContext) {
    let (_keep, root) = project("atline-markdown");
    let opened = open(cx, &root, &[]);
    let path = root.join("notes.md");

    with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, Some(3), window, cx));
    assert!(described(cx, &opened).contains("preview picked: L3\n"));
    opened.2.read_with(cx, |ws, _| {
        let preview = ws.files.card.preview.as_ref().expect("open");
        assert!(preview.page == Page::Raw, "the text of the file, not its rendering");
    });

    // With no line it is what it always was: the page the file opens with.
    with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&path, None, window, cx));
    assert!(!described(cx, &opened).contains("preview picked:"));
}

#[gpui_kit::test]
fn a_file_that_is_not_there_opens_nothing_and_says_so(cx: &mut TestAppContext) {
    let (_keep, root) = project("atline-gone");
    let opened = open(cx, &root, &[]);
    let gone = root.join("src/not-there.rs");

    with(cx, &opened, |ws, window, cx| ws.preview_open_at_line(&gone, Some(3), window, cx));
    let text = described(cx, &opened);
    // What is opened for a name that is no file is the viewer's own line about it, and no line of it is picked.
    assert!(!text.contains("preview picked:"), "{text}");
}
