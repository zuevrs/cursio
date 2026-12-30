#[derive(Default)]
pub(super) struct Recovery {
    live: bool,
    retried: bool,
    retired: Option<(u64, u64)>,
}

impl Recovery {
    // A replacement station must wait for another explicit grant, even if
    // the UI still reports control of the same window during this beat.
    pub(super) fn retire(&mut self, grant: (u64, u64)) {
        self.retired = Some(grant);
    }

    pub(super) fn accepts(&self, grant: (u64, u64)) -> bool {
        self.retired != Some(grant)
    }

    pub(super) fn listening(&mut self) {
        self.live = true;
    }

    // Only a failed live transport can retry. A window lease and its action
    // history cannot be recreated safely by opening a fresh session.
    pub(super) fn retry(&mut self, failed: bool, window: bool) -> bool {
        if !failed || window || self.retired.is_some() || !self.live || self.retried { return false }
        self.retried = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn station_loss_needs_fresh_consent_and_cannot_reopen_thread_tools() {
        let mut call = Recovery::default();
        call.listening();
        let lease = (39, 82);
        assert!(call.accepts(lease));
        call.retire(lease);
        assert!(!call.accepts(lease));
        assert!(!call.retry(true, false));
        assert!(call.accepts((lease.0, lease.1 + 1)));
        assert!(call.accepts((lease.0 + 1, lease.1)));
        assert!(Recovery::default().accepts(lease));
    }

    #[test]
    fn only_one_retry_even_after_audio_returns() {
        let mut call = Recovery::default();
        assert!(!call.retry(true, false));
        call.listening();
        assert!(call.retry(true, false));
        call.listening();
        assert!(!call.retry(true, false));
    }

    #[test]
    fn terminal_events_and_window_grants_never_restart() {
        for args in [(false, false), (true, true)] {
            let mut call = Recovery::default();
            call.listening();
            assert!(!call.retry(args.0, args.1));
        }
    }
}
