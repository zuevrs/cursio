//! One tracker per task. All instants are Unix seconds, like the task book.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageLimitWait {
    reset: Option<u64>,
}

impl UsageLimitWait {
    /// Supply the complete live set, including None for every working or unknown worker.
    /// A vanished worker cannot leave an old pause behind.
    pub fn update(&mut self, now: u64, live: impl IntoIterator<Item = Option<u64>>) -> bool {
        let mut earliest = None;
        for worker in live {
            let Some(at) = worker.filter(|at| *at > now) else {
                earliest = None;
                break;
            };
            earliest = Some(earliest.map_or(at, |old: u64| old.min(at)));
        }
        let changed = self.reset != earliest;
        self.reset = earliest;
        changed
    }

    pub fn reset_at(&self, now: u64) -> Option<u64> {
        self.reset.filter(|at| *at > now)
    }

    /// Use the local offset at the reset instant, including any clock change before then.
    pub fn timestamp(&self, now: u64) -> Option<String> {
        let at = self.reset_at(now)?;
        let instant = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(at))?;
        Some(crate::manager_notes::stamp(at, crate::os_time::utc_offset(instant)))
    }
}

const IDLE: u64 = 3 * 86_400;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingCheckBack {
    checked: Option<u64>,
}

impl WaitingCheckBack {
    /// Pass the last activity of the current Waiting spell, or None on leaving it.
    /// Repeated scans and out-of-order events cannot reissue a check.
    pub fn next(&self, waiting_since: Option<u64>) -> Option<u64> {
        let since = waiting_since?;
        if self.checked.is_some_and(|last| last >= since) {
            return None;
        }
        since.checked_add(IDLE)
    }

    pub fn take_due(&mut self, now: u64, waiting_since: Option<u64>) -> bool {
        if waiting_since.is_none() {
            self.checked = None;
        }
        if self.next(waiting_since).is_some_and(|at| now >= at) {
            self.checked = waiting_since;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_nonempty_unanimous_pause_counts() {
        let mut wait = UsageLimitWait::default();
        assert!(!wait.update(0, []));
        assert!(!wait.update(0, [None, Some(10)]));
        assert!(wait.update(0, [Some(20), Some(10)]));
        assert_eq!(wait.reset_at(9), Some(10));
        assert!(wait.timestamp(9).is_some());
        assert_eq!(wait.timestamp(10), None);
        assert!(wait.update(10, [Some(20), Some(10)]));
        assert_eq!(wait.reset_at(10), None);
        assert!(wait.update(10, [Some(20)]));
        assert!(wait.update(10, [Some(20), None]));
        assert_eq!(wait.reset_at(10), None);
        assert!(wait.update(10, [Some(20)]));
        assert!(wait.update(10, []));
    }

    #[test]
    fn activity_rearms_the_check_and_restart_keeps_the_receipt() {
        let mut check = WaitingCheckBack::default();
        assert!(!check.take_due(IDLE, Some(1)));
        assert!(!check.take_due(IDLE + 1, Some(2)));
        assert!(check.take_due(IDLE + 2, Some(2)));
        let mut restored: WaitingCheckBack = serde_json::from_slice(&serde_json::to_vec(&check).unwrap()).unwrap();
        assert!(!restored.take_due(2 * IDLE, Some(2)));
        assert!(!restored.take_due(2 * IDLE, Some(1)));
        assert!(restored.take_due(2 * IDLE, Some(3)));
        assert!(!restored.take_due(u64::MAX, None));
        assert!(!restored.take_due(u64::MAX, Some(u64::MAX)));
        assert_eq!(restored.next(Some(10)), Some(10 + IDLE));
    }
}
