//! How far a ring is drawn and how far its words say it: never full before the whole, never empty once it has begun, and one rule for the context of an agent, a plan and a progress.

use super::*;

#[test]
fn a_ring_is_never_full_before_the_whole_and_never_empty_once_it_has_begun() {
    // (the percent, the ring that is drawn): the ends, the first rings, the last rings and a fraction of a percent on either side.
    for (percent, ring) in [
        (0.0, 0),
        (0.4, 5),
        (1.0, 5),
        (2.0, 5),
        (4.0, 5),
        (7.0, 5),
        (8.0, 10),
        (50.0, 50),
        (93.0, 95),
        (97.0, 95),
        (98.0, 95),
        (99.0, 95),
        (99.6, 95),
        (100.0, 100),
        (105.0, 100),
        (-3.0, 0),
        (f64::NAN, 0),
    ] {
        assert_eq!(ring_step(percent), ring, "{percent}");
    }
}

#[test]
fn the_words_of_a_percent_are_never_whole_before_it_is() {
    // (the percent that was said, the whole percent that is written).
    for (percent, said) in [(0.0, 0), (0.4, 0), (1.0, 1), (4.0, 4), (97.0, 97), (98.0, 98), (99.0, 99), (99.6, 99), (99.99, 99), (100.0, 100), (250.0, 100), (-1.0, 0), (f64::NAN, 0)] {
        assert_eq!(percent_shown(percent), said, "{percent}");
    }
}

#[test]
fn a_ring_and_its_words_say_full_at_the_same_percent_and_only_there() {
    for tenth in 0..=1_000 {
        let percent = f64::from(tenth) / 10.0;
        let full = percent >= 100.0;
        assert_eq!(ring_step(percent) == 100, full, "{percent}: the ring");
        assert_eq!(percent_shown(percent) == 100, full, "{percent}: the words");
        assert_eq!(ring_step(percent) == 0, percent <= 0.0, "{percent}: the empty ring");
    }
}

#[test]
fn the_context_of_an_agent_is_cut_down_in_words_and_drawn_by_the_rule_of_the_ring() {
    // (used, size, the share in words, the ring): a window that holds a sliver has a sliver of a ring, and one that has room never a full one.
    for (used, size, share, ring) in [(1, 1_000, 0, 5), (4, 100, 4, 5), (97, 100, 97, 95), (98, 100, 98, 95), (99, 100, 99, 95), (996, 1_000, 99, 95), (1_000, 1_000, 100, 100), (210, 200, 105, 100)] {
        let usage = crate::chat::Usage { used, size, cost: None };
        assert_eq!(usage.percent(), Some(share), "{used} of {size}: the words");
        assert_eq!(usage.ring_share().map(ring_step), Some(ring), "{used} of {size}: the ring");
    }
    assert_eq!(crate::chat::Usage { used: 0, size: 1_000, cost: None }.ring_share(), None, "a window that was not counted has no ring");
}
