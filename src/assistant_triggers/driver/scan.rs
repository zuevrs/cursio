use super::{Cache, LOOK_EVERY, Looked, TROUBLE_BACKOFF};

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
        self.stepped = now;
        if now < self.next_look {
            return false;
        }
        self.scanning = Some(now);
        self.next_look = now.saturating_add(LOOK_EVERY);
        true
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
