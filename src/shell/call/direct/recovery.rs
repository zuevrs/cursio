use std::sync::mpsc::{SyncSender, TrySendError};

/// Keep the final transition until the audio loop drains earlier approvals.
/// Blocking the window here would also prevent Stop from reaching the call.
pub(super) fn pending<T>(sender: &SyncSender<T>, value: T) -> Option<T> {
    match sender.try_send(value) {
        Err(TrySendError::Full(value)) => Some(value),
        _ => None,
    }
}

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
    use std::sync::mpsc::sync_channel;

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

    #[test]
    fn several_actions_release_playback_in_order() {
        let (send, receive) = sync_channel(2);
        for turn in 0..4 {
            send.try_send((turn, 0)).unwrap();
            send.try_send((turn, 1)).unwrap();
            let local = pending(&send, (turn, 2)).unwrap();
            assert_eq!(receive.recv().unwrap(), (turn, 0));
            assert_eq!(pending(&send, local), None);
            let finished = pending(&send, (turn, 3)).unwrap();
            assert_eq!(receive.recv().unwrap(), (turn, 1));
            assert_eq!(pending(&send, finished), None);
            assert_eq!(receive.recv().unwrap(), (turn, 2));
            assert_eq!(receive.recv().unwrap(), (turn, 3));
        }
        drop(receive);
        assert_eq!(pending(&send, (5, 0)), None);
    }
}
