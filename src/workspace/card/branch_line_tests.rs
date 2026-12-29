//! The one line under the Branch view in the panel's Branch scope (b123, the second point): how many files changed since the base, and how
//! many lines that came to. The panel's own list of the files is not drawn under the view any more; this is what stands there.

use super::*;

#[test]
fn the_line_says_how_many_files_changed_since_the_base_and_how_many_lines_that_came_to() {
    assert_eq!(changed_line(0, false, "main", Some((0, 0))), "0 files changed since main \u{b7} +0 \u{2212}0");
    assert_eq!(changed_line(1, false, "main", Some((3, 0))), "1 file changed since main \u{b7} +3 \u{2212}0");
    assert_eq!(changed_line(3, false, "main", Some((186, 24))), "3 files changed since main \u{b7} +186 \u{2212}24");
    // The thousands are told apart, as the window tells every count.
    assert_eq!(changed_line(3001, false, "main", Some((12_345, 1_007))), "3,001 files changed since main \u{b7} +12,345 \u{2212}1,007");
    // The base is the one that the files were read against, whatever it is called.
    assert_eq!(changed_line(2, false, "origin/release", Some((5, 4))), "2 files changed since origin/release \u{b7} +5 \u{2212}4");
}

#[test]
fn a_list_that_was_cut_says_so_with_a_plus_and_where_the_numbers_are_not_known_the_pair_is_left_out() {
    // The list ends at 3,000 files and there were more: `3,000+`, which is a number that is at least what it says.
    assert_eq!(changed_line(3000, true, "main", Some((9, 9))), "3,000+ files changed since main \u{b7} +9 \u{2212}9");
    // A cut list of one file (a cap that a test or a small machine has) is still files, with the plus.
    assert_eq!(changed_line(1, true, "main", None), "1+ files changed since main");
    // Where the lines were not counted, or not all of them, the words are the same and there is no pair.
    assert_eq!(changed_line(3, false, "main", None), "3 files changed since main");
    assert_eq!(changed_line(1, false, "main", None), "1 file changed since main");
}

fn changes_of(files: usize, more: usize, counts: Option<(usize, usize)>) -> gitops::BranchChanges {
    let files: Vec<Value> = (0..files).map(|ix| json!({ "path": format!("src/f{ix}.rs") })).collect();
    let mut value = json!({ "base": "main", "merge_base": "abc1234", "files": files });
    if more > 0 {
        value["more"] = json!(more);
    }
    if let Some((added, removed)) = counts {
        value["counts"] = json!({ "added": added, "removed": removed });
    }
    serde_json::from_value(value).unwrap()
}

#[test]
fn the_line_is_read_from_what_the_branch_changed_as_the_server_said_it() {
    assert_eq!(changed_line_of(&changes_of(3, 0, Some((186, 24)))), "3 files changed since main \u{b7} +186 \u{2212}24");
    // An older server says no lines.
    assert_eq!(changed_line_of(&changes_of(3, 0, None)), "3 files changed since main");
    // A list that was cut (3,000 are listed, and 17 more were left out) says `3,000+`.
    assert_eq!(changed_line_of(&changes_of(3000, 17, Some((9_000, 1)))), "3,000+ files changed since main \u{b7} +9,000 \u{2212}1");
}

/// What a count of this view says, said once for a list that was cut and once for a list that was not (b182). The first one's plus is
/// `diff::at_least`'s (`3,000+`), the second has its thousands told apart as every count of the view has, and what either says here is what
/// it said before the plus was taken from the helper: the same words, byte for byte.
#[test]
fn a_count_that_was_cut_says_at_least_and_a_whole_one_has_its_thousands_told_apart() {
    assert_eq!(changed_line(1234, false, "main", None), "1,234 files changed since main");
    assert_eq!(changed_line(1234, true, "main", None), "1,234+ files changed since main");
    assert_eq!(changed_line(20_000, true, "main", None), "20,000+ files changed since main");
    // The commits of the log that are not among the rows. A log stops at its limit (500), so a whole count is below a thousand in the
    // window's own life; the words are the same for a number that a server of another build says, and the plus is the helper's.
    let earlier = |count: usize, capped: bool| earlier_said(&graph_from(&[], count, capped));
    assert_eq!(earlier(0, false), None);
    assert_eq!(earlier(3, false).as_deref(), Some("+3 earlier"));
    assert_eq!(earlier(500, true).as_deref(), Some("+500+ earlier"));
    assert_eq!(earlier(1_200, false).as_deref(), Some("+1,200 earlier"));
    assert_eq!(earlier(1_200, true).as_deref(), Some("+1,200+ earlier"));
}

/// The plus of a count that was cut is written by `diff::at_least` and by nothing else. The Changes panel, the Board and the staged count
/// took it from there in b52; the Branch view kept two forms of its own from its first day, `thousands(files)` and a `+` after it for the
/// line under the view, and the same for the commits that the rows leave out, until b182. A line of the view that writes `"+"` after a
/// number brings the second spelling back, and the two stop being one way of saying `3,000+`.
#[test]
fn the_plus_of_a_count_that_was_cut_is_written_by_the_one_helper_and_not_again_by_the_branch_view() {
    let mut strays = Vec::new();
    for (file, code) in [("branch_view.rs", crate::testkit::tree::read("src/workspace/card/branch_view.rs")), ("branch_block.rs", crate::testkit::tree::read("src/workspace/card/branch_block.rs"))] {
        for (at, line) in code.lines().enumerate() {
            let said = line.trim_start();
            // A comment may name the plus; only code writes it. A prefix that opens a sentence (`+500 earlier`) is no plus of a cut count.
            if !said.starts_with("//") && (said.contains("\"+\"") || said.contains("}+\"")) {
                strays.push(format!("{file}:{}", at + 1));
            }
        }
    }
    assert!(strays.is_empty(), "these lines write the plus of a cut count themselves, `diff::at_least` is the one place that does: {strays:?}");
}
