//! Review is local and advisory. A new Thread still gets approved rules even
//! when the person has not visited the card for a month.

const MONTH: u64 = 30 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Review {
    pub delivered: bool,
    pub due: bool,
}

pub(super) fn status(changed: u64, reviewed: u64, delivered: bool, now: u64) -> Review {
    Review { delivered, due: due(changed, reviewed, now) }
}

pub(super) fn due(changed: u64, reviewed: u64, now: u64) -> bool {
    // Frequent delivery is not evidence that the person still agrees.
    let last = changed.max(reviewed);
    now.saturating_sub(last) >= MONTH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_follows_the_person_even_when_delivery_is_frequent() {
        let start = 100;
        let due = start + MONTH;
        assert!(!status(start, 0, false, due - 1).due);
        assert_eq!(status(start, 0, true, due), Review { due: true, delivered: true });
        assert!(!status(start, due, false, due).due);
        assert!(!status(start, due, false, 0).due);
        assert!(status(start, due, false, due + MONTH).due);
    }
}
