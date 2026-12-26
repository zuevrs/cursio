//! One outstanding approval per binding. Count dispatched steps separately from verified effects.
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(super) struct Steps {
    pub gate: Arc<Mutex<()>>,
    lease: String,
    count: u64,
    halted: bool,
}

impl Steps {
    pub fn stopped(&self, lease: &str) -> bool {
        self.halted && self.lease == lease
    }

    pub fn stop(&mut self) {
        self.halted = true;
    }

    pub fn sent(&mut self, lease: &str) -> u64 {
        if self.lease != lease {
            self.lease = lease.to_owned();
            self.count = 0;
            self.halted = false;
        }
        self.count += 1;
        self.count
    }
}

pub(super) fn next(status: Option<&str>, missing_observation: bool) -> &'static str {
    match status {
        Some("changed" | "unchanged") if !missing_observation => "check_goal",
        Some("gone") => "stop",
        _ => "stop_unverified",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_excludes_overlap_and_new_share_restarts_progress() {
        let mut steps = Steps::default();
        let gate = steps.gate.clone();
        let permit = gate.try_lock().unwrap();
        assert!(steps.gate.try_lock().is_err());
        assert_eq!(steps.sent("a"), 1);
        drop(permit);
        let _second = gate.try_lock().unwrap();
        assert_eq!(steps.sent("a"), 2);
        steps.stop();
        assert!(steps.stopped("a"));
        assert!(!steps.stopped("b"));
        assert_eq!(steps.sent("b"), 1);
        assert!(!steps.stopped("b"));
    }

    #[test]
    fn only_observed_outcomes_allow_goal_evaluation() {
        for status in ["changed", "unchanged"] {
            assert_ne!(next(Some(status), false), next(Some(status), true));
        }
        assert_eq!(next(None, false), next(Some("unverified"), false));
        assert_ne!(next(Some("gone"), false), next(Some("changed"), false));
    }
}
