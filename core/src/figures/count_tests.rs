//! A count with its noun in English (`counted_en`): the one form is for a count of exactly one, and the thousands are told apart.

use super::counted_en;

#[test]
fn only_a_count_of_one_takes_the_one_form() {
    // None, one, and the counts where a rule for plurals goes wrong: two, five, eleven and twenty-one.
    for (count, said) in [(0, "0 files"), (1, "1 file"), (2, "2 files"), (5, "5 files"), (11, "11 files"), (21, "21 files")] {
        assert_eq!(counted_en(count, "file", "files"), said, "{count}");
    }
}

#[test]
fn the_thousands_of_a_count_are_told_apart_in_english_only() {
    assert_eq!(counted_en(999, "match", "matches"), "999 matches");
    assert_eq!(counted_en(1_000, "match", "matches"), "1,000 matches");
    assert_eq!(counted_en(1_234_567, "match", "matches"), "1,234,567 matches");
}

#[test]
fn a_count_of_any_whole_type_is_read_and_what_is_below_zero_is_none() {
    assert_eq!(counted_en(1u64, "file", "files"), "1 file");
    assert_eq!(counted_en(7u32, "file", "files"), "7 files");
    assert_eq!(counted_en(-3i64, "file", "files"), "0 files");
}
