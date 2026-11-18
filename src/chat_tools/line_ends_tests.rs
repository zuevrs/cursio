//! A hunk that is applied or put back in a file whose lines end in CR LF leaves every line end as it was. `str::lines` takes the CR away with the LF, and a file
//! put together again from its lines with LF alone is a file whose every line changed: a Windows editor and git (where `core.autocrlf` is on) see it so.

use super::*;

/// The hunk that turns `old` into `new` between two lines that stay, for the file `path`.
fn change(path: &str, old: &str, new: &str) -> ToolHunk {
    let lines = [Detail::Same("one".into()), Detail::Removed(old.into()), Detail::Added(new.into()), Detail::Same("three".into())];
    hunks_from_details(Some(path), &lines).remove(0)
}

#[test]
fn a_hunk_put_back_or_applied_in_a_file_with_crlf_line_ends_leaves_every_line_end_as_it_was() {
    let hunk = change("a.txt", "two", "TWO");
    assert_eq!(patch_content_with_hunk("one\r\nTWO\r\nthree\r\n", "a.txt", &hunk, true).unwrap(), "one\r\ntwo\r\nthree\r\n");
    assert_eq!(patch_content_with_hunk("one\r\ntwo\r\nthree\r\n", "a.txt", &hunk, false).unwrap(), "one\r\nTWO\r\nthree\r\n");
    // A file that does not end in a line end is not given one.
    assert_eq!(patch_content_with_hunk("one\r\nTWO\r\nthree", "a.txt", &hunk, true).unwrap(), "one\r\ntwo\r\nthree");
}

#[test]
fn a_file_with_lf_line_ends_comes_out_with_lf_and_a_file_that_most_of_whose_lines_end_so_keeps_the_end_that_most_have() {
    let hunk = change("a.txt", "two", "TWO");
    assert_eq!(patch_content_with_hunk("one\nTWO\nthree\n", "a.txt", &hunk, true).unwrap(), "one\ntwo\nthree\n");
    // One line of the other kind does not turn a file: the end that most lines have is the end of the file.
    assert_eq!(patch_content_with_hunk("one\r\nTWO\r\nthree\r\nfour\n", "a.txt", &hunk, true).unwrap(), "one\r\ntwo\r\nthree\r\nfour\r\n");
    assert_eq!(patch_content_with_hunk("one\nTWO\nthree\nfour\r\n", "a.txt", &hunk, true).unwrap(), "one\ntwo\nthree\nfour\n");
}

#[test]
fn a_file_on_disk_with_crlf_line_ends_has_them_still_where_a_hunk_or_a_whole_turn_is_put_back() {
    let dir = crate::testkit::scratch::fresh("line-ends-crlf");
    let file = dir.join("a.txt");

    std::fs::write(&file, "one\r\nTWO\r\nthree\r\n").unwrap();
    revert_hunk(&dir, None, &change("a.txt", "two", "TWO")).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"one\r\ntwo\r\nthree\r\n", "one hunk");

    std::fs::write(&file, "one\r\nTWO\r\nthree\r\nfour\r\nFIVE\r\nsix\r\n").unwrap();
    let second = hunks_from_details(Some("a.txt"), &[Detail::Same("four".into()), Detail::Removed("five".into()), Detail::Added("FIVE".into()), Detail::Same("six".into())]).remove(0);
    let turn = vec![(None, change("a.txt", "two", "TWO")), (None, second)];
    revert_turn_hunks(&dir, &turn).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix\r\n", "the whole turn");
    let _ = std::fs::remove_dir_all(&dir);
}
