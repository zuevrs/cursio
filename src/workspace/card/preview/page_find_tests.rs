//! Finding words in a Markdown page (`page_find.rs`): Command-F with the page in front opens a bar under the head with the keyboard in its field, the places that say the words are counted as
//! they are typed, Enter goes to the next one and Shift and Enter to the one before it, Escape puts the bar away before it puts the file away, and a file that is shown as the lines it is written
//! in has no such bar. The keys go through the window's real input path with the app's own keys bound; the files are those of a folder made for the test.

use super::at_revision_tests::{Opened, described, open, settle, with};
use super::*;
use crate::testkit::scratch::Scratch;
use crate::workspace::popover_kit::drawn;
use gpui_kit::TestAppContext;

/// A folder with a Markdown file that says `alpha` three times (once with a capital) and a text that says it twice.
fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::write(root.join("page.md"), "# Notes\n\nalpha beta alpha\n\nSecond paragraph says Alpha once more.\n").unwrap();
    std::fs::write(root.join("plain.txt"), "alpha\nbeta\nalpha\n").unwrap();
    (scratch, root)
}

/// What the harness says of the find of the page: `open`, `2/3`, `none` or `closed`; none while it has not been asked for.
fn said(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    described(cx, opened).lines().find_map(|line| line.strip_prefix("preview find: ").map(str::to_string))
}

fn bar_is_open(cx: &mut TestAppContext, opened: &Opened) -> bool {
    drawn(cx, opened.1, "page-find-").contains(&"page-find-bar".to_string())
}

fn has_keyboard(cx: &mut TestAppContext, opened: &Opened) -> bool {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, window, cx| view.read(cx).page_find_has_keyboard(window, cx)).unwrap()
}

/// The Markdown file in the viewer, set as a page.
fn page_of(cx: &mut TestAppContext, opened: &Opened, root: &Path) {
    let path = root.join("page.md");
    with(cx, opened, |ws, window, cx| ws.preview_open(&path, window, cx));
    with(cx, opened, |ws, _, cx| ws.preview_flip(cx));
    assert!(described(cx, opened).contains("preview page: rendered"), "{}", described(cx, opened));
}

#[gpui_kit::test]
fn command_f_on_a_page_opens_a_bar_with_the_keyboard_in_its_field_and_counts_the_places_that_say_the_words(cx: &mut TestAppContext) {
    let (_keep, root) = folder("page-find");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    page_of(cx, &opened, &root);
    assert!(!bar_is_open(cx, &opened), "there is no bar until it is asked for");
    assert_eq!(said(cx, &opened), None);

    cx.simulate_keystrokes(*handle, "cmd-f");
    settle(cx, *handle);
    assert!(bar_is_open(cx, &opened), "{}", described(cx, &opened));
    assert_eq!(said(cx, &opened).as_deref(), Some("open"));
    assert!(has_keyboard(cx, &opened), "the keyboard is in the field of the bar");

    cx.simulate_keystrokes(*handle, "a l p h a");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"), "capitals do not count, so the one with a capital is a place too: {}", described(cx, &opened));
    cx.simulate_keystrokes(*handle, "x");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("none"));
    cx.simulate_keystrokes(*handle, "backspace");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"));
    // Nothing typed, and words that are only blanks, ask for nothing.
    cx.simulate_keystrokes(*handle, "backspace backspace backspace backspace backspace");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("open"), "{}", described(cx, &opened));
    cx.simulate_keystrokes(*handle, "space");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("open"), "{}", described(cx, &opened));
}

/// A page that writes a letter and its mark apart (a file saved on a Mac, or copied from a web page, often does) says the words that the bar asks with the letter as one: the words are on the page, and the
/// line that says them is the place, lit whole, as the find of a file lights a line whose letter it cannot tell by itself (`find::look`).
#[gpui_kit::test]
fn a_page_that_writes_a_letter_and_its_mark_apart_is_found_by_the_letter_as_one_and_the_line_is_the_place(cx: &mut TestAppContext) {
    let scratch = Scratch::new("page-find-folded");
    let root = scratch.create().to_path_buf();
    std::fs::write(root.join("page.md"), "# Notes\n\nA cafe\u{301} by the river.\n\nNothing else here.\n").unwrap();
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    page_of(cx, &opened, &root);

    cx.simulate_keystrokes(*handle, "cmd-f");
    settle(cx, *handle);
    cx.simulate_input(*handle, "caf\u{e9}");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("1/1"), "the words are on the page, with the letter written the other way: {}", described(cx, &opened));
    cx.simulate_input(*handle, "x");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("none"), "a line that does not say them is no place");
}

#[gpui_kit::test]
fn enter_goes_to_the_next_place_and_shift_enter_to_the_one_before_it_and_an_end_goes_round_to_the_other(cx: &mut TestAppContext) {
    let (_keep, root) = folder("page-find-steps");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;
    page_of(cx, &opened, &root);

    cx.simulate_keystrokes(*handle, "cmd-f a l p h a");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"));
    for (keys, then) in [("enter", "2/3"), ("enter", "3/3"), ("enter", "1/3"), ("shift-enter", "3/3"), ("shift-enter", "2/3"), ("down", "3/3"), ("up", "2/3")] {
        cx.simulate_keystrokes(*handle, keys);
        settle(cx, *handle);
        assert_eq!(said(cx, &opened).as_deref(), Some(then), "after {keys}: {}", described(cx, &opened));
    }
    assert!(has_keyboard(cx, &opened), "the keyboard stays in the field while the places are gone through");
}

#[gpui_kit::test]
fn escape_puts_the_bar_away_before_it_puts_the_file_away_and_command_g_asks_for_it_again(cx: &mut TestAppContext) {
    let (_keep, root) = folder("page-find-escape");
    let opened = open(cx, &root, &[]);
    let (_, handle, view) = &opened;
    page_of(cx, &opened, &root);

    cx.simulate_keystrokes(*handle, "cmd-f a l p h a escape");
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened), "the first Escape puts the bar away");
    assert_eq!(said(cx, &opened).as_deref(), Some("closed"));
    assert!(view.read_with(cx, |ws, _| ws.previewing()), "and the file is still there");
    let in_viewer = cx.update_window(*handle, |_, window, cx| view.read(cx).peek_focus.is_focused(window)).unwrap();
    assert!(in_viewer, "the keyboard is the viewer's again");

    // Command-G opens the bar again, on the words that were asked for, and goes on through them; Shift with it goes back.
    cx.simulate_keystrokes(*handle, "cmd-g");
    settle(cx, *handle);
    assert!(bar_is_open(cx, &opened));
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"), "{}", described(cx, &opened));
    cx.simulate_keystrokes(*handle, "cmd-g");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("2/3"));
    cx.simulate_keystrokes(*handle, "cmd-shift-g");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"));

    // With the keyboard out of the field (a click on the page does that) Escape still puts the bar away first.
    with(cx, &opened, |ws, window, cx| window.focus(&ws.peek_focus.clone(), cx));
    cx.simulate_keystrokes(*handle, "escape");
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened));
    assert!(view.read_with(cx, |ws, _| ws.previewing()), "the file is put away by the next one");
    cx.simulate_keystrokes(*handle, "escape");
    settle(cx, *handle);
    assert!(!view.read_with(cx, |ws, _| ws.previewing()));
}

#[gpui_kit::test]
fn a_page_shown_as_its_lines_and_a_text_have_no_bar_and_the_page_has_it_again_when_it_comes_back(cx: &mut TestAppContext) {
    let (_keep, root) = folder("page-find-kinds");
    let opened = open(cx, &root, &[]);
    let (_, handle, _) = &opened;

    // The Markdown file as the text it is written in, and a text: no bar of a page, and nothing said of one. Mended to the new fact (b3562): Command-F is not left to what is behind any
    // more, the lines have a find of their own (`find.rs`), which says `preview lines find` and draws `preview-find-bar`, so neither is what this reads.
    let page = root.join("page.md");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&page, window, cx));
    cx.simulate_keystrokes(*handle, "cmd-f");
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened) && said(cx, &opened).is_none(), "the lines are not a page: {}", described(cx, &opened));
    let plain = root.join("plain.txt");
    with(cx, &opened, |ws, window, cx| ws.preview_open(&plain, window, cx));
    cx.simulate_keystrokes(*handle, "cmd-f");
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened) && said(cx, &opened).is_none());

    // The page: the bar, and flipping to the lines hides it and flipping back brings it back with what it counted.
    page_of(cx, &opened, &root);
    cx.simulate_keystrokes(*handle, "cmd-f a l p h a");
    settle(cx, *handle);
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"));
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    settle(cx, *handle);
    assert!(!bar_is_open(cx, &opened), "a bar over lines that are not a page would find nothing");
    assert_eq!(said(cx, &opened), None);
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    settle(cx, *handle);
    assert!(bar_is_open(cx, &opened));
    assert_eq!(said(cx, &opened).as_deref(), Some("1/3"));

    // Another file is another find: nothing of this one goes with it.
    with(cx, &opened, |ws, window, cx| ws.preview_open(&plain, window, cx));
    with(cx, &opened, |ws, window, cx| ws.preview_open(&page, window, cx));
    with(cx, &opened, |ws, _, cx| ws.preview_flip(cx));
    assert!(!bar_is_open(cx, &opened) && said(cx, &opened).is_none(), "{}", described(cx, &opened));
}
