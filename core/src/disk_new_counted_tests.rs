//! The lines of a file that git does not know yet are counted over the whole of it. The panel counted the first 256 KiB and told that as the lines of the file, so a new file of sixty thousand lines was `+25,000`
//! on its row, with nothing to say that it was a part. A file that is too long to be counted over has no number, and not a wrong one (`new_file_lines`, `counts_within`).

use super::*;

/// A text of `lines` lines of about eleven bytes each, with an end of line after the last.
fn text_of(lines: usize) -> String {
    (0..lines).map(|number| format!("line {number}\n")).collect()
}

fn new(path: &str) -> Change {
    Change { path: path.to_string(), mark: Mark::Untracked, from: None }
}

#[test]
fn a_new_file_that_is_longer_than_the_first_part_is_counted_to_its_last_line() {
    let dir = crate::atomic_file::kit::folder("disk-new-counted-long");
    let text = text_of(60_000);
    assert!(text.len() as u64 > 256 * 1024, "longer than what was read before");
    std::fs::write(dir.join("big.txt"), &text).unwrap();
    assert_eq!(new_file_lines(&dir, "big.txt", NEW_COUNTED), Some((60_000, text.len() as u64)));
    assert_eq!(counts(&dir, &[new("big.txt")])["big.txt"].added, 60_000, "the panel says the lines of the whole file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_last_line_of_a_file_with_no_end_of_line_is_counted_and_an_empty_file_has_none() {
    let dir = crate::atomic_file::kit::folder("disk-new-counted-ends");
    for (text, lines) in [("", 0), ("\n", 1), ("a", 1), ("a\n", 1), ("a\nb", 2), ("a\r\nb\r\n", 2), ("\n\n", 2)] {
        std::fs::write(dir.join("f.txt"), text).unwrap();
        assert_eq!(new_file_lines(&dir, "f.txt", 100).map(|(lines, _)| lines), Some(lines), "{text:?}");
        assert_eq!(new_file(&dir, "f.txt", 100).map(|(_, lines)| lines), Some(lines), "the count that `new_file` gives of the same text, {text:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_too_long_or_is_not_text_or_is_not_there_has_no_number() {
    let dir = crate::atomic_file::kit::folder("disk-new-counted-none");
    std::fs::write(dir.join("long.txt"), text_of(100)).unwrap();
    assert_eq!(new_file_lines(&dir, "long.txt", 100), None, "longer than may be counted");
    std::fs::write(dir.join("data.bin"), [b'a', 0, b'\n']).unwrap();
    assert_eq!(new_file_lines(&dir, "data.bin", 100), None, "a zero byte among the first 8000 makes a file not text");
    let mut late = vec![b'a'; 9000];
    late[8500] = 0;
    std::fs::write(dir.join("late.txt"), &late).unwrap();
    assert_eq!(new_file_lines(&dir, "late.txt", 10_000), Some((1, 9000)), "a zero byte after them does not, as `new_file` has it");
    assert_eq!(new_file_lines(&dir, "missing.txt", 100), None);
    assert_eq!(new_file_lines(&dir, "../outside.txt", 100), None, "a path out of the project is not read");
    assert!(!counts(&dir, &[new("data.bin"), new("missing.txt")]).contains_key("data.bin"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_files_that_are_new_are_read_up_to_a_bound_together_and_a_file_past_what_is_left_costs_none_of_it() {
    let dir = crate::atomic_file::kit::folder("disk-new-counted-bound");
    let hundred = "x\n".repeat(50);
    for name in ["a.txt", "b.txt", "d.txt"] {
        std::fs::write(dir.join(name), &hundred).unwrap();
    }
    std::fs::write(dir.join("c.txt"), "x\n".repeat(150)).unwrap();
    std::fs::write(dir.join("e.txt"), "y\n").unwrap();
    // 250 bytes: a and b are counted (100 each, so 50 are left); c (300) and d (100) are longer than what is left, have no number and cost none of it; e (2) is counted.
    let changes: Vec<Change> = ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"].into_iter().map(new).collect();
    let counted = counts_within(&dir, &changes, 250);
    let mut found: Vec<(&str, usize)> = counted.iter().map(|(path, count)| (path.as_str(), count.added)).collect();
    found.sort();
    assert_eq!(found, [("a.txt", 50), ("b.txt", 50), ("e.txt", 1)], "{counted:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
