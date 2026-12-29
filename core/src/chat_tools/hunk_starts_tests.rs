//! Where a hunk of a change begins in its file (`ToolHunk::starts`, b2200): from the place that an exact patch told (`Detail::At`), moved on by each line and each gap since, in the file as it
//! was and in the file as it is. A change that came as text has no place, and what stands after lines that were left out and not counted has none either.

use super::*;

fn same(text: &str) -> Detail {
    Detail::Same(text.into())
}
fn add(text: &str) -> Detail {
    Detail::Added(text.into())
}
fn rem(text: &str) -> Detail {
    Detail::Removed(text.into())
}

#[test]
fn a_hunk_begins_where_the_patch_put_its_first_line_and_the_next_where_the_gap_and_the_lines_between_put_it() {
    // The first hunk puts two lines in, so from there the file as it is is two lines ahead of the file as it was.
    let details = vec![
        Detail::File("a.rs".into()),
        Detail::At(10),
        same("c10"),
        same("c11"),
        add("n12"),
        add("n13"),
        same("c12"),
        same("c13"),
        Detail::Skip(16),
        same("c30"),
        same("c31"),
        rem("d32"),
        same("c33"),
    ];
    let hunks = hunks_from_details(None, &details);
    assert_eq!(hunks.iter().map(|hunk| hunk.starts).collect::<Vec<_>>(), [Some((10, 10)), Some((30, 32))]);
    assert_eq!(hunks[1].skipped_before, Some(16), "the head still says how many lines lie before the hunk");
}

#[test]
fn a_hunk_that_opens_with_a_removed_line_or_an_added_one_begins_at_that_line() {
    // Two lines taken away put the file as it is two lines behind the file as it was.
    let details = vec![Detail::File("a.rs".into()), Detail::At(4), rem("x"), rem("y"), Detail::Skip(2), add("z")];
    let hunks = hunks_from_details(None, &details);
    assert_eq!(hunks.iter().map(|hunk| hunk.starts).collect::<Vec<_>>(), [Some((4, 4)), Some((8, 6))]);
}

#[test]
fn a_change_that_came_as_text_has_no_place_and_the_names_of_files_that_follow_each_have_their_own() {
    let text = vec![Detail::File("a.rs".into()), same("a"), rem("b"), add("c")];
    assert_eq!(hunks_from_details(None, &text)[0].starts, None);
    // A file with a place, then one without: the second does not go on from the first.
    let two = vec![Detail::File("a.rs".into()), Detail::At(7), rem("b"), add("c"), Detail::File("b.rs".into()), rem("d"), add("e")];
    let hunks = hunks_from_details(None, &two);
    assert_eq!(hunks.iter().map(|hunk| hunk.starts).collect::<Vec<_>>(), [Some((7, 7)), None]);
}

#[test]
fn a_cut_counts_for_the_lines_it_stands_for_and_lines_that_are_left_out_and_not_counted_take_the_place_away() {
    // A hunk with a cut in it is not one, and the gap after it is told again from the lines that the cut stands for.
    let cut = vec![
        Detail::File("a.rs".into()),
        Detail::At(1),
        rem("a"),
        Detail::Cut { added: 3, removed: 40, files: 0 },
        add("b"),
        Detail::Skip(5),
        rem("c"),
        add("d"),
    ];
    let hunks = hunks_from_details(None, &cut);
    // After the cut: 1 + 1 + 40 lines of the old file and 1 + 3 + 1 of the new, and five more of both.
    assert_eq!(hunks.iter().map(|hunk| hunk.starts).collect::<Vec<_>>(), [Some((47, 10))]);
    // Entries that were left out without a count: no number can be said after them.
    let left = vec![Detail::File("a.rs".into()), Detail::At(1), rem("a"), add("b"), Detail::More(9), Detail::Skip(5), rem("c"), add("d")];
    assert_eq!(hunks_from_details(None, &left).iter().map(|hunk| hunk.starts).collect::<Vec<_>>(), [None]);
}

#[test]
fn a_patch_that_is_all_context_leaves_no_hunk_and_no_place_to_the_next() {
    let details = vec![Detail::File("a.rs".into()), Detail::At(3), same("a"), same("b"), Detail::Skip(4), rem("c"), add("d")];
    let hunks = hunks_from_details(None, &details);
    // The first piece has no change in it and is not a hunk; the second begins after its lines and the gap: 3 + 2 + 4.
    assert_eq!(hunks.iter().map(|hunk| hunk.starts).collect::<Vec<_>>(), [Some((9, 9))]);
}
