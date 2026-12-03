//! What the length of a title decides in the ranking of a table (`fix178`, b596, `rank_table`: the switches of the settings page, `set sound`). A
//! row that has the word that was typed as a word of its title stands as high as another row that has it in the same place: the words that come
//! BEFORE it are what the row is about, not a cost, and the length of the whole title is no way to tell which of two rows the person meant. The
//! four tones of the notification grid are the case that showed it: `set sound` listed `Error` and `Done` above `Working` and `Needs you`
//! because their names are two letters shorter. The lists that are not a table (`rank`) keep the length, and a test says so.

use super::*;

fn cand(title: &str) -> Cand<'_> {
    Cand { title, detail: "", keywords: "" }
}

fn order(query: &str, cands: &[Cand]) -> Vec<usize> {
    rank_table(query, cands.iter().copied(), usize::MAX).best.iter().map(|found| found.at).collect()
}

#[test]
fn rows_that_have_the_word_in_the_same_place_keep_the_order_of_their_list_whatever_the_length_of_their_names() {
    // The four tones as the page lists them (Working, Needs you, Error, Done): 20, 23, 18 and 17 letters, `Disable` one more than `Enable`.
    let tones = [cand("Enable working sound"), cand("Disable needs you sound"), cand("Enable error sound"), cand("Enable done sound")];
    assert_eq!(order("sound", &tones), [0, 1, 2, 3]);
    // And the same four whichever of them are on, so that their titles say `Disable` or `Enable`.
    let other = [cand("Disable working sound"), cand("Enable needs you sound"), cand("Disable error sound"), cand("Disable done sound")];
    assert_eq!(order("sound", &other), [0, 1, 2, 3]);
}

#[test]
fn a_long_lead_in_before_the_word_is_no_reason_for_a_row_to_stand_lower() {
    let cands = [cand("Choose which of the agents of the project may play a sound"), cand("Mute sound")];
    assert_eq!(order("sound", &cands), [0, 1]);
}

#[test]
fn what_comes_after_the_word_still_counts_and_a_title_that_says_less_stands_above_one_that_says_more() {
    let cands = [cand("Sound alerts when an agent that works in the background needs you"), cand("Sound alerts")];
    assert_eq!(order("sound", &cands), [1, 0]);
}

#[test]
fn the_name_that_is_only_the_word_and_the_name_that_begins_with_it_keep_their_places_above_the_rest() {
    let cands = [cand("Enable done sound"), cand("Sound and alerts"), cand("Sound")];
    assert_eq!(order("sound", &cands), [2, 1, 0]);
}

#[test]
fn the_other_lists_keep_the_length_of_a_name_as_a_cost_where_a_shorter_title_is_the_likelier_meaning() {
    // The same four rows through `rank`, the ranking of every list that is not a table: the shorter names first, as it was. Ten letters of a
    // title cost a point, so `Error` and `Done` (18 and 17 letters, one point each) stand above `Working` and `Needs you` (20 and 23, two).
    let tones = [cand("Enable working sound"), cand("Disable needs you sound"), cand("Enable error sound"), cand("Enable done sound")];
    let found: Vec<usize> = rank("sound", tones.iter().copied(), usize::MAX).best.iter().map(|found| found.at).collect();
    assert_eq!(found, [2, 3, 0, 1]);
    // And two titles that end in the word, as `Go to a project` and `Group tabs by project`: the shorter one first.
    let projects = [cand("Group tabs by project"), cand("Go to a project")];
    let found: Vec<usize> = rank("project", projects.iter().copied(), usize::MAX).best.iter().map(|found| found.at).collect();
    assert_eq!(found, [1, 0]);
}
