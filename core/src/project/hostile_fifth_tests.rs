//! Cells of the hostile-agent audit that no pass drove: the tools of a project that an agent asks the window for (`cursio project ls`, `find` and `read`: `files_of`, `entries_in`, `search` and
//! `page`), when the project is a flood and when what is read ends where it should not.
//!
//! The first is a project of more files than a person has, a file of more lines and a line longer than the page. The second is a file that ends in the middle of a letter (of UTF-8, or of UTF-16 in either order), a file that
//! has nothing in it, a project that has no file, and a folder that is not there.

use super::*;
use crate::testkit::mutate::within;

fn paths(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("src/dir{}/part{}/file{n}.rs", n % 500, n % 37)).collect()
}

/// Three hundred thousand files are listed by folder and searched in the time of their number (a search that finds all of them, one that finds none, a name of a million bytes), two thousand files
/// of a disk are listed, a file of a million lines is paged from its first lines and from its last, a file of one line that is as long as a file may be is paged at the size of the page, and a file of four
/// million empty lines has the lines that it has.
#[test]
fn a_flood_of_files_and_lines_is_listed_searched_and_paged_in_the_time_of_its_size() {
    let files = paths(300_000);
    let root = within("the root of 300,000 files", 8, || entries_in(&files, ""));
    assert_eq!(root.len(), 1, "everything is under `src`");
    let folders = within("a folder of 300,000 files", 8, || entries_in(&files, "src"));
    assert_eq!(folders.len(), 500);
    let all = within("a search that finds all of 300,000 files", 8, || search(&files, ""));
    assert_eq!(all.len(), 300_000);
    assert!(within("a search that finds none", 8, || search(&files, "no-such-name")).is_empty());
    let long = "x".repeat(1 << 20);
    assert!(within("a search for a name of a million bytes", 8, || search(&files, &long)).is_empty());
    let found = within("a search for one file", 8, || search(&files, "file299999.rs"));
    let wanted = format!("src/dir{}/part{}/file299999.rs", 299_999 % 500, 299_999 % 37);
    assert_eq!(found, [&wanted], "the one file with that name");

    let dir = crate::testkit::scratch::fresh("project-flood");
    for folder in 0..40 {
        let place = dir.join(format!("d{folder}"));
        std::fs::create_dir_all(&place).unwrap();
        for file in 0..50 {
            std::fs::write(place.join(format!("f{file}.txt")), "x\n").unwrap();
        }
    }
    let listed = within("2,000 files of a disk", 8, || files_of(&dir));
    assert_eq!(listed.len(), 2000);

    let lines = dir.join("lines.txt");
    std::fs::write(&lines, "x\n".repeat(1_000_000)).unwrap();
    let head = within("the first lines of a file of a million", 8, || page(&lines, Some(1), Some(50), 4096)).unwrap();
    assert_eq!((head.lines, head.from, head.to, head.cut), (1_000_000, 1, 50, false));
    let foot = within("the last lines of a file of a million", 8, || page(&lines, Some(999_990), None, 4096)).unwrap();
    assert_eq!((foot.from, foot.to, foot.cut), (999_990, 1_000_000, false));

    let one = dir.join("one-line.txt");
    std::fs::write(&one, "y".repeat(15 << 20)).unwrap();
    let wide = within("a line of 15 MiB", 8, || page(&one, None, None, 4096)).unwrap();
    assert!(wide.cut && wide.text.len() <= 4096 && wide.lines == 1, "{} bytes, {} lines, cut {}", wide.text.len(), wide.lines, wide.cut);

    let empty_lines = dir.join("empty-lines.txt");
    std::fs::write(&empty_lines, "\n".repeat(4_000_000)).unwrap();
    let many = within("four million empty lines", 8, || page(&empty_lines, Some(3_999_999), None, 4096)).unwrap();
    assert_eq!((many.lines, many.from, many.to), (4_000_000, 3_999_999, 4_000_000));
}

/// A file that ends at any byte of a text that has letters of several bytes, a letter with its accent, a family and both ends of a line (in UTF-8, and in UTF-16 with either end first) is paged as far as it
/// goes, whatever room the page has: no panic, a text that is whole letters, no more than the room, and the lines that are there. A file with nothing in it, one that is only the mark of UTF-16, and a
/// project that has no file or whose folder is not there have nothing, and say so.
#[test]
fn a_file_that_ends_at_any_byte_is_paged_as_far_as_it_goes_and_a_place_with_nothing_in_it_has_nothing() {
    let dir = crate::testkit::scratch::fresh("project-ends");
    let text = "one e\u{301} \u{e9}\r\ntwo \u{1F468}\u{200d}\u{1F469}\nthree";
    let mut utf16_le = vec![0xFF, 0xFE];
    utf16_le.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    let mut utf16_be = vec![0xFE, 0xFF];
    utf16_be.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
    let file = dir.join("cut.txt");
    for (what, bytes) in [("UTF-8", text.as_bytes().to_vec()), ("UTF-16, little end first", utf16_le), ("UTF-16, big end first", utf16_be)] {
        for cut in 0..=bytes.len() {
            std::fs::write(&file, &bytes[..cut]).unwrap();
            for most in [1, 7, 4096] {
                match page(&file, None, None, most) {
                    Ok(got) => {
                        assert!(got.text.len() <= most, "{what} cut at {cut}, room {most}: {} bytes", got.text.len());
                        assert!(got.from >= 1 && got.to <= got.lines && got.from <= got.to + 1, "{what} cut at {cut}: lines {}..{} of {}", got.from, got.to, got.lines);
                        assert!(!got.text.is_empty() || got.lines == 0 || got.cut, "{what} cut at {cut}, room {most}: a page with lines in the file and nothing in it that is not cut");
                    }
                    Err(said) => assert!(!said.is_empty(), "{what} cut at {cut}: a refusal says why"),
                }
            }
        }
    }

    std::fs::write(&file, b"").unwrap();
    let nothing = page(&file, None, None, 4096).unwrap();
    assert_eq!((nothing.lines, nothing.from, nothing.to, nothing.text.as_str()), (0, 1, 0, ""), "a file with nothing in it");
    std::fs::write(&file, [0xFF, 0xFE]).unwrap();
    let mark = page(&file, None, None, 4096).unwrap();
    assert!(mark.lines == 0 && mark.utf16, "a file that is only the mark of UTF-16: {mark:?}");

    // A first letter that is longer than the room by itself (a letter and its accent, with room for one byte) gives its first character, so that the page of a line that has something in it is not
    // empty; one whose first character is longer than the room gives none, and the page says that it was cut.
    std::fs::write(&file, "e\u{301}x\n").unwrap();
    let accent = page(&file, None, None, 1).unwrap();
    assert_eq!((accent.text.as_str(), accent.cut), ("e", true), "{accent:?}");
    std::fs::write(&file, "\u{1F468}x\n").unwrap();
    let wide = page(&file, None, None, 3).unwrap();
    assert_eq!((wide.text.as_str(), wide.cut), ("", true), "{wide:?}");

    let bare = crate::testkit::scratch::fresh("project-bare");
    assert!(files_of(&bare).is_empty(), "a project with no file lists none");
    assert!(files_of(&bare.join("not-there")).is_empty(), "a folder that is not there lists none");
    assert!(entries_in(&[], "").is_empty() && entries_in(&[], "src").is_empty());
    assert!(search(&[], "x").is_empty() && search(&[], "").is_empty());
    assert!(page(&bare.join("not-there.txt"), None, None, 4096).is_err());
}
