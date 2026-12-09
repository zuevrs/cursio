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
fn a_file_with_lf_line_ends_comes_out_with_lf_and_a_file_with_both_kinds_keeps_the_end_that_each_line_had() {
    let hunk = change("a.txt", "two", "TWO");
    assert_eq!(patch_content_with_hunk("one\nTWO\nthree\n", "a.txt", &hunk, true).unwrap(), "one\ntwo\nthree\n");
    // Mended to the new fact, over the two lines that said the opposite: the end that most lines had used to be given to every line of a file whose line ends are of both kinds, so a line
    // that the hunk never came near ("four") changed too, and git showed it as changed. Other programs mended the same fault of theirs this week (Claude Code's Edit rewrote every line end
    // of such a file). Each line goes on with its own end, and a line that is put back takes the end of the line it stands in the place of.
    assert_eq!(patch_content_with_hunk("one\r\nTWO\r\nthree\r\nfour\n", "a.txt", &hunk, true).unwrap(), "one\r\ntwo\r\nthree\r\nfour\n");
    assert_eq!(patch_content_with_hunk("one\nTWO\nthree\nfour\r\n", "a.txt", &hunk, true).unwrap(), "one\ntwo\nthree\nfour\r\n");
    assert_eq!(patch_content_with_hunk("one\nTWO\r\nthree\n", "a.txt", &hunk, true).unwrap(), "one\ntwo\r\nthree\n");
}

#[test]
fn a_hunk_that_puts_in_more_or_fewer_lines_than_it_takes_out_leaves_the_lines_that_stay_as_they_were() {
    let two_into_one = hunks_from_details(
        Some("a.txt"),
        &[Detail::Same("one".into()), Detail::Removed("two".into()), Detail::Removed("2".into()), Detail::Added("TWO".into()), Detail::Same("three".into())],
    )
    .remove(0);
    // Applied: two lines come out and one goes in, with the end of the first of them; the lines that stay keep theirs.
    assert_eq!(patch_content_with_hunk("one\r\ntwo\n2\r\nthree\n", "a.txt", &two_into_one, false).unwrap(), "one\r\nTWO\nthree\n");
    // Put back: one line comes out and two go in, both with the end of that line.
    assert_eq!(patch_content_with_hunk("one\nTWO\r\nthree\r\n", "a.txt", &two_into_one, true).unwrap(), "one\ntwo\r\n2\r\nthree\r\n");
}

#[test]
fn a_file_that_does_not_end_in_a_line_end_is_not_given_one_and_a_line_that_something_follows_is() {
    let last = hunks_from_details(Some("a.txt"), &[Detail::Same("one".into()), Detail::Removed("two".into()), Detail::Added("TWO".into())]).remove(0);
    assert_eq!(patch_content_with_hunk("one\r\nTWO", "a.txt", &last, true).unwrap(), "one\r\ntwo");
    assert_eq!(patch_content_with_hunk("one\r\ntwo\r\n", "a.txt", &last, false).unwrap(), "one\r\nTWO\r\n");
    // A line put in after the last line of such a file ends the line before it, and is the last line itself, with no end.
    let added_at_the_end = hunks_from_details(Some("a.txt"), &[Detail::Same("one".into()), Detail::Added("two".into())]).remove(0);
    assert_eq!(patch_content_with_hunk("one", "a.txt", &added_at_the_end, false).unwrap(), "one\ntwo");
    assert_eq!(patch_content_with_hunk("one\r\ntwo\r\n", "a.txt", &added_at_the_end, true).unwrap(), "one\r\n");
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

    // A file with both kinds of line end keeps each where the hunk did not come: only the line that is put back changes.
    std::fs::write(&file, "one\r\nTWO\r\nthree\nfour\r\n").unwrap();
    revert_hunk(&dir, None, &change("a.txt", "two", "TWO")).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"one\r\ntwo\r\nthree\nfour\r\n", "a file with both kinds");
    let _ = std::fs::remove_dir_all(&dir);
}
