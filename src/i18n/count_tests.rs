//! The number of a counted noun that the caller does not name: it is written as every count of the window is, with its thousands told apart (`diff::thousands`), so that a
//! place that said `{n}` and nothing more does not write `1234` where the Changes view writes `1,234`. The count also picks the form, and a number that the caller names is
//! written as the caller says it.

use super::*;

/// The forms of a stand-in row: a bracket and the English text, so that no letter of another alphabet is in the code.
const FORMS: &str = "{n} line\t[one] {n} line\t[few] {n} line\t[many] {n} line\n";

const WRITTEN: [&str; 3] = ["{n} line", "{n} lines", "{n} lines"];

#[test]
fn in_english_a_count_has_its_commas_from_a_thousand_up_and_not_before() {
    for (count, said) in [
        (0, "0 lines"),
        (1, "1 line"),
        (2, "2 lines"),
        (21, "21 lines"),
        (999, "999 lines"),
        (1_000, "1,000 lines"),
        (1_001, "1,001 lines"),
        (12_345, "12,345 lines"),
        (1_000_000, "1,000,000 lines"),
        (u64::from(u32::MAX), "4,294,967,295 lines"),
    ] {
        assert_eq!(counted_in(None, Lang::En, count, WRITTEN, &[]), said, "{count}");
    }
}

#[test]
fn in_russian_the_groups_are_set_apart_by_a_no_break_space_and_the_form_follows_the_whole_number() {
    let table = Table::of(FORMS);
    for (count, said) in [
        (1, "[one] 1 line"),
        (21, "[one] 21 line"),
        (999, "[many] 999 line"),
        (1_000, "[many] 1\u{a0}000 line"),
        // The form is of the last digits of the whole number, with its groups left out of it: 1 001 ends in one, 1 002 in two, 1 011 in eleven.
        (1_001, "[one] 1\u{a0}001 line"),
        (1_002, "[few] 1\u{a0}002 line"),
        (1_011, "[many] 1\u{a0}011 line"),
        (22_004, "[few] 22\u{a0}004 line"),
        (1_000_000, "[many] 1\u{a0}000\u{a0}000 line"),
    ] {
        assert_eq!(counted_in(Some(&table), Lang::Ru, count, WRITTEN, &[]), said, "{count}");
    }
}

#[test]
fn a_number_that_the_caller_names_is_written_as_the_caller_says_it_and_the_count_only_picks_the_form() {
    let cut: &dyn Display = &"3,000+";
    assert_eq!(counted_in(None, Lang::En, 3_000, WRITTEN, &[("n", cut)]), "3,000+ lines");
    let table = Table::of(FORMS);
    assert_eq!(counted_in(Some(&table), Lang::Ru, 3_001, WRITTEN, &[("n", cut)]), "[one] 3,000+ line", "the form is of 3 001, the words are the caller's");
}
