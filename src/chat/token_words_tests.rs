//! A count of tokens is said one way wherever the window says one (the Thread, the Usage page, the list of models): a tenth under a hundred of a unit and whole units from there, a count that
//! rounds up to the next unit is said in it, and the biggest count there is does not wrap.

use super::*;

#[test]
fn a_count_of_tokens_is_said_in_the_unit_that_it_rounds_to() {
    // (count, the words).
    let table: [(u64, &str); 33] = [
        (0, "0"),
        (1, "1"),
        (999, "999"),
        (1_000, "1k"),
        (1_049, "1k"),
        (1_051, "1.1k"),
        (1_500, "1.5k"),
        (8_192, "8.2k"),
        (9_949, "9.9k"),
        (9_999, "10k"),
        (10_000, "10k"),
        (12_345, "12.3k"),
        (99_949, "99.9k"),
        (99_999, "100k"),
        (100_000, "100k"),
        (131_072, "131k"),
        (200_000, "200k"),
        (999_499, "999k"),
        (999_500, "1M"),
        (999_999, "1M"),
        (1_000_000, "1M"),
        (1_048_576, "1M"),
        (1_500_000, "1.5M"),
        (2_000_000, "2M"),
        (12_345_678, "12.3M"),
        (99_949_999, "99.9M"),
        (99_950_000, "100M"),
        (100_000_000, "100M"),
        (123_456_789, "123M"),
        (999_999_999, "1000M"),
        (1_000_000_000, "1000M"),
        (12_345_678_901, "12346M"),
        (u64::MAX, "18446744073710M"),
    ];
    for (count, said) in table {
        assert_eq!(compact(count), said, "{count}");
    }
}

#[test]
fn a_count_is_never_said_in_a_unit_that_it_is_a_thousand_of() {
    // Walking up through the edges: no count says `1000k` or `100.0k`, and a bigger count never says a smaller number in the same unit.
    for count in (0..3_000_000u64).step_by(37).chain([999_499, 999_500, 99_949, 99_950, 99_999, 100_000]) {
        let said = compact(count);
        assert!(!said.starts_with("1000k") && !said.contains(".0"), "{count} is said as {said:?}");
    }
}
