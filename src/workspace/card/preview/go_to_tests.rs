//! `Go to line` in the viewer of a file (Control-G and the row of the palette, `go_to.rs`): a bar with a field opens under the head, Enter picks the line that was typed
//! and brings it into view, a number that is no line is told and kept, and Escape puts the bar away before it puts the file away. The keys go through the window's real input
//! path with the app's own keys bound; the files are those of a folder made for the test.

use super::at_revision_tests::{Opened, described, open, settle, with};
use super::*;
use crate::palette::{Choice, Command};
use crate::testkit::scratch::Scratch;
use crate::workspace::popover_kit::drawn;
use gpui_kit::TestAppContext;

/// A folder with a text of thirty lines, a Markdown file of forty and a file that is not text.
fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::write(root.join("thirty.txt"), (1..=30).map(|n| format!("line {n}\n")).collect::<String>()).unwrap();
    std::fs::write(root.join("page.md"), (1..=40).map(|n| format!("words {n}\n\n")).collect::<String>()).unwrap();
    std::fs::write(root.join("logo.bin"), [0u8, 1, 2, 255]).unwrap();
    (scratch, root)
}

fn picked(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    described(cx, opened).lines().find_map(|line| line.strip_prefix("preview picked: ").map(str::to_string))
}

fn bar_is_open(cx: &mut TestAppContext, opened: &Opened) -> bool {
    drawn(cx, opened.1, "preview-go-").contains(&"preview-go-bar".to_string())
}

#[gpui_kit::test]
fn control_g_opens_a_bar_with_the_keyboard_in_it_and_enter_picks_the_line_that_was_typed(cx: &mut TestAppContext) {
    let (_keep, root) = folder("go-to-line");
    let opened = open(cx, &root, &[]);
    let (_, handle, view) = &opened;
    let path = root.join("thirty.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert!(!bar_is_open(cx, &opened), "there is no bar until it is asked for");

    cx.simulate_keystrokes(*handle, "ctrl-g");
    settle(cx, *handle);
    assert!(bar_is_open(cx, &opened));
    let has_keys = cx.update_window(*handle, |_, window, cx| view.read(cx).preview_go_to_has_keyboard(window, cx)).unwrap();
    assert!(has_keys, "the keyboard is in the field of the bar");

    cx.simulate_keystrokes(*handle, "1 2 enter");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L12"), "{}", described(cx, &opened));
    assert!(!bar_is_open(cx, &opened), "the bar is put away once the line is picked");
    let in_viewer = cx.update_window(*handle, |_, window, cx| view.read(cx).peek_focus.is_focused(window)).unwrap();
    assert!(in_viewer, "and the keyboard is the viewer's again");
}

#[gpui_kit::test]
fn a_line_past_the_end_is_the_last_one(cx: &mut TestAppContext) {
    let (_keep, root) = folder("go-to-line-past");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    let path = root.join("thirty.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));

    cx.simulate_keystrokes(*handle, "ctrl-g 9 9 9 enter");
    settle(cx, *handle);
    assert_eq!(picked(cx, &opened).as_deref(), Some("L30"));
}

#[gpui_kit::test]
fn words_that_name_no_line_leave_the_bar_open_and_say_what_it_takes_until_something_is_typed(cx: &mut TestAppContext) {
    let (_keep, root) = folder("go-to-line-refused");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    let path = root.join("thirty.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));

    cx.simulate_keystrokes(*handle, "ctrl-g a b c enter");
    settle(cx, *handle);
    assert!(bar_is_open(cx, &opened), "the bar stays");
    assert_eq!(picked(cx, &opened), None, "and no line is picked");
    assert!(drawn(cx, *handle, "preview-go-").contains(&"preview-go-takes".to_string()), "it says what it takes: {:?}", drawn(cx, *handle, "preview-go-"));
    cx.simulate_keystrokes(*handle, "backspace");
    settle(cx, *handle);
    assert!(!drawn(cx, *handle, "preview-go-").contains(&"preview-go-takes".to_string()), "typing takes the words away");
    cx.simulate_keystrokes(*handle, "backspace backspace 0 enter");
    settle(cx, *handle);
    assert!(bar_is_open(cx, &opened), "line 0 is no line");
}

#[gpui_kit::test]
fn escape_puts_the_bar_away_before_it_puts_the_file_away(cx: &mut TestAppContext) {
    let (_keep, root) = folder("go-to-line-escape");
    let opened = open(cx, &root, &[]);
    let (_, handle, view) = &opened;
    let path = root.join("thirty.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));

    cx.simulate_keystrokes(*handle, "ctrl-g escape");
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened), "the first Escape puts the bar away");
    assert!(view.read_with(cx, |ws, _| ws.previewing()), "and the file is still there");
    cx.simulate_keystrokes(*handle, "escape");
    settle(cx, *handle);
    assert!(!view.read_with(cx, |ws, _| ws.previewing()), "the next one puts the file away");
}

#[gpui_kit::test]
fn a_file_that_is_not_text_has_no_bar_and_a_markdown_page_is_shown_as_its_text_when_a_line_is_asked_for(cx: &mut TestAppContext) {
    let (_keep, root) = folder("go-to-line-kinds");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    let bin = root.join("logo.bin");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&bin, window, cx));
    cx.simulate_keystrokes(*handle, "ctrl-g");
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened), "a file that is not text has no lines to go to");

    let page = root.join("page.md");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&page, window, cx));
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    assert!(described(cx, &opened).contains("preview page: rendered"), "{}", described(cx, &opened));
    cx.simulate_keystrokes(*handle, "ctrl-g 7 enter");
    settle(cx, *handle);
    assert!(described(cx, &opened).contains("preview page: raw"), "the page becomes the text it is written in, where the line is: {}", described(cx, &opened));
    assert_eq!(picked(cx, &opened).as_deref(), Some("L7"));
}

#[gpui_kit::test]
fn the_palette_lists_go_to_line_while_a_text_is_open_and_its_row_opens_the_same_bar(cx: &mut TestAppContext) {
    let (_keep, root) = folder("go-to-line-palette");
    let opened = open(cx, &root, &[]);
    let (_, handle, view) = &opened;
    let listed = |cx: &mut TestAppContext| {
        cx.update(|cx| view.read(cx).palette_entries(cx).iter().any(|entry| matches!(entry.choice, Choice::Command(Command::GoToLine))))
    };
    assert!(!listed(cx), "with no file open there is no line to go to");
    let path = root.join("thirty.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    assert!(listed(cx));
    assert_eq!(Command::GoToLine.key_id(), Some("go-to-line"));

    with(cx, &opened, |ws, window, cx| ws.run_command(Command::GoToLine, window, cx));
    assert!(bar_is_open(cx, &opened));

    let bin = root.join("logo.bin");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&bin, window, cx));
    assert!(!listed(cx), "a file that is not text has none either");
    let _ = handle;
}
