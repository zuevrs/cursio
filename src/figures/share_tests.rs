//! A share of a whole is cut down and never rounded up: `100%` is only what is full, `<1%` is something that is less than a hundredth, and a whole of nothing has no share.

use super::*;

#[test]
fn a_share_is_cut_down_so_that_nothing_is_a_hundred_before_it_is_full() {
    // (used, size, share): the usual, the half way, just short of full, full and past it.
    for (used, size, said) in [
        (0, 200_000, Some(0)),
        (1, 200_000, Some(0)),
        (999, 200_000, Some(0)),
        (1_000, 200_000, Some(0)),
        (2_000, 200_000, Some(1)),
        (42_000, 200_000, Some(21)),
        (1_000, 8_192, Some(12)),
        (179_000, 200_000, Some(89)),
        (199_000, 200_000, Some(99)),
        (199_999, 200_000, Some(99)),
        (200_000, 200_000, Some(100)),
        (210_000, 200_000, Some(105)),
        (5, 10, Some(50)),
        (1, 3, Some(33)),
        (2, 3, Some(66)),
    ] {
        assert_eq!(share(used, size), said, "{used} of {size}");
    }
}

#[test]
fn a_whole_of_nothing_has_no_share_and_a_count_too_big_for_a_sum_is_a_share_far_past_full() {
    assert_eq!(share(0, 0), None);
    assert_eq!(share(5, 0), None);
    assert_eq!(share(u64::MAX, 1), Some(u64::MAX), "the most a number can say, and not one that wrapped round to nothing");
    assert_eq!(share(u64::MAX, u64::MAX), Some(100));
    assert_eq!(share(u64::MAX - 1, u64::MAX), Some(99));
    assert_eq!(share(1, u64::MAX), Some(0));
}

#[test]
fn a_share_that_is_something_and_less_than_one_in_a_hundred_is_said_so_and_a_share_of_nothing_is_nothing() {
    assert_eq!(percent_words(0, true), "<1%");
    assert_eq!(percent_words(0, false), "0%");
    for (percent, any, said) in [(1, true, "1%"), (21, true, "21%"), (99, true, "99%"), (100, true, "100%"), (105, true, "105%"), (u64::MAX, true, "18446744073709551615%")] {
        assert_eq!(percent_words(percent, any), said, "{percent}");
    }
}
