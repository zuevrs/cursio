//! What the chip of a Thread says of its context, at the edges of the number: a window with room in it is never `100%`, a count that is something is never `0%`, and a count that is
//! past the window says how far.

use super::*;

fn usage(used: u64, size: u64, cost: Option<f64>) -> Usage {
    Usage { used, size, cost: cost.map(|amount| Cost { amount, currency: "USD".into() }) }
}

#[test]
fn the_share_of_the_context_is_cut_down_so_that_only_a_full_window_is_a_hundred() {
    // (used, size, what the chip says, what the ring's chip says): the ring's chip is none for a window that was named and never counted.
    let table = [
        (0, 200_000, Some("0% of 200k"), None),
        (1, 200_000, Some("<1% of 200k"), Some("<1% of 200k")),
        (999, 200_000, Some("<1% of 200k"), Some("<1% of 200k")),
        (2_000, 200_000, Some("1% of 200k"), Some("1% of 200k")),
        (42_000, 200_000, Some("21% of 200k"), Some("21% of 200k")),
        (100_000, 200_000, Some("50% of 200k"), Some("50% of 200k")),
        (199_000, 200_000, Some("99% of 200k"), Some("99% of 200k")),
        (199_999, 200_000, Some("99% of 200k"), Some("99% of 200k")),
        (200_000, 200_000, Some("100% of 200k"), Some("100% of 200k")),
        (210_000, 200_000, Some("105% of 200k"), Some("105% of 200k")),
        (5, 0, None, None),
    ];
    for (used, size, chip, ring) in table {
        let said = usage(used, size, None);
        assert_eq!(said.context_words().as_deref(), chip, "{used} of {size}: the chip");
        assert_eq!(said.ring_words().as_deref(), ring, "{used} of {size}: the ring");
    }
}

#[test]
fn a_cost_goes_after_the_share_and_a_share_of_nothing_counted_is_not_said_for_the_ring() {
    assert_eq!(usage(1, 200_000, Some(0.31)).words().as_deref(), Some("<1% of 200k \u{b7} $0.31"));
    assert_eq!(usage(0, 200_000, Some(0.31)).ring_words().as_deref(), Some("$0.31"), "a window that was never counted has its cost and no share");
    assert_eq!(usage(0, 200_000, None).ring_words(), None);
}

#[test]
fn a_count_that_is_past_every_window_says_how_far_and_never_wraps_round() {
    let wild = usage(u64::MAX, 8_192, None);
    assert!(wild.percent().is_some_and(|percent| percent > 1_000_000), "{:?}", wild.percent());
    assert!(wild.context_words().is_some_and(|words| words.ends_with("% of 8.2k")), "{:?}", wild.context_words());
    assert_eq!(usage(u64::MAX, 1, None).percent(), Some(u64::MAX), "the most a number can say");
    assert_eq!(usage(1, u64::MAX, None).percent(), Some(0));
}
