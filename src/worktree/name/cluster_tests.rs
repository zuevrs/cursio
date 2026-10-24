//! A task's name is cut at a length (`MOST_NAME`) in three places, and a name is made of the letters and digits of any script: a letter and the
//! vowel sign after it are one cluster of the name, and a cut by letters leaves the first and drops the second. The cut is where a whole cluster ends.

use super::*;

/// A letter and the vowel sign after it, Devanagari `ki` (`U+0915 U+093F`): both are letters of a name, and the two are one cluster.
const KI: &str = "\u{915}\u{93f}";

#[test]
fn the_first_word_of_a_prompt_that_is_too_long_for_a_name_is_cut_where_a_whole_cluster_ends() {
    assert!(KI.chars().all(char::is_alphanumeric), "{KI:?} is a word of a name");
    // One letter, then pairs: the cut at `MOST_NAME` letters falls between the two of a pair.
    let word = format!("x{}", KI.repeat(MOST_NAME));
    assert_eq!(name_from_prompt(&word), Some(format!("x{}", KI.repeat((MOST_NAME - 1) / 2))));
}

#[test]
fn the_name_that_is_taken_is_cut_to_leave_room_for_its_number_where_a_whole_cluster_ends() {
    // The room for the base is `MOST_NAME` less `-2`: the pair that begins at the last letter of the room does not go in half.
    let taken = format!("{}{KI}x", "x".repeat(MOST_NAME - 3));
    assert_eq!(taken.chars().count(), MOST_NAME);
    assert_eq!(unique_name(&taken, |name| name == taken), format!("{}-2", "x".repeat(MOST_NAME - 3)));
}

#[test]
fn the_name_that_is_always_taken_is_cut_for_the_number_of_the_process_where_a_whole_cluster_ends() {
    // Ten thousand are taken: the base is cut to `MOST_NAME - 12` letters, and a pair that is torn by that is left out whole.
    let always = format!("{}{KI}x", "x".repeat(MOST_NAME - 13));
    assert_eq!(unique_name(&always, |_| true), format!("{}-{}", "x".repeat(MOST_NAME - 13), std::process::id()));
}
