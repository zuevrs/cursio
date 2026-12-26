//! An open confirmation is a snapshot, never a position in the latest list.
pub(super) fn current<T: PartialEq>(seen: &T, saved: Option<&T>, revision: u64, latest: u64, now: u64, until: u64) -> bool {
    revision == latest && now < until && saved == Some(seen)
}

pub(super) fn remaining(active: bool, used: u32, uses: u32, now: u64, until: u64) -> Option<u32> {
    (active && now < until && used < uses).then(|| uses - used)
}

pub(super) fn trigger(key: &str) -> Option<crate::assistant_triggers::record::TriggerId> {
    let id = crate::assistant_triggers::record::TriggerId::parse(key.strip_prefix("trigger:")?)?;
    (key == id.automation()).then_some(id)
}

/// A label from another assistant or Project must never identify the origin of a permission.
pub(super) fn same_origin<A: PartialEq, P: PartialEq, I: PartialEq>(
    expected: (&A, &P, &I), actual: (&A, &P, &I),
) -> bool {
    expected == actual
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_context_cannot_reuse_an_automation_name() {
        let expected = (&1, &2, &3);
        for _ in 0..3 {
            assert!(same_origin(expected, expected));
            assert!(!same_origin(expected, (&4, &2, &3)));
            assert!(!same_origin(expected, (&1, &4, &3)));
            assert!(!same_origin(expected, (&1, &2, &4)));
        }
    }

    #[test]
    fn only_a_scheduled_origin_can_resolve_a_trigger() {
        let id = crate::assistant_triggers::record::TriggerId::fresh(|_| false).unwrap();
        assert_eq!(trigger(&id.automation()).as_ref(), Some(&id));
        assert!(trigger(id.as_str()).is_none());
        assert!(trigger(&format!("other:{}", id.automation())).is_none());
        assert!(trigger("trigger:").is_none());
    }

    #[test]
    fn late_or_replaced_confirmations_fail_closed() {
        assert!(current(&1, Some(&1), 2, 2, 9, 10));
        assert!(!current(&1, Some(&2), 2, 2, 9, 10));
        assert!(!current(&1, None, 2, 2, 9, 10));
        assert!(!current(&1, Some(&1), 2, 3, 9, 10));
        assert!(!current(&1, Some(&1), 2, 2, 10, 10));
    }

    #[test]
    fn time_and_use_limits_are_exclusive() {
        assert_eq!(remaining(true, 2, 3, 9, 10), Some(1));
        assert_eq!(remaining(false, 2, 3, 9, 10), None);
        assert_eq!(remaining(true, 2, 3, 10, 10), None);
        assert_eq!(remaining(true, 3, 3, 9, 10), None);
        assert_eq!(remaining(true, 4, 3, 9, 10), None);
    }
}
