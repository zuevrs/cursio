//! A CSV or a TSV that a Windows tool wrote in UTF-16 (Excel's "Unicode Text", `Export-Csv -Encoding Unicode`, a `>` of Windows PowerShell 5.1) is the same table as the one in UTF-8:
//! its letters have zeros, which are no sign that it is not text when the byte order mark of UTF-16 is in front of it, and it is read as the text search reads it (`project::utf16_of`).

use super::*;
use crate::testkit::scratch;

/// `text` as UTF-16 after a byte order mark: the little end first, as Windows writes it, or the big end first.
fn utf16(text: &str, big_end: bool) -> Vec<u8> {
    let mut bytes: Vec<u8> = if big_end { vec![0xFE, 0xFF] } else { vec![0xFF, 0xFE] };
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&if big_end { unit.to_be_bytes() } else { unit.to_le_bytes() });
    }
    bytes
}

#[test]
fn a_table_in_utf16_is_the_table_that_its_text_is_in_utf8_in_either_byte_order() {
    let text = "имя,число\r\nяблоко,3\r\nгруша \u{1F600},12\r\n";
    let want = table_of_bytes(text.as_bytes(), text.len() as u64, Delimiter::Comma);
    assert_eq!((want.head.as_ref().map(Vec::len), want.rows.len()), (Some(2), 2), "the table that the text is");
    for big_end in [false, true] {
        let bytes = utf16(text, big_end);
        let found = table_of_bytes(&bytes, bytes.len() as u64, Delimiter::Comma);
        assert_eq!(found, want, "big end {big_end}");
        assert!(found.whole, "all of the file was read: its bytes are twice the letters, and that is no head");
    }
}

#[test]
fn the_head_of_a_table_in_utf16_lets_go_of_the_row_it_ends_in_and_is_not_whole() {
    let bytes = utf16("a,b\n1,2\n3,4\n5,6\n", false);
    // What was read ends in the middle of the last row, and in the middle of a letter of it.
    let found = table_of_bytes(&bytes[..bytes.len() - 5], bytes.len() as u64, Delimiter::Comma);
    assert!(!found.whole);
    let rows: Vec<Vec<&str>> = found.rows.iter().map(|row| row.iter().map(String::as_str).collect()).collect();
    assert_eq!(rows, vec![vec!["1", "2"], vec!["3", "4"]]);
}

#[test]
fn a_file_of_a_table_name_that_begins_with_the_mark_of_utf16_is_read_and_one_with_zeros_and_no_mark_is_not() {
    let dir = scratch::fresh("table-utf16");
    let bytes = utf16("x\ty\r\n1\t2\r\n", false);
    std::fs::write(dir.join("marked.tsv"), &bytes).unwrap();
    std::fs::write(dir.join("zeros.tsv"), &bytes[2..]).unwrap();
    let (size, head) = read_head(&dir, "marked.tsv", READ_MOST).unwrap();
    assert_eq!((size, head.as_deref()), (bytes.len() as u64, Some(&bytes[..])), "the bytes are kept as they are: they are read as the text is read");
    let table = table_of_bytes(head.as_deref().unwrap(), size, Delimiter::Tab);
    assert_eq!((table.cell(0, 0), table.cell(0, 1), table.whole), ("1", "2", true));
    assert_eq!(read_head(&dir, "zeros.tsv", READ_MOST).unwrap().1, None, "the mark is what makes the difference");
}
