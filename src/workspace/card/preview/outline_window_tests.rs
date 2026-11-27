//! The list of headings beside a long Markdown page (`outline.rs`, b3389), in a window of GPUI's test platform: that a page of more than three screens has it at
//! the right of the page, that a short page, a card that is narrow and the text as it is written have none, and that a press on a row of it takes the page to
//! the heading. The files are made by the test in a folder of its own and the pane is a Terminal that nothing runs in. The page is read in the panel, at the right of the tree, and a
//! page wants 900 points of the file's column before it gives the list a column of its own (`outline::FROM_WIDTH`): the panel is made as wide as the window lets it go, in a window
//! of `WIDE` points, which leaves the file a column of 1036.

use super::table_tests::{Folder, Opened, ask, at, boxes, open_wide, said};
use super::*;
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

/// The width of the windows of these tests: with the panel as wide as it goes the file's column is 1036 points.
const WIDE: f32 = 1600.0;

/// A title, a line of words and then `parts` sections of a heading and a paragraph of many lines each: many screens of a window, however little room a
/// letter takes in the window of the test.
fn guide(parts: usize) -> String {
    let mut text = String::from("# Guide\n\nWhat this is.\n\n");
    for part in 1..=parts {
        text.push_str(&format!("## Part {part}\n\n{}\n\n", "Words that fill a line of the page and go on to the next. ".repeat(30)));
    }
    text
}

/// The row of the list of this name is in sight in it, as a hand needs it to be to press it: a click is where the row is drawn, and a row that the list has
/// scrolled out of its box (or that its box cuts off) is not hit there.
fn in_sight(cx: &mut TestAppContext, opened: &Opened, name: &str) {
    let found = boxes(cx, opened, "file-preview-outline");
    let (row, list) = (at(&found, name), at(&found, "file-preview-outline"));
    assert!(row[1] >= list[1] - 0.5 && row[1] + row[3] <= list[1] + list[3] + 0.5, "{name} is in sight in the list: {row:?} in {list:?}");
}

/// The file that was opened is shown as the page it makes, and drawn: a Markdown file opens as its text.
fn as_page(cx: &mut TestAppContext, opened: &Opened) {
    let (_, handle, view) = opened;
    cx.update_window(*handle, |_, _, cx| view.update(cx, |ws, cx| ws.preview_flip(cx))).unwrap();
    for _ in 0..6 {
        cx.update_window(*handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
    assert!(said(cx, opened).contains("preview page: rendered"), "{}", said(cx, opened));
}

fn across(cx: &mut TestAppContext, opened: &Opened) -> gpui_kit::ScrollHandle {
    opened.2.read_with(cx, |ws, _| ws.files.card.preview.as_ref().expect("a file is open").across.clone())
}

fn rows(found: &super::table_tests::Boxes) -> usize {
    found.keys().filter(|name| name.starts_with("file-preview-outline-")).count()
}

#[gpui_kit::test]
fn a_page_of_more_than_three_screens_has_the_list_of_its_headings_at_its_right(cx: &mut TestAppContext) {
    let folder = Folder::new("outline-long");
    let path = folder.write("guide.md", guide(40));
    let opened = open_wide(cx, (WIDE, 800.0), &folder.0);
    ask(cx, &opened, path);
    as_page(cx, &opened);
    let page = at(&boxes(cx, &opened, "file-preview-page"), "file-preview-page");
    let found = boxes(cx, &opened, "file-preview-outline");
    let list = at(&found, "file-preview-outline");
    assert_eq!(rows(&found), 41, "a row for the title and one for each of the forty parts: {:?}", found.keys().collect::<Vec<_>>());
    assert!(page[0] + page[2] <= list[0] + 0.5, "the page ends where the list begins: page {page:?}, list {list:?}");
    assert!(list[0] + list[2] <= WIDE + 0.5, "the list is inside the window: {list:?}");
    let (first, last) = (at(&found, "file-preview-outline-0"), at(&found, "file-preview-outline-40"));
    assert!(first[0] >= list[0] && first[1] >= list[1] - 0.5, "the first row is in the list: {first:?} in {list:?}");
    assert!(last[1] > first[1], "the rows go down the list in the order of the page: {first:?} then {last:?}");
}

#[gpui_kit::test]
fn a_short_page_a_narrow_card_and_the_text_as_it_is_written_have_no_list(cx: &mut TestAppContext) {
    let folder = Folder::new("outline-none");
    let long = folder.write("guide.md", guide(40));
    let short = folder.write("short.md", "# Short\n\n## One\n\nwords\n\n## Two\n\nwords\n\n## Three\n\nwords\n");
    // A page of one screen, however many headings it has.
    let opened = open_wide(cx, (WIDE, 800.0), &folder.0);
    ask(cx, &opened, short);
    as_page(cx, &opened);
    assert!(boxes(cx, &opened, "file-preview-outline").is_empty(), "a page that is one screen has no list");
    // A long page as the text it is written in.
    ask(cx, &opened, long);
    let raw = boxes(cx, &opened, "file-preview-outline");
    assert!(raw.is_empty(), "the lines of the file have no list beside them: {raw:?}");
    // The same file as a page has it...
    as_page(cx, &opened);
    assert!(boxes(cx, &opened, "file-preview-outline").contains_key("file-preview-outline"), "the page of it has a list");
    // ...and the window made narrower, the file has too little room to give a column to it.
    let (_, handle, _) = &opened;
    cx.update_window(*handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(800.0), gpui_kit::px(800.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    let found = boxes(cx, &opened, "file-preview-outline");
    assert!(found.is_empty(), "a file in a window of 800 points keeps its room for the page: {found:?}");
    assert!(boxes(cx, &opened, "file-preview-page").contains_key("file-preview-page"), "and the page is there");
}

#[gpui_kit::test]
fn a_press_on_a_row_of_the_list_takes_the_page_to_its_heading_and_the_first_row_to_the_top(cx: &mut TestAppContext) {
    let folder = Folder::new("outline-press");
    let path = folder.write("guide.md", guide(40));
    // A window tall enough for the whole list: the rows are in sight, each where a click on it lands.
    let opened = open_wide(cx, (WIDE, 1300.0), &folder.0);
    ask(cx, &opened, path);
    as_page(cx, &opened);
    let page = across(cx, &opened);
    boxes(cx, &opened, "file-preview-outline");
    let top = |page: &gpui_kit::ScrollHandle| f32::from(page.offset().y);
    assert_eq!(top(&page), 0.0, "the page begins at its top");
    assert!(f32::from(page.max_offset().y) > 2.0 * f32::from(page.bounds().size.height), "the page is of more than three screens");
    in_sight(cx, &opened, "file-preview-outline-10");
    click(cx, opened.1, "file-preview-outline", "file-preview-outline-10");
    boxes(cx, &opened, "file-preview-outline");
    let tenth = top(&page);
    assert!(tenth < -300.0, "the page is taken down to the tenth part: {tenth}");
    in_sight(cx, &opened, "file-preview-outline-30");
    click(cx, opened.1, "file-preview-outline", "file-preview-outline-30");
    boxes(cx, &opened, "file-preview-outline");
    let thirtieth = top(&page);
    assert!(thirtieth < tenth - 300.0, "and further to the thirtieth: {thirtieth} after {tenth}, the page goes {} down", f32::from(page.max_offset().y));
    in_sight(cx, &opened, "file-preview-outline-40");
    click(cx, opened.1, "file-preview-outline", "file-preview-outline-40");
    boxes(cx, &opened, "file-preview-outline");
    assert!(top(&page) <= thirtieth && top(&page) >= -f32::from(page.max_offset().y) - 0.5, "the last part is as far as the page goes: {}", top(&page));
    click(cx, opened.1, "file-preview-outline", "file-preview-outline-0");
    boxes(cx, &opened, "file-preview-outline");
    assert_eq!(top(&page), 0.0, "the title is at the top again");
}
