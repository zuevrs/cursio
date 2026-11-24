//! Select all in the viewer of a file (Command-A, the `select-all` row in the viewer's own context): every line of the text is picked, as a click on the
//! number of the first line and a click with Shift on the number of the last one pick them, so that `Add to prompt` hands an agent the whole text. Every key
//! goes through the window's real input path with the app's own keys bound; the files are those of a folder made for the test.

use super::at_revision_tests::{Opened, described, open, settle, with};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;

/// A folder with a text of four lines, a Markdown file, an empty file and a file that is not text.
fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::write(root.join("four.txt"), "one\ntwo\nthree\nfour\n").unwrap();
    std::fs::write(root.join("page.md"), "# Title\n\nSome words.\n").unwrap();
    std::fs::write(root.join("empty.txt"), "").unwrap();
    std::fs::write(root.join("logo.bin"), [0u8, 1, 2, 255]).unwrap();
    (scratch, root)
}

/// The lines that the viewer says are picked, as the harness words them (`L2`, `L1-4`), or none.
fn picked(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    described(cx, opened).lines().find_map(|line| line.strip_prefix("preview picked: ").map(str::to_string))
}

#[gpui_kit::test]
fn command_a_in_the_viewer_picks_every_line_and_the_agent_is_told_of_all_of_them(cx: &mut TestAppContext) {
    let (_keep, root) = folder("select-all-file");
    let opened = open(cx, &root, &[]);
    let (_, handle, view) = &opened;
    let path = root.join("four.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert_eq!(picked(cx, &opened), None, "nothing is picked until a number is clicked or the key is pressed");

    cx.simulate_keystrokes(*handle, "cmd-a");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L1-4"));
    let told = cx.update(|cx| view.read(cx).preview_message(cx)).expect("a file is open");
    assert!(told.contains("L1-4") && told.contains("one\ntwo\nthree\nfour"), "the agent is told of every line: {told}");

    // Pressed again it changes nothing.
    cx.simulate_keystrokes(*handle, "cmd-a");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L1-4"));
}

#[gpui_kit::test]
fn command_a_takes_the_place_of_the_lines_that_were_picked_and_escape_lets_them_go_before_it_puts_the_file_away(cx: &mut TestAppContext) {
    let (_keep, root) = folder("select-all-then-escape");
    let opened = open(cx, &root, &[]);
    let (_, handle, view) = &opened;
    let path = root.join("four.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));

    click(cx, *handle, "file-preview-line-", "file-preview-line-2");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L2"));
    cx.simulate_keystrokes(*handle, "cmd-a");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L1-4"), "one line was picked, and now they all are");

    cx.simulate_keystrokes(*handle, "escape");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened), None, "the first Escape lets the lines go");
    assert!(view.read_with(cx, |ws, _| ws.previewing()), "and the file is still there");
    cx.simulate_keystrokes(*handle, "escape");
    settle(cx, *handle);
    assert!(!view.read_with(cx, |ws, _| ws.previewing()), "the next one puts it away, as it did before");
}

#[gpui_kit::test]
fn command_a_picks_nothing_where_the_numbers_are_not_shown(cx: &mut TestAppContext) {
    let (_keep, root) = folder("select-all-nothing");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    for name in ["empty.txt", "logo.bin"] {
        let path = root.join(name);
        with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
        cx.simulate_keystrokes(*handle, "cmd-a");
        settle(cx, *handle);
        assert_eq!(picked(cx, &opened), None, "{name}: {}", described(cx, &opened));
    }

    // A Markdown file is the text it is written in at first, with numbers; as the page it makes it has none, and what a page has to pick is the page's own.
    let page = root.join("page.md");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&page, window, cx));
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    cx.simulate_keystrokes(*handle, "cmd-a");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened), None, "{}", described(cx, &opened));
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    cx.simulate_keystrokes(*handle, "cmd-a");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L1-3"), "shown as its text, it is picked as any text is");
}

#[test]
fn every_line_is_the_first_to_the_last_and_a_text_with_none_has_none() {
    let all = Picked::all(7).expect("a text of seven lines");
    assert_eq!((all.range().first, all.range().last), (1, 7));
    assert_eq!(Picked::all(1).map(|picked| picked.range().to_string()).as_deref(), Some("L1"));
    assert!(Picked::all(0).is_none());
}
