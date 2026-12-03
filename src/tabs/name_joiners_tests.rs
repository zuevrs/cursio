//! What a name of a tab keeps of the joiners that were typed in it: the one between two letters or two emoji stays (a family is one picture, a Persian word has its half-space), and the one that joins
//! nothing is no part of the name, as the other marks that are not for the eye are not (`graphemes::without_unseen_keeping_joiners`).

use super::*;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
/// A Persian verb with the half-space between its prefix and its stem.
const PERSIAN: &str = "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}";

#[test]
fn a_name_keeps_the_family_and_the_half_space_that_were_typed_in_it() {
    let typed = format!("fix {FAMILY} login");
    assert_eq!(clean_name(&typed).as_deref(), Some(typed.as_str()));
    assert_eq!(clean_name(PERSIAN).as_deref(), Some(PERSIAN));
    assert_eq!(clean_name(&format!("  {FAMILY}\t")).as_deref(), Some(FAMILY), "the blanks round it go and it stays whole");
    // A title that a program sets is tidied by the same rule.
    assert_eq!(clean_title(&format!("{FAMILY} {PERSIAN}")).as_deref(), Some(format!("{FAMILY} {PERSIAN}").as_str()));
}

#[test]
fn a_joiner_that_joins_nothing_is_no_part_of_the_name_and_leaves_one_blank_where_it_stood_between_two() {
    assert_eq!(clean_name("one \u{200d} two").as_deref(), Some("one two"));
    assert_eq!(clean_name("one\u{200d} two").as_deref(), Some("one two"));
    assert_eq!(clean_name("\u{200d}one").as_deref(), Some("one"));
    assert_eq!(clean_name("1\u{200d}2").as_deref(), Some("12"));
    assert_eq!(clean_name("\u{200d}"), None);
    assert_eq!(clean_name(" \u{200c}\u{200d} "), None);
    // The marks that turn a line round are still no part of a name, in a family or out of one.
    assert_eq!(clean_name(&format!("\u{202e}{FAMILY}\u{200f}")).as_deref(), Some(FAMILY));
}

#[test]
fn a_family_at_the_cut_of_a_name_is_kept_whole_or_left_out() {
    let a = "a".repeat(MAX_NAME - 3);
    assert_eq!(clean_name(&format!("{a}{FAMILY}")).as_deref(), Some(format!("{a}\u{2026}").as_str()), "seven of its chars do not fit in the two that are left");
    let a = "a".repeat(MAX_NAME - 8);
    assert_eq!(clean_name(&format!("{a}{FAMILY}")).as_deref(), Some(format!("{a}{FAMILY}").as_str()), "and when it fits, it is whole");
}
