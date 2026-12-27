//! Reminders are computed from persisted timestamps, even after sleep or restart.
//! Crossing a deadline never changes approval or delivery.

pub const DAY: u64 = 86_400;
pub const DEFAULT_DAYS: u64 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Review {
    pub delivered: bool,
    pub due: bool,
}

pub(super) fn status(changed: u64, reviewed: u64, delivered: bool, now: u64, days: u64) -> Review {
    Review { delivered, due: due(changed, reviewed, now, days) }
}

pub fn due(changed: u64, reviewed: u64, now: u64, days: u64) -> bool {
    let last = changed.max(reviewed);
    days != 0 && last != 0 && now.saturating_sub(last) >= days.saturating_mul(DAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_follows_the_person_even_when_delivery_is_frequent() {
        let start = 100;
        let deadline = start + DEFAULT_DAYS * DAY;
        assert!(!status(start, 0, false, deadline - 1, DEFAULT_DAYS).due);
        assert_eq!(status(start, 0, true, deadline, DEFAULT_DAYS), Review { due: true, delivered: true });
        assert!(!status(start, deadline, false, deadline, DEFAULT_DAYS).due);
        assert!(!status(start, deadline, false, 0, DEFAULT_DAYS).due);
        assert!(status(start, deadline, false, deadline + DEFAULT_DAYS * DAY, DEFAULT_DAYS).due);
    }

    #[test]
    fn edits_and_reviews_restart_the_selected_period() {
        for days in [1, 13, 57, 365] {
            for (changed, reviewed) in [(912, 59), (1, 912)] {
                let end = 912 + days * DAY;
                assert!(!due(changed, reviewed, end - 1, days));
                assert!(due(changed, reviewed, end, days));
                assert!(due(changed, reviewed, u64::MAX, days));
            }
        }
        assert!(!due(0, u64::MAX, 42, 7));
    }
}
