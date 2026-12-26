use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Once attached, only the window route can supply new work. A disconnected
/// window must never fall back to a phrase queued before attachment.
pub(super) fn next<T>(thread: Option<&Receiver<T>>, window: Option<&Receiver<T>>) -> Option<T> {
    window.or(thread)?.try_recv().ok()
}

#[derive(Debug, PartialEq)]
pub(super) enum Admission {
    Retire,
    Wait,
    Send,
}

pub(super) fn admit(current: bool, tools_pending: bool, working: Option<bool>) -> Admission {
    if !current {
        Admission::Retire
    } else if tools_pending || working != Some(false) {
        Admission::Wait
    } else {
        Admission::Send
    }
}

/// Bound the reply subscription even if the worker vanishes without an end
/// event. Expiry releases the reader, never retries the accepted operation.
pub(super) fn stale(sent: Instant, now: Instant) -> bool {
    now.saturating_duration_since(sent) >= Duration::from_secs(180)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn attachment_isolates_inboxes_even_on_disconnect() {
        let (old, thread) = sync_channel(1);
        let (new, window) = sync_channel(1);
        old.send("other assistant").unwrap();
        for _ in 0..3 {
            new.send("inspect selection").unwrap();
            assert_eq!(next(Some(&thread), Some(&window)), Some("inspect selection"));
            assert_eq!(next(Some(&thread), Some(&window)), None);
        }
        drop(new);
        assert_eq!(next(Some(&thread), Some(&window)), None);
        assert_eq!(next(Some(&thread), None), Some("other assistant"));
    }

    #[test]
    fn cancellation_during_overlap_does_not_replay_when_idle() {
        use Admission::*;
        for busy in [Some(true), None] {
            assert_eq!(admit(true, false, busy), Wait);
        }
        assert_eq!(admit(true, true, Some(false)), Wait);
        assert_eq!(admit(false, false, Some(false)), Retire);
        assert_eq!(admit(true, false, Some(false)), Send);
    }

    #[test]
    fn replacement_has_its_own_deadline() {
        let start = Instant::now();
        let later = start + Duration::from_secs(180);
        assert!(stale(start, later));
        assert!(!stale(later, later));
    }
}
