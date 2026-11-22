//! A file that Windows PowerShell 5.1 wrote with `>` is UTF-16 with a byte order mark. `cursio project read` shows its text, and the first line of what it shows says that the
//! file was read as UTF-16. A file with zeros in it and no mark is still no text file.

use super::*;
use crate::testkit::scratch::Scratch;

/// `text` as UTF-16 after a byte order mark: the little end first, as PowerShell writes it, or the big end first.
fn utf16(text: &str, big_end: bool) -> Vec<u8> {
    let mut bytes: Vec<u8> = if big_end { vec![0xFE, 0xFF] } else { vec![0xFF, 0xFE] };
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&if big_end { unit.to_be_bytes() } else { unit.to_le_bytes() });
    }
    bytes
}

#[test]
fn a_file_with_a_utf16_mark_is_read_as_utf16_and_its_first_line_says_so() {
    let dir = Scratch::new("project-utf16");
    dir.create();
    let text = "first line\r\nвторая строка\r\nthird \u{1F600} line\r\n";
    for (name, big_end) in [("little.txt", false), ("big.txt", true)] {
        let file = dir.join(name);
        std::fs::write(&file, utf16(text, big_end)).unwrap();
        let page = page(&file, None, None, READ_MOST).unwrap_or_else(|why| panic!("{name}: {why}"));
        assert_eq!(page.text, text, "{name}: the text, and no mark in front of it");
        assert_eq!((page.from, page.to, page.lines), (1, 3, 3), "{name}");
        assert_eq!(page_text(&page, name, READ_MOST), format!("[{name}: lines 1-3 of 3, read as UTF-16]\n{text}"), "{name}");
    }
}

#[test]
fn a_part_of_a_utf16_file_says_so_too_and_what_has_no_mark_or_no_letters_is_as_it_was() {
    let dir = Scratch::new("project-utf16-part");
    dir.create();
    let five = dir.join("five.txt");
    std::fs::write(&five, utf16("one\r\ntwo\r\nthree\r\nfour\r\nfive", false)).unwrap();
    let middle = page(&five, Some(2), Some(3), READ_MOST).unwrap();
    assert!(page_text(&middle, "five.txt", READ_MOST).starts_with("[five.txt: lines 2-3 of 5, read as UTF-16]\ntwo\r\nthree\r\n"));
    // Half a letter at the end is left off, and half of a pair of units is the mark of a letter that is not there: neither is refused, and neither panics.
    std::fs::write(dir.join("odd.txt"), [0xFF, 0xFE, b'a', 0, b'b']).unwrap();
    assert_eq!(page(&dir.join("odd.txt"), None, None, READ_MOST).unwrap().text, "a");
    std::fs::write(dir.join("half.txt"), [0xFF, 0xFE, 0x3D, 0xD8, b'x', 0]).unwrap();
    assert_eq!(page(&dir.join("half.txt"), None, None, READ_MOST).unwrap().text, "\u{FFFD}x");
    // Zeros with no mark say that it is no text, as they did; a file that is only the mark has no line.
    std::fs::write(dir.join("bare.txt"), [b'a', 0, b'b', 0]).unwrap();
    assert!(page(&dir.join("bare.txt"), None, None, READ_MOST).unwrap_err().contains("not a text file"));
    std::fs::write(dir.join("mark.txt"), [0xFF, 0xFE]).unwrap();
    assert_eq!(page(&dir.join("mark.txt"), None, None, READ_MOST).unwrap().lines, 0);
}
