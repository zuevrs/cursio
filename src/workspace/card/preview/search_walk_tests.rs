//! The next and the previous search result (F4 and Shift-F4): a pick of a line that the one search found in the text of the files keeps the lines that the list showed, and
//! the two keys go through them from the one that was picked, round the ends, each in the viewer at its line. A terminal keeps F4 for its program, the palette that is open
//! is not moved behind, and the two rows of the palette are listed only while there are lines to go through. The window is the one `at_revision_tests` makes, with the app's
//! own keys, and every move goes through the real input path; the files are those of a folder made for the test.

use super::at_revision_tests::{Opened, described, open, settle, with};
use super::*;
use crate::palette::Command;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A project of two files that say `needle`: `a.txt` on two of its three lines and `b.txt` on its only line, so that the list of the search has three lines under two files.
fn project(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    std::fs::write(root.join("a.txt"), "one needle\nplain words\nanother needle\n").unwrap();
    std::fs::write(root.join("b.txt"), "a needle at the top\n").unwrap();
    (scratch, root)
}

/// The window of `at_revision_tests` with its one tab kept under the folder of the project, which is where the one search looks for the text of the files.
fn open_in(cx: &mut TestAppContext, root: &Path) -> Opened {
    let opened = open(cx, root, &[]);
    with(cx, &opened, |ws, _, _| ws.tabs[0].kept_with = Some(root.to_path_buf()));
    opened
}

/// The file that the viewer shows and the line that is picked in it, as the dump of the window says them: `a.txt L3`.
fn viewing(cx: &mut TestAppContext, opened: &Opened) -> String {
    let text = described(cx, opened);
    let file = text.lines().find_map(|line| line.strip_prefix("preview: ")).and_then(|rest| rest.split(" (").next()).unwrap_or("nothing");
    let picked = text.lines().find_map(|line| line.strip_prefix("preview picked: ")).unwrap_or("no line");
    format!("{file} {picked}")
}

fn press(cx: &mut TestAppContext, opened: &Opened, keys: &str) {
    cx.simulate_keystrokes(opened.1, keys);
    settle(cx, opened.1);
}

/// The one search at the text of `needle`, and a pick of the second line that it found (`a.txt`, line 3), which the viewer opens at.
fn pick_a_found_line(cx: &mut TestAppContext, opened: &Opened) {
    with(cx, opened, |ws, window, cx| ws.open_one("%needle", window, cx));
    let said = cx.update(|cx| opened.2.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).expect("the one search is open");
    // The files, and the lines under each: a.txt, its two lines, b.txt, its line.
    assert!(said.contains("query \"%needle\", 5 results"), "{said}");
    press(cx, opened, "down down");
    press(cx, opened, "enter");
    assert_eq!(viewing(cx, opened), "a.txt L3", "the line that was picked is the one that the viewer is at");
}

#[gpui_kit::test]
fn f4_goes_to_the_next_line_that_the_search_found_and_shift_f4_to_the_one_before_round_the_ends(cx: &mut TestAppContext) {
    let (_keep, root) = project("search-walk");
    let opened = open_in(cx, &root);
    pick_a_found_line(cx, &opened);

    press(cx, &opened, "f4");
    assert_eq!(viewing(cx, &opened), "b.txt L1", "F4: the line after the picked one, in the file after it");
    press(cx, &opened, "f4");
    assert_eq!(viewing(cx, &opened), "a.txt L1", "F4 from the last line goes round to the first");
    press(cx, &opened, "shift-f4");
    assert_eq!(viewing(cx, &opened), "b.txt L1", "Shift-F4 from the first line goes round to the last");
    press(cx, &opened, "shift-f4");
    assert_eq!(viewing(cx, &opened), "a.txt L3");
    press(cx, &opened, "shift-f4");
    assert_eq!(viewing(cx, &opened), "a.txt L1");
}

#[gpui_kit::test]
fn the_commands_say_so_where_nothing_was_searched_and_leave_the_viewer_alone(cx: &mut TestAppContext) {
    let (_keep, root) = project("search-walk-none");
    let opened = open_in(cx, &root);
    for command in [Command::NextSearchResult, Command::PreviousSearchResult] {
        with(cx, &opened, |ws, window, cx| ws.run_command(command, window, cx));
        let note = opened.2.read_with(cx, |ws, _| ws.panes[&1].note.as_ref().map(|note| note.text.clone()));
        assert!(note.as_deref().is_some_and(|note| note.contains("No search results")), "{command:?}: the corner of the pane says that there is nothing to go through: {note:?}");
        assert_eq!(viewing(cx, &opened), "nothing no line", "{command:?}: nothing was opened");
    }
}

#[gpui_kit::test]
fn a_terminal_keeps_f4_for_its_program_and_an_open_search_is_not_moved_behind(cx: &mut TestAppContext) {
    let (_keep, root) = project("search-walk-keeps");
    let opened = open_in(cx, &root);
    pick_a_found_line(cx, &opened);

    // The keyboard goes back to the pane, which is a terminal: its program owns F4 there, and the window's key does not take it.
    with(cx, &opened, |ws, window, cx| ws.focus_current(window, cx));
    press(cx, &opened, "f4");
    assert_eq!(viewing(cx, &opened), "a.txt L3", "F4 went to the program in the pane and the viewer stayed where it was");
    press(cx, &opened, "shift-f4");
    assert_eq!(viewing(cx, &opened), "a.txt L3", "so did Shift-F4");

    // With the one search open the keys belong to it: nothing is opened behind it.
    press(cx, &opened, "cmd-shift-p");
    press(cx, &opened, "f4");
    assert_eq!(viewing(cx, &opened), "a.txt L3", "the open search is not a window to step in");
}

#[gpui_kit::test]
fn the_two_rows_of_the_palette_are_there_only_while_there_are_lines_to_go_through(cx: &mut TestAppContext) {
    let (_keep, root) = project("search-walk-rows");
    let opened = open_in(cx, &root);
    let listed = |cx: &mut TestAppContext, opened: &Opened, command: Command| {
        opened.2.read_with(cx, |ws, cx| ws.palette_entries(cx).iter().any(|entry| entry.choice == crate::palette::Choice::Command(command)))
    };
    assert!(!listed(cx, &opened, Command::NextSearchResult) && !listed(cx, &opened, Command::PreviousSearchResult), "no search, no row");
    pick_a_found_line(cx, &opened);
    assert!(listed(cx, &opened, Command::NextSearchResult) && listed(cx, &opened, Command::PreviousSearchResult), "the rows are there once a line was picked");

    // A row of the palette is the same command as the key: it goes on to the next line.
    with(cx, &opened, |ws, window, cx| ws.run_command(Command::NextSearchResult, window, cx));
    assert_eq!(viewing(cx, &opened), "b.txt L1");
    with(cx, &opened, |ws, window, cx| ws.run_command(Command::PreviousSearchResult, window, cx));
    assert_eq!(viewing(cx, &opened), "a.txt L3");
}

#[gpui_kit::test]
fn a_later_search_replaces_the_lines_that_were_kept(cx: &mut TestAppContext) {
    let (_keep, root) = project("search-walk-again");
    let opened = open_in(cx, &root);
    pick_a_found_line(cx, &opened);
    // Another search, for words that only `b.txt` says: its one line is all that F4 has now.
    with(cx, &opened, |ws, window, cx| ws.open_one("%at the top", window, cx));
    press(cx, &opened, "enter");
    assert_eq!(viewing(cx, &opened), "b.txt L1");
    press(cx, &opened, "f4");
    assert_eq!(viewing(cx, &opened), "b.txt L1", "one line is its own next");
}

/// A project of one file that says `needle` on eight of its lines, one to eight: the list of the search shows five of them (`text_find::MOST_LINES`) and counts the other three.
fn project_of_many_hits(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let lines: String = (1..=8).map(|number| format!("hit {number} needle\n")).collect();
    std::fs::write(root.join("many.txt"), lines).unwrap();
    (scratch, root)
}

#[gpui_kit::test]
fn f4_goes_through_every_line_that_a_file_says_the_words_on_and_not_only_the_five_that_the_list_shows(cx: &mut TestAppContext) {
    let (_keep, root) = project_of_many_hits("search-walk-many");
    let opened = open_in(cx, &root);
    with(cx, &opened, |ws, window, cx| ws.open_one("%needle", window, cx));
    let said = cx.update(|cx| opened.2.read(cx).palette.as_ref().map(|palette| palette.read(cx).describe(cx))).expect("the one search is open");
    // The file's own row and five of its eight lines: the list is as short as it was.
    assert!(said.contains("query \"%needle\", 6 results"), "{said}");
    press(cx, &opened, "down");
    press(cx, &opened, "enter");
    assert_eq!(viewing(cx, &opened), "many.txt L1", "the first line that the list shows is picked");

    // F4 from the first of the eight goes through the other seven, in the viewer at each, and the eighth press goes round to the first.
    let walked: Vec<String> = (0..8)
        .map(|_| {
            press(cx, &opened, "f4");
            viewing(cx, &opened)
        })
        .collect();
    let wanted: Vec<String> = (2..=8).chain([1]).map(|number| format!("many.txt L{number}")).collect();
    assert_eq!(walked, wanted, "F4 goes through the lines past the fifth too");
    press(cx, &opened, "shift-f4");
    assert_eq!(viewing(cx, &opened), "many.txt L8", "Shift-F4 from the first goes round to the last of the eight");
}
