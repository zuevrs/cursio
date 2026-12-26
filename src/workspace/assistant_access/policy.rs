//! An open confirmation is a snapshot, never a position in the latest list.
pub(super) fn current<T: PartialEq>(seen: &T, saved: Option<&T>, revision: u64, latest: u64, now: u64, until: u64) -> bool {
    revision == latest && now < until && saved == Some(seen)
}

pub(super) fn remaining(active: bool, used: u32, uses: u32, now: u64, until: u64) -> Option<u32> {
    (active && now < until && used < uses).then(|| uses - used)
}

#[cfg(test)]
mod tests {
    use super::*;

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
