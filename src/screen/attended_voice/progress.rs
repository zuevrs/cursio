//! One tracker per submitted voice turn. The host sequence counts all worked
//! steps, including steps without a verified button. A gap cannot prove what
//! happened in between. Only the Thread's final reply can summarize that work.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Progress {
    start: Option<u64>,
    latest: u64,
    verified: bool,
    reviewed: bool,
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

    /// A review can end in rejection without a Worked event. A previous
    /// click can no longer stand for the outcome, even after the ask closes.
    pub(crate) fn review(&mut self, now: Instant) {
        if !self.invalid && !self.reviewed && self.start.is_some() {
            self.reviewed = true;
            self.since = Some(now);
        }
    }

    /// The agent can stream between tools. Wait for its terminal reply once
    /// work or review has started. Verified host observations still go out.
    pub(crate) fn defer_stream(&self) -> bool {
        self.invalid || self.reviewed || self.start.is_some_and(|start| self.latest > start)
    }

    pub(crate) fn single_step(&self) -> bool {
        !self.invalid && !self.reviewed && self.verified && self.start.is_some_and(|start| self.latest.saturating_sub(start) == 1)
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
    fn review_preserves_the_final_outcome_and_consumes_hidden_work() {
        let now = Instant::now();
        let limit = Duration::from_secs(3);
        for count in 0..17 {
            let mut turn = Progress::default();
            turn.begin(30, now);
            assert!(!turn.defer_stream());
            for sequence in 31..31 + count {
                assert!(turn.observe(sequence, Some("β7"), "β7 / Iris", now));
                assert!(turn.defer_stream());
                assert_eq!(turn.single_step(), sequence == 31);
            }
            // Rejection may leave the sequence exactly where it was.
            turn.review(now);
            assert!(turn.defer_stream());
            assert!(!turn.single_step());
            let hidden = 31 + count;
            assert!(!turn.observe(hidden, None, "Iris", now));
            turn.review(now + limit);
            assert!(!turn.observe(hidden, Some("Iris"), "Iris", now + limit));
            assert!(turn.due(now + limit, limit));
            assert!(turn.observe(hidden + 1, Some("Iris"), "Iris", now + limit));
            assert!(!turn.single_step());
            assert!(!turn.due(now + limit + limit, limit));
        }
    }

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
