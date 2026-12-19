//! A file that Windows PowerShell 5.1 wrote with `>` or `Out-File` is UTF-16 with a byte order mark. The viewer reads it as text, as the text search does
//! (`project::utf16_of`), so that the line the search says is the line that is shown: for the zeros of its letters it was the card of a file that is not text.

use super::*;
use crate::testkit::scratch;
use crate::text_find;
use std::fs;

/// `text` as UTF-16 after a byte order mark: the little end first, as PowerShell writes it, or the big end first.
fn utf16(text: &str, big_end: bool) -> Vec<u8> {
    let mut bytes: Vec<u8> = if big_end { vec![0xFE, 0xFF] } else { vec![0xFF, 0xFE] };
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&if big_end { unit.to_be_bytes() } else { unit.to_le_bytes() });
    }
    bytes
}

/// What the viewer makes of all of a file that is `bytes`.
fn seen(bytes: &[u8]) -> Glance {
    glance_of_bytes(bytes.len() as u64, bytes, GLANCE_LINES)
}

#[test]
fn a_file_in_utf16_with_a_mark_is_text_in_either_byte_order_and_the_mark_is_not_in_it() {
    let text = "PS C:\\work> build\r\nwarning: the Needle is not used\r\nпоследняя строка \u{1F600}\r\n";
    for big_end in [false, true] {
        let bytes = utf16(text, big_end);
        let glance = seen(&bytes);
        assert_eq!(glance.text.as_deref(), Some(text), "big end {big_end}");
        assert_eq!((glance.size, glance.lines, glance.cut), (bytes.len() as u64, 3, false), "big end {big_end}");
    }
}

#[test]
fn a_file_in_utf16_that_goes_on_is_shown_to_the_end_of_a_line_and_not_to_the_middle_of_a_letter() {
    let text: String = (1..=6).map(|number| format!("row {number}\r\n")).collect();
    let bytes = utf16(&text, false);
    // What was read ends in the middle of the sixth row, and in the middle of the second letter of it: 2 bytes of the mark, 14 of each row, then 3.
    let glance = glance_of_bytes(bytes.len() as u64, &bytes[..2 + 5 * 14 + 3], GLANCE_LINES);
    let five: String = (1..=5).map(|number| format!("row {number}\r\n")).collect();
    assert_eq!((glance.text.as_deref(), glance.lines, glance.cut), (Some(five.as_str()), 5, true));
}

#[test]
fn the_same_units_with_no_mark_are_a_file_with_zeros_and_no_text_and_a_mark_alone_is_an_empty_text() {
    let bytes = utf16("the needle is here\r\n", false);
    assert!(seen(&bytes).text.is_some());
    assert_eq!(seen(&bytes[2..]).text, None, "the mark is what makes the difference");
    assert_eq!(seen(&[0; 64]).text, None);
    assert_eq!(seen(&bytes[..2]).text.as_deref(), Some(""));
}

/// The line that the search says is the row that is shown, in a file of every writing that a Windows tool leaves: line ends of both kinds in one file, letters of two, three
/// and four bytes before the words, the mark of UTF-8 in front, and UTF-16 in both byte orders.
#[test]
fn the_line_that_the_search_counts_is_the_row_that_the_viewer_reads_however_the_file_is_written() {
    let body = "первая строка\r\nвторая\nthird \u{4e2d}\u{6587}\r\n\r\nfourth \u{1F600} says the Needle\nfifth\r\n";
    let mut marked = vec![0xEF, 0xBB, 0xBF];
    marked.extend_from_slice(body.as_bytes());
    let files = [("plain.txt", body.as_bytes().to_vec()), ("marked.txt", marked), ("little.log", utf16(body, false)), ("big.log", utf16(body, true))];
    let root = scratch::fresh("disk-utf16-lines");
    for (name, bytes) in &files {
        fs::write(root.join(name), bytes).unwrap();
    }
    let found = text_find::find(&root, "needle", &|| false);
    assert_eq!(found.files.len(), files.len(), "{found:?}");
    for file in &found.files {
        let [hit] = file.lines.as_slice() else { panic!("{}: one line says it: {found:?}", file.path) };
        let glance = glance(&root, &file.path, GLANCE_BYTES, GLANCE_LINES).unwrap();
        let Some(text) = glance.text else { panic!("{} is the card of a file that is not text, and the search found its line {}", file.path, hit.number) };
        let row = text.lines().nth(hit.number - 1).unwrap_or("");
        assert!(row.contains("Needle"), "{}: the search says line {}, and the viewer has {row:?} there", file.path, hit.number);
        assert_eq!((hit.number, glance.lines), (5, 6), "{}", file.path);
    }
}
