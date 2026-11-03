//! The one ranking for a query that is a word (`fix178`, b692 and b596): a row that has the word, in its title or in its own words, stands
//! above a title that only spells the word across several of its words; and the words that come before the one that was typed do not
//! count against a row.

use super::*;

fn cand<'a>(title: &'a str, keywords: &'a str) -> Cand<'a> {
    Cand { title, detail: "", keywords }
}

fn order(query: &str, cands: &[Cand], reach: Reach) -> Vec<usize> {
    rank_reaching(query, cands.iter().copied(), usize::MAX, reach).best.iter().map(|found| found.at).collect()
}

#[test]
fn a_row_that_has_the_word_in_its_own_words_is_above_a_title_that_spells_it_across_two_words() {
    // `changes` is `Change` and the `s` of `style`: letters of two words, as good as a title can be without having the word.
    let cands = [cand("Change interface style...", "interface ui theme look appearance"), cand("Show what changed", "changes changed diff git review")];
    assert_eq!(order("changes", &cands, Reach::Any), [1, 0]);
    // A list of what is meant (the open tabs) keeps both: the spread title is lowered, not dropped.
    assert_eq!(order("changes", &cands, Reach::Meant), [1, 0]);
}

#[test]
fn a_row_that_has_the_word_in_its_title_is_above_the_spread_one_too() {
    // The word in a title scored a point or two under the spread one (`Review changes`, 256 against 258) before the rule.
    let cands = [cand("Change interface style...", ""), cand("Review changes", ""), cand("Changes", "")];
    assert_eq!(order("changes", &cands, Reach::Any), [2, 1, 0]);
}

#[test]
fn the_word_of_a_title_is_still_above_the_word_of_the_keywords() {
    let cands = [cand("Show what changed", "changes changed"), cand("Review changes", ""), cand("Change interface style...", "")];
    assert_eq!(order("changes", &cands, Reach::Any), [1, 0, 2]);
}

#[test]
fn the_words_of_the_second_line_are_the_row_s_own_words_as_well() {
    let cands = [cand("Change interface style...", ""), Cand { title: "Show what changed", detail: "the changes since the last commit", keywords: "" }];
    assert_eq!(order("changes", &cands, Reach::Any), [1, 0]);
}

#[test]
fn where_no_row_has_the_word_the_letters_of_several_words_still_stand_first() {
    // `gst` is the first letters of `Git Status`: nobody has it as a word, so nothing is lowered and the initials win as they did.
    let cands = [cand("Stage everything", "status files git"), cand("Git Status", "")];
    assert_eq!(order("gst", &cands, Reach::Any), [1]);
    // The same two titles with no row that has the word keep the order that the length of a title gives.
    let two = [cand("Git status", ""), cand("Git stash", "")];
    assert_eq!(order("gst", &two, Reach::Any), [1, 0]);
    // With a row that has `gst` as a word of its own words they are both below it, and in the order they had between them.
    let three = [cand("Git status", ""), cand("Git stash", ""), cand("Gist", "gst")];
    assert_eq!(order("gst", &three, Reach::Any), [2, 1, 0]);
}

#[test]
fn one_or_two_letters_are_the_first_letters_of_words_and_stay_so() {
    // `nt` is `New tab`, whatever rows have a word that begins with it.
    let cands = [cand("Sync the clock", "ntp time server"), cand("New tab", "")];
    assert_eq!(order("nt", &cands, Reach::Any), [1, 0]);
}

#[test]
fn a_query_is_a_word_when_it_is_one_word_of_three_letters_or_more() {
    assert!(Wanted::new("changes").is_a_word());
    assert!(Wanted::new("  Changes ").is_a_word());
    assert!(Wanted::new("\u{43a}\u{43b}\u{43e}\u{434}").is_a_word());
    assert!(!Wanted::new("ch").is_a_word());
    assert!(!Wanted::new("change style").is_a_word());
    assert!(!Wanted::new("n t").is_a_word());
    assert!(!Wanted::new("").is_a_word());
}
