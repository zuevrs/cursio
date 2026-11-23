//! What the screen of a Terminal names for Quick Look (`TerminalView::quick_look_found`, b3544), on a pane of GPUI's test platform: the files on the rows that are drawn, a path that
//! the screen wrapped over two rows, what is scrolled back, and the two cases that have no file here (no folder known, the way to another computer).

use super::path_link_window_tests::Pane;
use super::*;
use crate::quicklook::Seen;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// A folder with `out/a.png` and `notes.md` in it.
fn folder(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = crate::os_fs::canonical(scratch.create()).unwrap();
    std::fs::create_dir_all(root.join("out")).unwrap();
    std::fs::write(root.join("out/a.png"), "x").unwrap();
    std::fs::write(root.join("notes.md"), "x").unwrap();
    (scratch, root)
}

fn seen(cx: &mut TestAppContext, pane: &Pane) -> Seen {
    cx.update(|cx| pane.view.read(cx).quick_look_found(cx))
}

fn columns(cx: &mut TestAppContext, pane: &Pane) -> usize {
    cx.update(|cx| pane.terminal.read(cx).term.lock().grid().columns())
}

#[gpui_kit::test]
fn the_files_on_the_rows_that_are_drawn_are_found_in_their_order(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let (_scratch, root) = folder("ql-view-rows");
    let pane = Pane::open(cx, 7301);
    pane.runs(cx, &root, None);
    pane.show(cx, "built out/a.png\r\nsee https://example.com/x.png and notes.md:3\r\n");
    assert_eq!(seen(cx, &pane), Seen::Files(vec![root.join("out/a.png"), root.join("notes.md")]));
}

#[gpui_kit::test]
fn a_path_that_the_screen_wrapped_over_two_rows_is_read_whole(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let (_scratch, root) = folder("ql-view-wrap");
    let pane = Pane::open(cx, 7302);
    pane.runs(cx, &root, None);
    // `out/a.png` begins four cells from the right edge, so its last five letters are on the next row.
    let pad = " ".repeat(columns(cx, &pane) - 4);
    pane.show(cx, &format!("{pad}out/a.png\r\n"));
    assert_eq!(seen(cx, &pane), Seen::Files(vec![root.join("out/a.png")]));
}

#[gpui_kit::test]
fn what_is_scrolled_back_is_read_as_it_is_drawn(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let (_scratch, root) = folder("ql-view-back");
    let pane = Pane::open(cx, 7303);
    pane.runs(cx, &root, None);
    // A pane of the test keeps a hundred lines that went off the top, so twenty more lines than the screen has rows under the file's line leave it in what can be scrolled back to. Mended to the new
    // fact (the stack of the wave): the number of rows of the test window is what the window and the cell make of it, and sixty lines were no more than the rows once the cell was a little lower.
    let rows = cx.update(|cx| pane.terminal.read(cx).term.lock().grid().screen_lines());
    let filler: String = (0..rows + 20).map(|number| format!("line {number}\r\n")).collect();
    pane.show(cx, &format!("notes.md\r\n{filler}"));
    assert_eq!(seen(cx, &pane), Seen::Nothing { web: 0 }, "the file is far above the rows that are drawn");

    cx.update(|cx| pane.terminal.read(cx).term.lock().scroll_display(alacritty_terminal::grid::Scroll::Top));
    pane.draw(cx);
    assert_eq!(seen(cx, &pane), Seen::Files(vec![root.join("notes.md")]), "scrolled to the top, it is what is drawn");
}

#[gpui_kit::test]
fn no_folder_and_the_way_to_another_computer_have_no_file_here(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let (_scratch, root) = folder("ql-view-none");
    let pane = Pane::open(cx, 7304);
    pane.show(cx, "out/a.png and https://example.com/x.png\r\n");
    assert_eq!(seen(cx, &pane), Seen::Nothing { web: 1 }, "no folder is known for the pane: no path is a file, and the address is still counted");

    pane.runs(cx, &root, Some("ssh"));
    assert_eq!(seen(cx, &pane), Seen::Elsewhere, "the paths are another computer's");
    pane.runs(cx, &root, Some("zsh"));
    assert_eq!(seen(cx, &pane), Seen::Files(vec![root.join("out/a.png")]));
}
