/// Never substitute a newer request or a different assistant's pending work.
pub(super) fn matches_request<T: Eq>(owner: &T, assistant: &T, pending: Option<&str>, expected: &str) -> bool {
    owner == assistant && !expected.is_empty() && pending == Some(expected)
}

/// Zone::show ends in a numeric UTC offset. Keep it even across a repeated hour.
pub(super) fn with_seconds(display: &str, second: i64) -> String {
    match display.rsplit_once(' ') {
        Some((minute, offset)) => format!("{minute}:{second:02} {offset}"),
        None => display.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_rechecks_ownership_and_the_receipt_on_each_press() {
        for _ in 0..2 {
            assert!(matches_request(&1, &1, Some("a"), "a"));
            assert!(!matches_request(&1, &2, Some("a"), "a"));
            assert!(!matches_request(&1, &1, None, "a"));
            assert!(!matches_request(&1, &1, Some("b"), "a"));
            assert!(!matches_request(&1, &1, Some(""), ""));
            assert!(matches_request(&1, &1, Some("b"), "b"));
        }
    }

    #[test]
    fn distinct_due_instants_preserve_the_offset_and_second() {
        let first = with_seconds("01:00 -04:00", 7);
        let second = with_seconds("01:00 -05:00", 7);
        assert_ne!(first, second);
        assert_ne!(first, with_seconds("01:00 -04:00", 8));
        assert_eq!(first, with_seconds("01:00 -04:00", 7));
    }
}
