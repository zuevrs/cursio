//! The counts of a `usage_update` (b1590): an agent whose report holds a number that fills a counter is read with the most the counter holds,
//! and never with the panic of a sum that does not fit (a test build checks overflow, a release one wraps to a small number).

use super::*;
use serde_json::json;

#[test]
fn counts_that_fill_a_counter_are_added_up_to_the_most_it_holds() {
    let update = json!({"input_tokens": u64::MAX, "cache_write_tokens": 7, "output_tokens": 5, "cache_read_tokens": u64::MAX});
    let (usage, cost) = parse_usage_update(&update).expect("a report that has counts is read");
    assert_eq!(usage.fresh, u64::MAX, "the input and what was written to the cache are one count, and it stops at the most");
    assert_eq!(usage.out, 5);
    assert_eq!(usage.cached, u64::MAX);
    assert_eq!(usage.wrote_5m, 7);
    assert_eq!(cost, 0);
}

#[test]
fn a_report_of_one_filled_counter_and_one_that_is_not_is_still_read() {
    for (field, other) in [("input_tokens", "cache_write_tokens"), ("cache_write_tokens", "input_tokens"), ("output_tokens", "cache_read_tokens"), ("cache_read_tokens", "output_tokens")] {
        let update = json!({ field: u64::MAX, other: 1 });
        let (usage, _) = parse_usage_update(&update).unwrap_or_else(|| panic!("{field} and {other} are read"));
        assert!(usage.total() > 0 && usage.fresh.max(usage.out).max(usage.cached) > 0, "{field} and {other}: {usage:?}");
    }
}

#[test]
fn counts_that_a_counter_holds_are_added_as_they_were() {
    let update = json!({"input_tokens": 1_000, "cache_write_tokens": 200, "output_tokens": 30, "cache_read_tokens": 4});
    let (usage, _) = parse_usage_update(&update).unwrap();
    assert_eq!((usage.fresh, usage.out, usage.cached, usage.wrote_5m), (1_200, 30, 4, 200));
}
