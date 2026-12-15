//! The one way money is said (`money_words`, `money_figure`): to the cent under a hundred, in whole units with a comma for the thousands from there, and less than a cent said so.

use super::{money_figure, money_words};

#[test]
fn the_figure_is_to_the_cent_under_a_hundred_and_in_whole_units_from_there() {
    // (cents, the figure). A half unit is rounded up, and the thousands are told apart with a comma.
    for (cents, said) in [
        (0, "0.00"),
        (1, "0.01"),
        (42, "0.42"),
        (1_420, "14.20"),
        (9_999, "99.99"),
        (10_000, "100"),
        (12_849, "128"),
        (12_850, "129"),
        (99_949, "999"),
        (99_950, "1,000"),
        (128_400, "1,284"),
        (123_456_700, "1,234,567"),
    ] {
        assert_eq!(money_figure(cents), said, "{cents} cents");
    }
}

#[test]
fn an_amount_of_dollars_is_said_as_the_figure_with_its_sign_or_its_code() {
    // (amount, the words with a sign, the words with a code).
    for (amount, with_sign, with_code) in [
        (0.0, "$0.00", "0.00 CAD"),
        (0.004, "<$0.01", "<0.01 CAD"),
        (0.0099, "<$0.01", "<0.01 CAD"),
        (0.01, "$0.01", "0.01 CAD"),
        (0.4, "$0.40", "0.40 CAD"),
        (14.2, "$14.20", "14.20 CAD"),
        (99.994, "$99.99", "99.99 CAD"),
        (99.996, "$100", "100 CAD"),
        (1234.567, "$1,235", "1,235 CAD"),
        (-3.0, "$0.00", "0.00 CAD"),
        (f64::NAN, "$0.00", "0.00 CAD"),
    ] {
        assert_eq!(money_words(amount, Some("$"), ""), with_sign, "{amount}");
        assert_eq!(money_words(amount, None, "CAD"), with_code, "{amount}");
    }
}
