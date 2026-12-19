//! The line that the search of the text found is the row that the viewer picks, however the file is written (`disk::glance_of_bytes`): line ends of both kinds in one file, the mark of UTF-8,
//! letters of two, three and four bytes before the words, and UTF-16 as Windows PowerShell 5.1 writes it. And what the viewer opens is the file that was asked for last: a request that is not
//! over when the next is made does not come into the file of the next, nor does its line. The window is asked as the palette asks it when a row of the found lines is chosen; the files are
//! those of a folder made for the test.

use super::at_revision_tests::{Opened, described, open, said, with};
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;

/// The row of the file that the viewer has at `line` (from 1).
fn row_at(cx: &mut TestAppContext, opened: &Opened, line: usize) -> Option<String> {
    opened.2.read_with(cx, |ws, _| match ws.files.card.preview.as_ref().map(Preview::file) {
        Some(Shown::Text { rows, .. }) => rows.get(line - 1).map(|row| row.text.to_string()),
        _ => None,
    })
}

#[gpui_kit::test]
fn the_line_that_the_search_found_is_the_row_that_the_viewer_picks_however_the_file_is_written(cx: &mut TestAppContext) {
    let scratch = Scratch::new("found-line-decode");
    let root = scratch.create().to_path_buf();
    let body = "первая строка\r\nвторая\nthird \u{4e2d}\u{6587}\r\n\r\nfourth \u{1F600} says the Needle\nfifth\r\n";
    let utf16 = |big_end: bool| -> Vec<u8> {
        let mut bytes: Vec<u8> = if big_end { vec![0xFE, 0xFF] } else { vec![0xFF, 0xFE] };
        for unit in body.encode_utf16() {
            bytes.extend_from_slice(&if big_end { unit.to_be_bytes() } else { unit.to_le_bytes() });
        }
        bytes
    };
    let mut marked = vec![0xEF, 0xBB, 0xBF];
    marked.extend_from_slice(body.as_bytes());
    for (name, bytes) in [("plain.txt", body.as_bytes().to_vec()), ("marked.txt", marked), ("little.log", utf16(false)), ("big.log", utf16(true))] {
        std::fs::write(root.join(name), bytes).unwrap();
    }
    let found = crate::text_find::find(&root, "needle", &|| false);
    assert_eq!(found.files.len(), 4, "{found:?}");
    let opened = open(cx, &root, &[]);
    for file in &found.files {
        let line = file.lines[0].number;
        let path = root.join(&file.path);
        with(cx, &opened, |ws, window, cx| ws.preview_open_found_line(&path, line, window, cx));
        let text = described(cx, &opened);
        assert!(text.contains("text, 6 lines"), "{}: the file is text, whatever it is written in: {text}", file.path);
        assert!(text.contains(&format!("preview picked: L{line}\n")), "{}: the line that the search found is the one that is picked: {text}", file.path);
        let row = row_at(cx, &opened, line);
        assert!(row.as_ref().is_some_and(|row| row.contains("Needle")), "{}: the row that is picked has the words: {row:?}", file.path);
    }
}

#[gpui_kit::test]
fn a_request_that_is_not_over_when_the_next_is_made_does_not_come_into_the_file_of_the_next(cx: &mut TestAppContext) {
    let scratch = Scratch::new("found-line-latest");
    let root = scratch.create().to_path_buf();
    let rows = |name: &str, count: usize| -> String { (1..=count).map(|number| format!("{name} row {number}\n")).collect() };
    let (a, b) = (root.join("a.txt"), root.join("b.txt"));
    std::fs::write(&a, rows("alpha", 30)).unwrap();
    std::fs::write(&b, rows("beta", 10)).unwrap();
    let opened = open(cx, &root, &[]);

    // The second is asked for before the first has been read: what the first reads is not the second's file, and its line is not picked in it.
    with(cx, &opened, |ws, window, cx| {
        ws.preview_open_found_line(&a, 25, window, cx);
        ws.preview_open_found_line(&b, 3, window, cx);
    });
    let text = described(cx, &opened);
    assert!(text.contains("preview: b.txt") && text.contains("text, 10 lines"), "{text}");
    assert!(text.contains("preview picked: L3\n") && !text.contains("L25"), "{text}");
    assert!(said(cx, &opened).starts_with("beta row 1\n"), "{}", said(cx, &opened));

    // The same file asked for twice, and written between the two: the second is what is in it now, and the line is the second's.
    with(cx, &opened, |ws, window, cx| {
        ws.preview_open_found_line(&a, 25, window, cx);
        std::fs::write(&a, rows("new", 5)).unwrap();
        ws.preview_open_found_line(&a, 2, window, cx);
    });
    let text = described(cx, &opened);
    assert!(text.contains("preview: a.txt") && text.contains("text, 5 lines"), "{text}");
    assert!(text.contains("preview picked: L2\n") && !text.contains("L25"), "{text}");
    assert!(said(cx, &opened).starts_with("new row 1\n"), "{}", said(cx, &opened));
}
