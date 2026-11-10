//! A change that is longer than what a card keeps of it (`cap`) is cut so that both of its sides are still in what is kept, and its size is
//! still the true one (`transcript::change_cut`). The cut kept the first lines only, and a rewrite of 3,000 lines is 3,000 lines taken away and
//! then 3,000 put in: what was kept was lines taken away, a row that said `-39` and a card with none of the new lines.

use super::*;

fn lines(prefix: &str, count: usize) -> String {
    (0..count).map(|n| format!("{prefix} line {n}\n")).collect()
}

fn count_of(details: &[Detail], pick: fn(&Detail) -> bool) -> usize {
    details.iter().filter(|detail| pick(detail)).count()
}

/// How many lines were put in and taken away, as a card counts them: the lines that are there and the lines that the words of a cut say.
fn size_of(details: &[Detail]) -> (usize, usize) {
    details.iter().fold((0, 0), |(added, removed), detail| match detail {
        Detail::Added(_) => (added + 1, removed),
        Detail::Removed(_) => (added, removed + 1),
        Detail::Cut { added: more, removed: fewer, .. } => (added + more, removed + fewer),
        _ => (added, removed),
    })
}

#[test]
fn a_rewrite_of_three_thousand_lines_keeps_lines_of_both_sides() {
    let kept = cap(diff_lines(&lines("old", 3000), &lines("new", 3000)));
    let removed = count_of(&kept, |detail| matches!(detail, Detail::Removed(_)));
    let added = count_of(&kept, |detail| matches!(detail, Detail::Added(_)));
    assert!(removed > 0 && added > 0, "what is kept has the lines taken away and the lines put in: {removed} taken away, {added} put in");
    assert!(kept.len() <= MOST_DETAIL * 5 + 2, "and it is no more than a card keeps (and the words that say what is left out): {} entries", kept.len());
    assert!(matches!(kept.first(), Some(Detail::Removed(first)) if first == "old line 0"), "it begins where the change begins: {:?}", kept.first());
}

#[test]
fn a_new_file_of_three_thousand_lines_keeps_its_first_lines() {
    let kept = cap(diff_lines("", &lines("new", 3000)));
    assert!(matches!(kept.first(), Some(Detail::Added(first)) if first == "new line 0"), "{:?}", kept.first());
    assert!(count_of(&kept, |detail| matches!(detail, Detail::Added(_))) >= MOST_DETAIL * 4, "most of what a card keeps is its lines");
}

#[test]
fn a_cut_change_counts_what_it_leaves_out_of_each_side_where_it_leaves_it_so_that_its_size_is_the_true_one() {
    let kept = cap(diff_lines(&lines("old", 3000), &lines("new", 3000)));
    assert_eq!(size_of(&kept), (3000, 3000), "{kept:?}");
    // The words stand where the lines were left out: after the first lines of the side that they are of.
    let gaps: Vec<usize> = kept.iter().enumerate().filter(|(_, detail)| matches!(detail, Detail::Cut { .. })).map(|(at, _)| at).collect();
    assert_eq!(gaps.len(), 2, "one for each side: {kept:?}");
    assert!(matches!(kept[gaps[0] - 1], Detail::Removed(_)) && matches!(kept[gaps[0]], Detail::Cut { added: 0, removed, files: 0 } if removed > 2_900), "{kept:?}");
    assert!(matches!(kept[gaps[1] - 1], Detail::Added(_)) && matches!(kept[gaps[1]], Detail::Cut { removed: 0, added, files: 0 } if added > 2_900), "{kept:?}");
    // A change that fits is as it was, with no words.
    let small = diff_lines("a\nb\nc\n", "a\nX\nc\n");
    assert_eq!(cap(small.clone()), small);
    // One that is a little over is cut at its end, with the words that count the rest.
    let over = diff_lines("", &lines("new", MOST_DETAIL * 5 + 7));
    assert_eq!(size_of(&cap(over)), (MOST_DETAIL * 5 + 7, 0));
}

#[test]
fn a_patch_of_two_hundred_files_names_as_many_as_a_card_can_and_counts_the_lines_of_the_rest() {
    let mut details = Vec::new();
    for file in 0..200 {
        details.push(Detail::File(format!("src/f{file}.rs")));
        details.extend((0..30).map(|n| Detail::Removed(format!("old {n}"))));
        details.extend((0..30).map(|n| Detail::Added(format!("new {n}"))));
    }
    let kept = cap(details);
    assert_eq!(size_of(&kept), (6_000, 6_000), "the size of the patch is the true one");
    assert!(kept.len() <= MOST_DETAIL * 5 + 2 * 64, "a card names at most a bounded number of files: {} entries", kept.len());
    let names: Vec<usize> = kept.iter().filter_map(|detail| if let Detail::File(path) = detail { path.trim_start_matches("src/f").trim_end_matches(".rs").parse().ok() } else { None }).collect();
    assert_eq!(names[0], 0, "it begins with the first file");
    assert!(names.windows(2).all(|pair| pair[0] < pair[1]), "and the files are told in the order that they were changed: {names:?}");
    assert!(names.len() >= 60, "most of the names that a card can hold are there: {}", names.len());
    // Every file is named or counted: the words of the cuts say how many were left out whole.
    let left_out: usize = kept.iter().map(|detail| if let Detail::Cut { files, .. } = detail { *files } else { 0 }).sum();
    assert_eq!(names.len() + left_out, 200, "{} files named and {left_out} counted", names.len());
}

#[test]
fn a_rewrite_of_three_hundred_thousand_lines_is_cut_to_what_a_card_keeps() {
    let kept = cap(diff_lines(&lines("old", 300_000), &lines("new", 300_000)));
    assert_eq!(size_of(&kept), (300_000, 300_000));
    assert!(kept.len() <= MOST_DETAIL * 5 + 2, "{} entries", kept.len());
}

#[test]
fn a_change_of_eighty_hunks_of_one_line_keeps_a_card_and_says_what_is_left() {
    // Eighty changes with four lines that are the same between them (in all fewer lines than are compared one by one): more hunks than a card can
    // hold, each of one line taken away and one put in.
    let old: String = (0..80).map(|n| format!("keep a\nkeep b\nkeep c\nkeep d\nold {n}\n")).collect();
    let new: String = (0..80).map(|n| format!("keep a\nkeep b\nkeep c\nkeep d\nnew {n}\n")).collect();
    let kept = cap(diff_lines(&old, &new));
    assert_eq!(size_of(&kept), (80, 80));
    assert!(kept.len() <= MOST_DETAIL * 5, "{} entries", kept.len());
    assert!(matches!(kept.last(), Some(Detail::Cut { .. })), "the last words say what the rest comes to: {:?}", kept.last());
}
