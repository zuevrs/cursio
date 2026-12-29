//! A file that Windows PowerShell 5.1 wrote with `>` or `Out-File` is UTF-16 with a byte order mark: the text search reads it as the file viewer does
//! (`project::utf16_of`) and tells its lines with the numbers the viewer counts. A file with zeros and no mark is still no text.

use super::*;
use crate::testkit::scratch;
use std::fs;
use std::path::PathBuf;

fn project(files: &[(&str, &[u8])]) -> PathBuf {
    let root = scratch::fresh("text-find-utf16");
    for (name, bytes) in files {
        fs::write(root.join(name), bytes).unwrap();
    }
    root
}

fn never() -> bool {
    false
}

fn line(number: usize, text: &str) -> Line {
    Line { number, text: text.to_string() }
}

/// `text` as UTF-16 after a byte order mark: the little end first, as PowerShell writes it, or the big end first.
fn utf16(text: &str, big_end: bool) -> Vec<u8> {
    let mut bytes: Vec<u8> = if big_end { vec![0xFE, 0xFF] } else { vec![0xFF, 0xFE] };
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&if big_end { unit.to_be_bytes() } else { unit.to_le_bytes() });
    }
    bytes
}

#[test]
fn a_utf16_file_with_a_mark_is_found_by_a_word_with_its_line_number_and_text_in_either_byte_order() {
    let text = "PS C:\\work> build\r\nwarning: the Needle is not used\r\nlast line \u{1F600}\r\n";
    for big_end in [false, true] {
        let root = project(&[("build.log", &utf16(text, big_end))]);
        let found = find(&root, "needle", &never);
        assert_eq!(found.files.len(), 1, "big end {big_end}: {found:?}");
        assert_eq!(found.files[0].path, "build.log");
        assert_eq!(found.files[0].lines, vec![line(2, "warning: the Needle is not used")], "big end {big_end}: no mark, no carriage return");
        assert_eq!((found.files[0].more, found.files[0].more_at.len()), (0, 0));
    }
}

#[test]
fn a_utf16_file_in_other_letters_is_found_the_way_a_utf8_file_is() {
    let text = "первая строка\r\nВторая Строка с \u{e9}\r\nthird\r\n";
    for big_end in [false, true] {
        let root = project(&[("note.txt", &utf16(text, big_end)), ("same.txt", text.as_bytes())]);
        let found = find(&root, "вторая строка", &never);
        let told: Vec<(&str, &[Line])> = found.files.iter().map(|file| (file.path.as_str(), file.lines.as_slice())).collect();
        let want = [line(2, "Вторая Строка с \u{e9}")];
        assert_eq!(told, [("note.txt", &want[..]), ("same.txt", &want[..])], "big end {big_end}: the viewer's text and the UTF-8 file say the same");
    }
}

#[test]
fn the_lines_of_a_utf16_file_past_the_fifth_are_counted_and_walked_like_any_other() {
    let text: String = (1..=8).map(|n| format!("row {n} says needle\r\n")).collect();
    let root = project(&[("many.txt", &utf16(&text, false))]);
    let file = &find(&root, "needle", &never).files[0];
    assert_eq!(file.lines.len(), MOST_LINES);
    assert_eq!((file.more, file.more_at.as_slice()), (3, &[6, 7, 8][..]));
}

#[test]
fn zeros_with_no_mark_are_still_no_text_and_the_mark_alone_is_what_makes_the_difference() {
    let text = "the needle is here\r\n";
    let marked = utf16(text, false);
    // The last file is cut in the middle of a letter, as a file that is still being written may be: the half letter is left off, the words before it are found.
    let root = project(&[("marked.txt", &marked), ("bare.txt", &marked[2..]), ("zeros.bin", &[0; 64]), ("odd.txt", &marked[..marked.len() - 1])]);
    let paths: Vec<String> = find(&root, "needle", &never).files.into_iter().map(|file| file.path).collect();
    assert_eq!(paths, ["marked.txt", "odd.txt"], "the same units with no mark are a file with zeros, and no text");
}

#[test]
fn the_bound_of_a_file_counts_the_bytes_of_a_utf16_file_and_not_its_letters() {
    // Two bytes for each letter: a file at the bound is read, and one that is a letter over it is not, though its text is half as long as the bound.
    let at_bound = |extra: usize| {
        let mut bytes = utf16("needle\r\n", false);
        let spaces = usize::try_from(MOST_FILE_BYTES).unwrap() + extra - bytes.len();
        bytes.extend(std::iter::repeat_n([b' ', 0], spaces / 2).flatten());
        bytes
    };
    let (kept, over) = (at_bound(0), at_bound(2));
    assert_eq!((kept.len() as u64, over.len() as u64), (MOST_FILE_BYTES, MOST_FILE_BYTES + 2));
    let root = project(&[("kept.txt", &kept), ("over.txt", &over)]);
    let found = find(&root, "needle", &never);
    let paths: Vec<&str> = found.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["kept.txt"], "{found:?}");
}
