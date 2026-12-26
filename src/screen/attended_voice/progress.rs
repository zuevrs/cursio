//! One tracker per submitted voice turn. The host sequence counts all worked
//! steps, including steps without a verified button. A gap cannot prove what
//! happened in between. Only the Thread's final reply can summarize that work.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Progress {
    start: Option<u64>,
    latest: u64,
    verified: bool,
    since: Option<Instant>,
    reminded: bool,
    invalid: bool,
}

impl Progress {
    pub(crate) fn begin(&mut self, sequence: u64, now: Instant) {
        if self.start.is_none() && !self.invalid {
            self.start = Some(sequence);
            self.latest = sequence;
            self.since = Some(now);
        }
    }

    pub(crate) fn interrupt(&mut self) {
        self.invalid = true;
        self.since = None;
    }

    pub(crate) fn single_step(&self) -> bool {
        !self.invalid && self.verified && self.start.is_some_and(|start| self.latest.saturating_sub(start) == 1)
    }

    /// The caller supplies only the label of a changed button under the same
    /// live grant. Never read arbitrary window content into a call.
    pub(crate) fn observe(&mut self, sequence: u64, label: Option<&str>, request: &str, now: Instant) -> bool {
        if self.invalid || self.start.is_none() || sequence <= self.latest {
            return false;
        }
        self.latest = sequence;
        self.verified = false;
        self.since = Some(now);
        let Some(label) = label else { return false };
        if label.trim().is_empty() || label.len() > 80 || !label.chars().all(|c| c.is_alphanumeric() || c == ' ') {
            return false;
        }
        let title = label.to_lowercase();
        let lower = request.to_lowercase();
        self.verified = lower.match_indices(&title).any(|(at, matched)| {
            let before = lower[..at].chars().next_back();
            let after = lower[at + matched.len()..].chars().next();
            !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
        });
        self.verified
    }

    /// A slow tool is still outstanding. Give one status update, keeping the
    /// original submission alive so a late reply cannot cause a second send.
    pub(crate) fn due(&mut self, now: Instant, limit: Duration) -> bool {
        if self.reminded || !self.since.is_some_and(|at| now.saturating_duration_since(at) >= limit) {
            return false;
        }
        self.reminded = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_verification_and_correction() {
        let now = Instant::now();
        let mut turn = Progress::default();
        let request = "Compare «Orchid» with Δ42, then tell me what changed";
        turn.begin(7, now);
        assert!(turn.observe(8, Some("Orchid"), request, now));
        assert!(turn.single_step());
        assert!(!turn.observe(8, Some("Orchid"), request, now));
        assert!(turn.observe(11, Some("Δ42"), request, now));
        assert!(!turn.single_step());
        assert!(!turn.observe(9, Some("Orchid"), request, now));
        turn.interrupt();
        assert!(!turn.observe(12, Some("Orchid"), request, now));
        let mut next = Progress::default();
        next.begin(12, now);
        assert!(!next.observe(13, Some("Orchid"), "Δ42", now));
        assert!(!next.single_step());
        assert!(next.observe(14, Some("Δ42"), "Δ42", now));
    }

    #[test]
    fn slow_check_recovers_without_replaying_or_crossing_calls() {
        let now = Instant::now();
        let limit = Duration::from_secs(8);
        let mut a = Progress::default();
        let mut b = Progress::default();
        a.begin(0, now);
        assert!(!a.observe(1, None, "A", now));
        assert!(!a.single_step());
        assert!(!a.due(now, limit));
        assert!(a.due(now + limit, limit));
        assert!(!a.due(now + limit, limit));
        assert!(!b.observe(2, Some("A"), "A", now));
        assert!(a.observe(2, Some("A"), "A", now + limit));
        assert!(!a.single_step());
        b.begin(2, now);
        b.interrupt();
        assert!(!b.due(now + limit, limit));
        assert!(!b.observe(3, Some("A"), "A", now));
    }
}
