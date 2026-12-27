use super::{Cache, LOOK_EVERY, Looked, STEP_GAP, TROUBLE_BACKOFF, event};
use super::super::record::{Cause, Receipt, Stage, Trigger};

/// Any intervening run invalidates the quiet period, but only a refusal of
/// this particular change sets its retry time. Both facts survive restart.
pub(super) fn recent_runs(lines: &[Receipt], one: &Trigger, fingerprint: &str, now: i64) -> (Option<u64>, bool) {
    let mut runs = lines.iter().rev().filter(|line| {
        line.trigger == one.id && line.assistant == one.assistant && line.cause == Cause::Files && line.stage != Stage::Skipped
    });
    let Some(last) = runs.next() else { return (None, false) };
    let key = event::files_key(fingerprint);
    let matching = std::iter::once(last).chain(runs)
        .take_while(|line| line.n > one.cursor.counted_from)
        .find(|line| line.key == key);
    let cooling = matching.is_some_and(|line| {
        line.task.is_none() && line.native.is_none() && matches!(line.stage, Stage::Failed | Stage::Offline)
            && line.settled.is_some_and(|at| event::retry_pending(at, now, TROUBLE_BACKOFF))
    });
    (Some(last.n), cooling)
}

#[derive(Default)]
pub(super) struct Mind {
    revision: u64,
    pub(super) next_look: i64,
    /// The moment of the last step that came to look at this trigger: a moment before it is a clock that went back.
    stepped: i64,
    generation: u64,
    scanning: Option<u64>,
    pub(super) cache: Cache,
    /// A fingerprint that differs from the baseline, and since when it has been seen: a change counts once it stays as it is for `debounce`.
    pub(super) pending: Option<(String, i64)>,
    baseline: Option<String>,
    last_run: Option<u64>,
    pub(super) looked: Looked,
}

impl Mind {
    pub(super) fn begin(&mut self, revision: u64, now: i64) -> Option<u64> {
        if self.revision != revision {
            *self = Self { revision, generation: self.generation, ..Self::default() };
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
            return None;
        }
        // The same wall second can recur after rollback while an older scan is still reading.
        self.generation = self.generation.wrapping_add(1);
        self.scanning = Some(self.generation);
        self.next_look = now.saturating_add(LOOK_EVERY);
        self.scanning
    }

    // Launch preflight runs outside the memory lock. A newer observation
    // owns its own backoff and must not inherit the older launch result.
    pub(super) fn latest(&self, ticket: u64) -> bool {
        self.generation == ticket
    }

    // After committing a baseline, the next poll belongs to the new run.
    // Do not defer its first observation by the previous run's scan interval.
    pub(super) fn rearm(&mut self, now: i64) {
        self.pending = None;
        self.next_look = now;
    }

    // A different worker can consume a change and even return to the original baseline
    // between our scans. Never lend that earlier quiet period to a new change.
    pub(super) fn ready(&mut self, fingerprint: &str, now: i64, debounce: i64, baseline: Option<&str>, recent: (Option<u64>, bool)) -> bool {
        let (run, cooling) = recent;
        if self.last_run != run || self.baseline.as_deref() != baseline {
            self.pending = None;
            self.last_run = run;
            self.baseline = baseline.map(str::to_owned);
        }
        // A retry delay prevents launch, but the observation still interrupts
        // the quiet period of any other pending change.
        event::stable_change(&mut self.pending, fingerprint, now, debounce) && !cooling
    }

    // A slow scan may finish after another scan or a resume.
    pub(super) fn complete(&mut self, ticket: u64, now: i64, readable: bool) -> bool {
        if self.scanning != Some(ticket) {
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
        let ticket = mind.begin(1, 200).unwrap();
        assert!(mind.complete(ticket, 200, true));
        mind.rearm(200);
        let ticket = mind.begin(1, 201).unwrap();
        assert!(mind.complete(ticket, 201, true));
        assert!(!mind.ready("second", 201, 15, Some("first"), (Some(1), false)));
        assert!(mind.begin(1, 202).is_none());
        assert!(mind.ready("second", 216, 15, Some("first"), (Some(1), false)));
    }

    #[test]
    fn only_observed_quiet_on_the_same_run_counts() {
        let mut watch = Mind::default();
        let mut ready = |now, run| {
            let ticket = watch.begin(3, now).unwrap();
            assert!(watch.complete(ticket, now, true));
            watch.ready("new", now, STEP_GAP, Some("base"), (run, false))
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
    fn a_refused_change_interrupts_quiet_even_while_it_cannot_retry() {
        let mut mind = Mind::default();
        let mut poll = |name, now, cooling| {
            let ticket = mind.begin(4, now).unwrap();
            assert!(mind.complete(ticket, now, true));
            mind.ready(name, now, 2 * LOOK_EVERY, Some("original"), (Some(7), cooling))
        };
        let end = 800;
        assert!(!poll("other", end - 2 * LOOK_EVERY, false));
        assert!(!poll("refused", end - LOOK_EVERY, true));
        assert!(!poll("other", end, false));
        assert!(!poll("other", end + LOOK_EVERY, false));
        assert!(poll("other", end + 2 * LOOK_EVERY, false));
    }

    #[test]
    fn unreadable_files_break_debounce_only_for_the_affected_watch() {
        let mut first = Mind::default();
        let mut second = Mind::default();
        let a = first.begin(1, 10).unwrap();
        let b = second.begin(1, 10).unwrap();
        for watch in [&mut first, &mut second] {
            watch.pending = Some(("changed".into(), 5));
        }
        assert!(first.complete(a, 10, false));
        assert!(second.complete(b, 10, true));
        assert!(first.pending.is_none());
        assert!(second.pending.is_some());
        assert!(first.begin(1, 10 + TROUBLE_BACKOFF - 1).is_none());
        first.begin(1, 10 + TROUBLE_BACKOFF).unwrap();
    }

    #[test]
    fn rollback_cannot_let_an_old_scan_consume_the_new_result() {
        let mut watch = Mind::default();
        let slow = watch.begin(7, 105).unwrap();
        let earlier = watch.begin(7, 99).unwrap();
        let fresh = watch.begin(7, 105).unwrap();
        assert!(!watch.latest(slow));
        assert!(watch.latest(fresh));
        assert!(!watch.complete(slow, 105, false));
        assert!(!watch.complete(earlier, 99, true));
        assert!(watch.complete(fresh, 105, true));
        assert!(!watch.complete(fresh, 105, true));
    }

    #[test]
    fn late_failure_cannot_delay_a_new_watch_or_a_newer_scan() {
        let mut watch = Mind::default();
        let old = watch.begin(1, 10).unwrap();
        let previous = watch.begin(2, 11).unwrap();
        assert!(!watch.complete(old, 10, false));
        let ticket = watch.begin(2, 11 + LOOK_EVERY).unwrap();
        assert!(!watch.complete(previous, 11, false));
        assert!(watch.complete(ticket, 11 + LOOK_EVERY, true));
        assert!(!watch.complete(ticket, 11 + LOOK_EVERY, true));
        watch.begin(2, 9).unwrap();
    }
}
