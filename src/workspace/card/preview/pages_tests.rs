//! A PDF in the viewer, in a window of GPUI's test platform: that it opens as pages stacked in a column, each at the width of the card, which of them are
//! drawn and when, the foot that says where the scroll is, the fifty that are the most, the words of a file that is damaged or wants a password, a
//! `.pdf` that is not one, and the keys. The files are written by the test (`pdf_pages::samples`), in a folder of its own.

use super::table_tests::{Folder, Opened, ask, at, boxes, key, open, said};
use super::*;
use crate::pdf_pages::samples;
use gpui_kit::TestAppContext;

/// A file of `pages` pages of a Letter each, the first of them with a red square, written as `name`.
fn report(folder: &Folder, name: &str, pages: usize) -> PathBuf {
    let page = ("/MediaBox [0 0 612 792]", "1 0 0 rg 72 600 120 120 re f");
    folder.write(name, samples::pdf(&vec![page; pages], "", &[]))
}

/// What is drawn: the numbers (from 0) that the harness says, in order.
fn drawn(said: &str) -> Vec<usize> {
    let line = said.lines().find_map(|line| line.strip_prefix("preview pdf drawn:")).unwrap_or("");
    line.split_whitespace().filter_map(|number| number.parse().ok()).collect()
}

fn open_pdf(cx: &mut TestAppContext, folder: &Folder, name: &str, size: (f32, f32)) -> Opened {
    let path = folder.0.join(name);
    let opened = open(cx, size, &folder.0);
    ask(cx, &opened, path);
    opened
}

#[gpui_kit::test]
fn a_pdf_opens_as_pages_one_under_the_other_each_at_the_width_of_the_card(cx: &mut TestAppContext) {
    let folder = Folder::new("pdf-pages");
    report(&folder, "report.pdf", 3);
    let opened = open_pdf(cx, &folder, "report.pdf", (1000.0, 800.0));
    let said = said(cx, &opened);
    assert!(said.contains("preview: report.pdf (") && said.contains(") pdf, 3 pages"), "{said}");
    assert!(said.contains("preview pdf: 3 pages, 3 laid out, 0 more"), "{said}");
    assert!(said.contains("preview pdf at: Page 1 of 3"), "{said}");
    let found = boxes(cx, &opened, "preview-pdf");
    let (area, first, second, third) = (at(&found, "preview-pdf"), at(&found, "preview-pdf-page-0"), at(&found, "preview-pdf-page-1"), at(&found, "preview-pdf-page-2"));
    assert!((first[2] - (area[2] - 32.0)).abs() <= 1.0, "a page is as wide as the card less the room at both sides: {first:?} in {area:?}");
    assert_eq!((first[0], first[2]), (second[0], second[2]), "the pages have one left edge and one width");
    assert!((first[3] / first[2] - 792.0 / 612.0).abs() < 0.01, "a page keeps its shape: {first:?}");
    assert_eq!(second[1], first[1] + first[3] + 16.0, "room of 16 points between two pages");
    assert_eq!(third[1], second[1] + second[3] + 16.0);
    assert!(found.contains_key("preview-pdf-foot"), "{found:?}");
}

#[gpui_kit::test]
fn the_pages_near_the_view_are_drawn_and_a_page_far_below_it_is_not_until_the_scroll_comes_to_it(cx: &mut TestAppContext) {
    let folder = Folder::new("pdf-drawn");
    report(&folder, "long.pdf", 12);
    let opened = open_pdf(cx, &folder, "long.pdf", (1000.0, 800.0));
    let first = drawn(&said(cx, &opened));
    assert!(first.contains(&0) && !first.contains(&5) && !first.contains(&11), "the first screen: only the pages near it are drawn: {first:?}");
    key(cx, &opened, "end");
    let last = drawn(&said(cx, &opened));
    assert!(last.contains(&11) && !last.contains(&6), "at the end the last page is drawn: {last:?}");
    assert!(last.len() <= crate::pdf_pages::MOST_KEPT, "the cache holds a few: {last:?}");
    let s = said(cx, &opened);
    assert!(s.contains("preview pdf at: Page 12 of 12"), "{s}");
    // Going back: the cache keeps a few pages out of sight, and the first page is drawn again when the scroll is at it.
    key(cx, &opened, "home");
    let back = drawn(&said(cx, &opened));
    assert!(back.contains(&0) && back.len() <= crate::pdf_pages::MOST_KEPT, "{back:?}");
}

#[gpui_kit::test]
fn a_file_of_more_than_fifty_pages_lays_out_fifty_and_says_so_in_one_line(cx: &mut TestAppContext) {
    let folder = Folder::new("pdf-sixty");
    let page = ("/MediaBox [0 0 200 100]", "0 g 10 10 20 20 re f");
    folder.write("sixty.pdf", samples::pdf(&vec![page; 60], "", &[]));
    let opened = open_pdf(cx, &folder, "sixty.pdf", (1000.0, 800.0));
    let said = said(cx, &opened);
    assert!(said.contains("preview pdf: 60 pages, 50 laid out, 10 more"), "{said}");
    // Which page is under the middle of the view depends on the width of the column (the panel's is narrow, so its pages are small and the middle is a page further down): the foot says
    // how many pages there are and how many more, whichever page that is.
    assert!(said.contains("preview pdf at: Page ") && said.contains(" of 50 \u{b7} and 10 more pages"), "{said}");
    // The scroll goes to the end first: the file is read in the panel's narrow column, where the pages far below the view are not painted until the scroll comes to them.
    key(cx, &opened, "end");
    let found = boxes(cx, &opened, "preview-pdf-page-");
    assert!(found.contains_key("preview-pdf-page-49") && !found.contains_key("preview-pdf-page-50"), "{:?}", found.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_file_that_is_damaged_or_wants_a_password_says_so_with_its_name_and_shows_nothing_else(cx: &mut TestAppContext) {
    let folder = Folder::new("pdf-trouble");
    folder.write("damaged.pdf", b"%PDF-1.4\nthe rest of this file is not a PDF\n");
    folder.write("locked.pdf", samples::locked());
    let opened = open_pdf(cx, &folder, "damaged.pdf", (1000.0, 800.0));
    let one = said(cx, &opened);
    assert!(one.contains("not shown: damaged.pdf is damaged, so it is not shown."), "{one}");
    assert!(!one.contains("preview pdf"), "{one}");
    assert!(boxes(cx, &opened, "preview-pdf").is_empty(), "no column, no foot");
    ask(cx, &opened, folder.0.join("locked.pdf"));
    let two = said(cx, &opened);
    assert!(two.contains("not shown: locked.pdf is protected by a password, so it is not shown."), "{two}");
    assert!(boxes(cx, &opened, "preview-pdf").is_empty());
}

#[gpui_kit::test]
fn a_pdf_in_capitals_is_one_and_a_pdf_that_is_not_one_is_text_with_the_viewers_own_words(cx: &mut TestAppContext) {
    let folder = Folder::new("pdf-door");
    folder.write("SCAN.PDF", samples::red_left());
    folder.write("notes.pdf", "Just some words that somebody named .pdf.\nA second line.\n");
    let opened = open_pdf(cx, &folder, "SCAN.PDF", (1000.0, 800.0));
    let one = said(cx, &opened);
    assert!(one.contains(") pdf, 1 page") && !one.contains("preview note"), "{one}");
    ask(cx, &opened, folder.0.join("notes.pdf"));
    let two = said(cx, &opened);
    assert!(two.contains(") text, 2 lines"), "{two}");
    assert!(two.contains("preview note: It is not a PDF, so it is shown as text."), "{two}");
    let found = boxes(cx, &opened, "file-preview-note");
    assert!(found.contains_key("file-preview-note"), "the viewer says it in a quiet line: {found:?}");
}

#[gpui_kit::test]
fn the_keys_scroll_the_column_and_esc_puts_the_file_away(cx: &mut TestAppContext) {
    let folder = Folder::new("pdf-keys");
    report(&folder, "keys.pdf", 4);
    let opened = open_pdf(cx, &folder, "keys.pdf", (1000.0, 800.0));
    let before = at(&boxes(cx, &opened, "preview-pdf-page-"), "preview-pdf-page-0")[1];
    key(cx, &opened, "pagedown");
    let after = at(&boxes(cx, &opened, "preview-pdf-page-"), "preview-pdf-page-0")[1];
    assert!(after < before - 100.0, "a page key goes down by most of the view: {before} then {after}");
    key(cx, &opened, "down");
    let lower = at(&boxes(cx, &opened, "preview-pdf-page-"), "preview-pdf-page-0")[1];
    assert!(lower < after, "an arrow goes down by a few lines: {after} then {lower}");
    key(cx, &opened, "end");
    assert!(said(cx, &opened).contains("preview pdf at: Page 4 of 4"));
    key(cx, &opened, "home");
    assert!(said(cx, &opened).contains("preview pdf at: Page 1 of 4"));
    key(cx, &opened, "escape");
    assert!(!said(cx, &opened).contains("preview:"), "Esc puts it away");
}
