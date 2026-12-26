use super::{Cache, LOOK_EVERY, Looked, STEP_GAP, TROUBLE_BACKOFF, event};

#[derive(Default)]
pub(super) struct Mind {
    revision: u64,
    pub(super) next_look: i64,
    /// The moment of the last step that came to look at this trigger: a moment before it is a clock that went back.
    stepped: i64,
    scanning: Option<i64>,
    pub(super) cache: Cache,
    /// A fingerprint that differs from the baseline, and since when it has been seen: a change counts once it stays as it is for `debounce`.
    pub(super) pending: Option<(String, i64)>,
    baseline: Option<String>,
    last_run: Option<u64>,
    pub(super) looked: Looked,
}

impl Mind {
    pub(super) fn begin(&mut self, revision: u64, now: i64) -> bool {
        if self.revision != revision {
            *self = Self { revision, ..Self::default() };
        }
        if now < self.stepped {
            self.next_look = now;
            self.pending = None;
        }
        // A sleep or a jump forward is not evidence of quiet. Allow the scheduled backoff itself.
        if now.saturating_sub(self.next_look) > STEP_GAP {
            self.pending = None;
        }
        self.stepped = now;
        if now < self.next_look {
            return false;
        }
        self.scanning = Some(now);
        self.next_look = now.saturating_add(LOOK_EVERY);
        true
    }

    // After committing a baseline, the next poll belongs to the new run.
    // Do not defer its first observation by the previous run's scan interval.
    pub(super) fn rearm(&mut self, now: i64) {
        self.pending = None;
        self.next_look = now;
    }

    // A different worker can consume a change and even return to the original baseline
    // between our scans. Never lend that earlier quiet period to a new change.
    pub(super) fn stable(&mut self, fingerprint: &str, now: i64, debounce: i64, baseline: Option<&str>, run: Option<u64>) -> bool {
        if self.last_run != run || self.baseline.as_deref() != baseline {
            self.pending = None;
            self.last_run = run;
            self.baseline = baseline.map(str::to_owned);
        }
        event::stable_change(&mut self.pending, fingerprint, now, debounce)
    }

    // A slow scan may finish after another scan or a resume.
    pub(super) fn complete(&mut self, revision: u64, now: i64, readable: bool) -> bool {
        if self.revision != revision || self.scanning != Some(now) {
            return false;
        }
        self.scanning = None;
        if !readable {
            // The retry delay cannot establish that the files stayed unchanged.
            self.pending = None;
            self.next_look = now.saturating_add(TROUBLE_BACKOFF);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rearming_allows_an_immediate_observation_but_never_skips_debounce() {
        let mut mind = Mind::default();
        assert!(mind.begin(1, 200));
        assert!(mind.complete(1, 200, true));
        mind.rearm(200);
        assert!(mind.begin(1, 201));
        assert!(mind.complete(1, 201, true));
        assert!(!mind.stable("second", 201, 15, Some("first"), Some(1)));
        assert!(!mind.begin(1, 202));
        assert!(mind.stable("second", 216, 15, Some("first"), Some(1)));
    }

    #[test]
    fn only_observed_quiet_on_the_same_run_counts() {
        let mut watch = Mind::default();
        let mut ready = |now, run| {
            assert!(watch.begin(3, now));
            assert!(watch.complete(3, now, true));
            watch.stable("new", now, STEP_GAP, Some("base"), run)
        };
        let start = 100;
        assert!(!ready(start, None));
        let wake = start + 7 * STEP_GAP;
        assert!(!ready(wake, None));
        assert!(!ready(wake + STEP_GAP, Some(12)));
        assert!(ready(wake + 2 * STEP_GAP, Some(12)));
        assert!(!ready(start, Some(12)));
        assert!(ready(start + STEP_GAP, Some(12)));
    }

    #[test]
    fn unreadable_files_break_debounce_only_for_the_affected_watch() {
        let mut first = Mind::default();
        let mut second = Mind::default();
        for watch in [&mut first, &mut second] {
            assert!(watch.begin(1, 10));
            watch.pending = Some(("changed".into(), 5));
        }
        assert!(first.complete(1, 10, false));
        assert!(second.complete(1, 10, true));
        assert!(first.pending.is_none());
        assert!(second.pending.is_some());
        assert!(!first.begin(1, 10 + TROUBLE_BACKOFF - 1));
        assert!(first.begin(1, 10 + TROUBLE_BACKOFF));
    }

    #[test]
    fn late_failure_cannot_delay_a_new_watch_or_a_newer_scan() {
        let mut watch = Mind::default();
        assert!(watch.begin(1, 10));
        assert!(watch.begin(2, 11));
        assert!(!watch.complete(1, 10, false));
        assert!(watch.begin(2, 11 + LOOK_EVERY));
        assert!(!watch.complete(2, 11, false));
        assert!(watch.complete(2, 11 + LOOK_EVERY, true));
        assert!(!watch.complete(2, 11 + LOOK_EVERY, true));
        assert!(watch.begin(2, 9));
    }
}
