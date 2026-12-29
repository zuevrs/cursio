//! The exact patch of a change (AIR `_meta.jetbrains.air.diffPatch`, b2200): the card says where in its file a change is, from the `@@` headers of one Git patch.
//!
//! The diff block of an agent that has not been asked for patches holds the snippet that it changed, which has no place in the file, so the first line of a change
//! was never told. A block with a patch tells it: `Detail::At` is the line of the first line that the card keeps, and the `Skip` between hunks keeps the count from there.
//! What is read is checked as hard as it was sent: a patch that does not hold together is none, and the block is read from its text fields as it always was.

use super::*;
use crate::acp::transcript::{ask_details_of, details_of};

const HEAD: &str = "diff --git a/work/src/app.rs b/work/src/app.rs\n--- a/work/src/app.rs\n+++ b/work/src/app.rs\n";

/// A diff block as a bridge sends it to a client that took `diffPatch`: the text fields are placeholders and the patch is the change.
fn block(patch: &str) -> Value {
    json!({"type": "diff", "path": "/work/src/app.rs", "oldText": null, "newText": "",
        "_meta": {"jetbrains": {"air": {"version": 1, "diffPatch": {"version": 1, "format": "git_patch", "text": patch}}}}})
}

fn read(patch: &str) -> Vec<Detail> {
    details_of(&[block(patch)], false)
}

fn file() -> Detail {
    Detail::File("/work/src/app.rs".into())
}
fn same(text: &str) -> Detail {
    Detail::Same(text.into())
}
fn gone(text: &str) -> Detail {
    Detail::Removed(text.into())
}
fn new(text: &str) -> Detail {
    Detail::Added(text.into())
}

#[test]
fn a_patch_tells_the_line_that_the_card_begins_at_and_keeps_two_lines_around_a_change_where_git_keeps_three() {
    let patch = format!("{HEAD}@@ -40,7 +40,8 @@ fn main() {{\n a40\n a41\n a42\n-old43\n+new43\n+extra43\n a44\n a45\n a46\n");
    // Git's first line of context (40) is not kept, so the card begins at 41, and its last (46) is not kept either.
    assert_eq!(
        read(&patch),
        vec![file(), Detail::At(41), same("a41"), same("a42"), gone("old43"), new("new43"), new("extra43"), same("a44"), same("a45")]
    );
}

#[test]
fn the_lines_that_a_patch_leaves_between_two_hunks_are_a_skip_and_the_numbers_go_on_from_it() {
    // The second hunk is 16 lines on in the old file, and one line later in the new one for the line that the first put in.
    let patch = format!(
        "{HEAD}@@ -10,4 +10,5 @@\n c10\n c11\n+n12\n c12\n c13\n@@ -30,5 +31,4 @@\n c30\n c31\n-d32\n c33\n c34\n"
    );
    assert_eq!(
        read(&patch),
        vec![
            file(),
            Detail::At(10),
            same("c10"),
            same("c11"),
            new("n12"),
            same("c12"),
            same("c13"),
            Detail::Skip(16),
            same("c30"),
            same("c31"),
            gone("d32"),
            same("c33"),
            same("c34")
        ]
    );
}

#[test]
fn two_changes_that_git_keeps_in_one_hunk_are_two_to_the_card_as_a_text_diff_makes_them() {
    // Changes at 20 and 26 with five lines between: Git has one hunk of 13 lines; the card keeps two lines on each side of a change and counts the one that is left.
    let patch = format!(
        "{HEAD}@@ -17,13 +17,13 @@\n l17\n l18\n l19\n-old20\n+new20\n l21\n l22\n l23\n l24\n l25\n-old26\n+new26\n l27\n l28\n l29\n"
    );
    assert_eq!(
        read(&patch),
        vec![
            file(),
            Detail::At(18),
            same("l18"),
            same("l19"),
            gone("old20"),
            new("new20"),
            same("l21"),
            same("l22"),
            Detail::Skip(1),
            same("l24"),
            same("l25"),
            gone("old26"),
            new("new26"),
            same("l27"),
            same("l28")
        ]
    );
}

#[test]
fn a_file_that_was_made_and_a_file_that_was_taken_away_are_numbered_from_the_first_line() {
    let made = "diff --git a/work/NOTES.md b/work/NOTES.md\nnew file mode 100644\n--- /dev/null\n+++ b/work/NOTES.md\n@@ -0,0 +1,3 @@\n+# Notes\n+\n+- the words\n";
    assert_eq!(read(made), vec![file(), Detail::At(1), new("# Notes"), new(""), new("- the words")]);
    let taken = "diff --git a/work/old.txt b/work/old.txt\ndeleted file mode 100644\n--- a/work/old.txt\n+++ /dev/null\n@@ -1,2 +0,0 @@\n-one\n-two\n";
    assert_eq!(read(taken), vec![file(), Detail::At(1), gone("one"), gone("two")]);
    // A line that is put in at the head of the file names line 0, which is no line: the card still begins at 1.
    let head = format!("{HEAD}@@ -0,0 +1,2 @@\n+first\n+second\n");
    assert_eq!(read(&head), vec![file(), Detail::At(1), new("first"), new("second")]);
    // A hunk that puts lines in with none taken away names the line before them, and the numbers are the lines after it.
    let after = format!("{HEAD}@@ -4,0 +5,2 @@\n+five\n+six\n");
    assert_eq!(read(&after), vec![file(), Detail::At(5), new("five"), new("six")]);
}

#[test]
fn the_marker_for_a_file_with_no_last_line_break_is_no_line_and_a_carriage_return_is_not_a_line_either() {
    let patch = format!("{HEAD}@@ -1,2 +1,2 @@\n keep\n-last\n\\ No newline at end of file\n+last!\n\\ No newline at end of file\n");
    assert_eq!(read(&patch), vec![file(), Detail::At(1), same("keep"), gone("last"), new("last!")]);
    // Codex keeps the bytes of a file that has CRLF lines: the patch has them too, and the lines read as they do in a text diff.
    let crlf = format!("{HEAD}@@ -1,2 +1,2 @@\n keep\n-last\n+last!\n").replace('\n', "\r\n");
    assert_eq!(read(&crlf), vec![file(), Detail::At(1), same("keep"), gone("last"), new("last!")]);
}

#[test]
fn a_line_taken_out_or_put_in_that_looks_like_a_header_is_a_line_of_the_hunk() {
    // `-- old` taken away is written `--- old`, `++ new` put in is `+++ new`, and a context line that begins with the signs of a hunk header is still context.
    let patch = format!("{HEAD}@@ -1,3 +1,3 @@\n --- not a header\n--- old\n+++ new\n @@ -9 +9 @@\n");
    assert_eq!(
        read(&patch),
        vec![file(), Detail::At(1), same("--- not a header"), gone("-- old"), new("++ new"), same("@@ -9 +9 @@")]
    );
}

#[test]
fn the_text_after_the_second_pair_of_signs_of_a_hunk_header_is_the_name_of_the_place_and_is_not_read() {
    let patch = format!("{HEAD}@@ -3,1 +3,1 @@ fn old_name(a: &str) -> usize {{\n-x\n+y\n");
    assert_eq!(read(&patch), vec![file(), Detail::At(3), gone("x"), new("y")]);
}

#[test]
fn a_patch_that_does_not_hold_together_is_none_and_its_placeholders_are_not_drawn_as_an_empty_file() {
    let bad = [
        ("no hunk", HEAD.to_string()),
        ("empty", String::new()),
        ("fewer lines than the header counts", format!("{HEAD}@@ -1,3 +1,3 @@\n a\n-b\n+c\n")),
        ("more lines than the header counts", format!("{HEAD}@@ -1,1 +1,1 @@\n-a\n+b\n+c\n")),
        ("a line that is none of the four", format!("{HEAD}@@ -1,1 +1,1 @@\n?a\n+b\n")),
        ("a header that is no numbers", format!("{HEAD}@@ -x +y @@\n-a\n+b\n")),
        ("a first hunk that moved", format!("{HEAD}@@ -3,1 +5,1 @@\n-a\n+b\n")),
        ("a second hunk that overlaps the first", format!("{HEAD}@@ -1,3 +1,3 @@\n a\n-b\n+c\n d\n@@ -2,1 +2,1 @@\n-x\n+y\n")),
        ("a second hunk that is not where the first one's change puts it", format!("{HEAD}@@ -1,1 +1,2 @@\n-a\n+b\n+c\n@@ -9,1 +9,1 @@\n-x\n+y\n")),
        ("a second file", format!("{HEAD}@@ -1,1 +1,1 @@\n-a\n+b\n{HEAD}@@ -1,1 +1,1 @@\n-a\n+b\n")),
        ("words after the last hunk", format!("{HEAD}@@ -1,1 +1,1 @@\n-a\n+b\nsome words\n")),
        ("counts that cannot be", format!("{HEAD}@@ -1,99999999999999999999999 +1,1 @@\n-a\n+b\n")),
        ("counts that are the most there is", format!("{HEAD}@@ -1,{max} +1,{max} @@\n-a\n+b\n", max = usize::MAX)),
        ("nothing changes", format!("{HEAD}@@ -1,2 +1,2 @@\n a\n b\n")),
    ];
    for (why, patch) in bad {
        // Its text fields are what a bridge puts in to satisfy the schema: they say nothing, and what is shown is the name of the file with no line.
        assert_eq!(read(&patch), vec![file()], "{why}");
    }
}

#[test]
fn a_patch_of_another_version_or_format_is_not_read_and_the_text_fields_of_the_block_are_read_as_they_were() {
    let said = |air: Value| json!({"type": "diff", "path": "/work/src/app.rs", "oldText": "a\nb\n", "newText": "a\nB\n", "_meta": {"jetbrains": {"air": air}}});
    let patch = format!("{HEAD}@@ -1,2 +1,2 @@\n a\n-b\n+c\n");
    let unread = [
        json!({"version": 1, "diffPatch": {"version": 2, "format": "git_patch", "text": patch}}),
        json!({"version": 1, "diffPatch": {"version": 1, "format": "unified", "text": patch}}),
        json!({"version": 2, "diffPatch": {"version": 1, "format": "git_patch", "text": patch}}),
        json!({"version": 1, "diffPatch": {"version": 1, "format": "git_patch", "text": 7}}),
        json!({"version": 1, "diffPatch": {"version": 1, "format": "git_patch"}}),
        json!({"version": 1, "diffPatch": "git_patch"}),
        json!({"diffPatch": {"version": 1, "format": "git_patch", "text": patch}}),
    ];
    for air in unread {
        let details = details_of(&[said(air.clone())], false);
        assert_eq!(details, vec![file(), same("a"), gone("b"), new("B")], "{air}: the text of the block, which has no place in its file");
    }
    // And a patch that is well made wins over text fields that say something else.
    let mut both = block(&patch);
    both["oldText"] = json!("q\n");
    both["newText"] = json!("r\n");
    assert_eq!(details_of(&[both], false), vec![file(), Detail::At(1), same("a"), gone("b"), new("c")]);
}

#[test]
fn a_block_that_comes_as_text_has_no_place_and_is_what_it_was() {
    let text = json!({"type": "diff", "path": "/work/src/app.rs", "oldText": "a\nb\n", "newText": "a\nB\n"});
    assert_eq!(details_of(std::slice::from_ref(&text), false), vec![file(), same("a"), gone("b"), new("B")]);
    // A diff that is shown elsewhere is left out as it was.
    assert_eq!(details_of(&[block(&format!("{HEAD}@@ -1 +1 @@\n-a\n+b\n"))], true), Vec::<Detail>::new());
}

#[test]
fn the_request_for_permission_reads_a_patch_for_its_lines_and_shows_them_with_no_numbers() {
    // Two hunks, so that the `Skip` between them is told as it is for text; where the change is in its file is for the Thread's card, and the permission has no numbers.
    let patch = format!("{HEAD}@@ -7,3 +7,3 @@\n a\n-b\n+c\n d\n@@ -20,2 +20,2 @@\n-x\n+y\n z\n");
    let (details, pictures) = ask_details_of(&[block(&patch)]);
    assert_eq!(details, vec![file(), same("a"), gone("b"), new("c"), same("d"), Detail::Skip(10), gone("x"), new("y"), same("z")]);
    assert!(pictures.is_empty());
}

#[test]
fn a_patch_that_is_made_wrong_in_every_small_way_is_none_or_a_change_and_never_a_panic() {
    let good = format!("{HEAD}@@ -5,5 +5,6 @@\n a\n b\n-c\n+C\n+D\n d\n e\n@@ -40,2 +41,2 @@\n x\n-y\n+z\n");
    let lines: Vec<&str> = good.split_inclusive('\n').collect();
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move |most: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % most.max(1) as u64) as usize
    };
    let junk = ["", " ", "+", "-", "\\", "@@", "@@ -1 +1 @@\n", "\u{1f600}", "@@ -0,0 +0,0 @@\n", "diff --git\n", "\r\n"];
    for round in 0..600 {
        let mut made: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        for _ in 0..1 + next(3) {
            let at = next(made.len());
            match next(5) {
                0 => {
                    made.remove(at);
                }
                1 => made.insert(at, made[at].clone()),
                2 => made.insert(at, junk[next(junk.len())].to_string()),
                3 => {
                    let cut = made[at].char_indices().map(|(i, _)| i).nth(next(4)).unwrap_or(0);
                    made[at].truncate(cut);
                }
                _ => {
                    let with = next(made.len());
                    made.swap(at, with);
                }
            }
        }
        let details = read(&made.concat());
        assert_eq!(details[0], file(), "round {round}");
        // A change that reads has its place first and then only lines, counts and gaps: nothing that a card would draw as an empty file.
        if details.len() > 1 {
            assert!(matches!(details[1], Detail::At(_)), "round {round}: {details:?}");
            assert!(details[2..].iter().all(|d| matches!(d, Detail::Same(_) | Detail::Added(_) | Detail::Removed(_) | Detail::Skip(_))), "round {round}: {details:?}");
            assert!(details[2..].iter().any(|d| matches!(d, Detail::Added(_) | Detail::Removed(_))), "round {round}: {details:?}");
        }
    }
}
