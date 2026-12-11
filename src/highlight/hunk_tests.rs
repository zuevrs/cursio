//! A removed line whose own text begins with `-- ` reads `--- note` in a diff, and an added one that begins with `++ ` reads `+++ note`. Inside a hunk each is a change, and only outside one is such a line the
//! name of a file; a count that is wrong must cost no more than the old reading did.

use super::tests::{golden, show};
use super::*;

#[test]
fn a_line_that_the_count_of_a_hunk_still_owes_is_a_change_though_it_looks_like_the_name_of_a_file() {
    golden(Lang::Diff, &[
        ("@@ -1,2 +1,1 @@\n--- a comment\n keep\n", "@@ -1,2 +1,1 @@/Tag --- a comment/Removed"),
        ("@@ -0,0 +1,2 @@\n+++ not a header\n+x\n", "@@ -0,0 +1,2 @@/Tag +++ not a header/Added +x/Added"),
        // The count is used up with the last line, so the names of the next file are names again.
        ("@@ -1 +1 @@\n--- a comment\n+++ new\n--- a/y\n+++ b/y\n", "@@ -1 +1 @@/Tag --- a comment/Removed +++ new/Added --- a/y/Attribute +++ b/y/Attribute"),
        // A whole change of two files, as git prints it.
        (
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@ fn x\n--- note\n+++ note\ndiff --git a/y b/y\n--- a/y\n+++ b/y\n@@ -1 +1 @@\n-x\n+y\n",
            "diff --git a/x b/x/Comment --- a/x/Attribute +++ b/x/Attribute @@ -1,2 +1,2 @@/Tag --- note/Removed +++ note/Added diff --git a/y b/y/Comment --- a/y/Attribute +++ b/y/Attribute @@ -1 +1 @@/Tag -x/Removed +y/Added",
        ),
        // Outside a hunk the names are names, as before the counts were read.
        ("--- a\n+++ b\n+++x\n---y", "--- a/Attribute +++ b/Attribute +++x/Added ---y/Removed"),
    ]);
}

#[test]
fn a_count_that_is_wrong_costs_no_more_than_reading_each_line_alone() {
    golden(Lang::Diff, &[
        // The head says nine lines and the hunk has two: the head of the next file ends it.
        (
            "@@ -1,9 +1,9 @@\n-a\n+b\ndiff --git a/y b/y\n--- a/y\n+++ b/y\n",
            "@@ -1,9 +1,9 @@/Tag -a/Removed +b/Added diff --git a/y b/y/Comment --- a/y/Attribute +++ b/y/Attribute",
        ),
        // The head says one line a side and the hunk has more: what is past the count is read alone.
        ("@@ -1 +1 @@\n-a\n+b\n-c\n--- d\n", "@@ -1 +1 @@/Tag -a/Removed +b/Added -c/Removed --- d/Attribute"),
        // A context line with no space before it (a diff that was written by hand) is no line of the hunk: it ends the count.
        ("@@ -1,3 +1,3 @@\n-a\nplain words\n--- d\n", "@@ -1,3 +1,3 @@/Tag -a/Removed --- d/Attribute"),
    ]);
}

#[test]
fn the_note_about_a_missing_newline_is_part_of_the_hunk_and_none_of_its_lines() {
    golden(Lang::Diff, &[(
        "@@ -1 +1 @@\n--- a\n\\ No newline at end of file\n+++ b\n\\ No newline at end of file\n",
        "@@ -1 +1 @@/Tag --- a/Removed \\ No newline at end of file/Comment +++ b/Added \\ No newline at end of file/Comment",
    )]);
}

#[test]
fn a_hunk_is_owed_its_lines_and_a_blank_one_is_a_line_that_both_sides_have() {
    let mut reader = DiffReader::default();
    assert_eq!(reader.read("@@ -2,2 +2,2 @@ fn x"), DiffLine::Hunk);
    for (line, want, open) in [
        ("--- note", DiffLine::Removed, true),
        ("+++ note", DiffLine::Added, true),
        ("\\ No newline at end of file", DiffLine::Note, true),
        (" tail", DiffLine::Context, false),
        ("--- a/y", DiffLine::Names, false),
    ] {
        assert_eq!((reader.read(line), reader.open()), (want, open), "{line:?}");
    }
    let mut blank = DiffReader::default();
    blank.read("@@ -1,2 +1,2 @@");
    assert_eq!((blank.read(""), blank.read("-x"), blank.read("+y")), (DiffLine::Context, DiffLine::Removed, DiffLine::Added), "a line that a tool trimmed to nothing");
    assert!(!blank.open());
}

#[test]
fn the_head_of_a_merge_and_a_head_that_cannot_be_read_hold_no_hunk() {
    for head in ["@@@ -1,2 -1,2 +1,3 @@@", "@@ -1,99999999999 +1 @@", "@@ -0,0 +0,0 @@", "@@ - + @@", "@@ -1,2 +1,2", "@@", "@@ -a +b @@"] {
        let mut reader = DiffReader::default();
        assert_eq!(reader.read(head), DiffLine::Hunk, "{head:?}");
        assert!(!reader.open(), "{head:?}");
        assert_eq!(reader.read("--- x"), DiffLine::Names, "{head:?} holds no line, so what follows is read alone");
    }
}

#[test]
fn a_diff_that_comes_in_pieces_is_coloured_as_one_that_came_whole() {
    let text = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n--- a comment\n+++ b comment\n--- a/y\n+++ b/y\n@@ -1 +1 @@\n-x\n+y\n";
    let mut growing = Growing::new(Lang::Diff);
    for end in (0..text.len()).step_by(7).chain([text.len()]) {
        growing.update(&text[..end]);
    }
    let read: Vec<String> = (0..growing.len())
        .filter_map(|row| growing.line(row))
        .flat_map(|(line, spans)| spans.iter().filter(|span| span.kind != Kind::Plain).map(move |span| format!("{}/{:?}", &line[span.range.clone()], span.kind)))
        .collect();
    assert_eq!(read.join(" "), show(Lang::Diff, text));
    assert!(read.iter().any(|word| word == "--- a comment/Removed") && read.iter().any(|word| word == "--- a/y/Attribute"), "{read:?}");
}
