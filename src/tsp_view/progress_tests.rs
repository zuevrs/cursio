//! The number beside the bar of a progress that a program draws says the part that is done in whole per cent, and says `100%` only where the bar is full.

use super::*;

#[test]
fn a_progress_is_never_said_to_be_whole_before_its_bar_is_full() {
    // (the value that the program gave, what is said).
    let table: [(f32, &str); 12] = [
        (0.0, "0%"),
        (0.004, "0%"),
        (0.005, "1%"),
        (0.29, "29%"),
        (0.5, "50%"),
        (0.9, "90%"),
        (0.985, "99%"),
        (0.994, "99%"),
        (0.995, "99%"),
        (0.999_999, "99%"),
        (1.0, "100%"),
        (3.0, "100%"),
    ];
    for (value, said) in table {
        assert_eq!(progress_percent(value), said, "{value}");
    }
}
