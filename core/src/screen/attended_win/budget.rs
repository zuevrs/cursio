//! A provider may block even during COM initialization or proxy destruction.
//! Keep all proxies on the worker. Never queue more work behind a stuck call.
use super::super::door::program_ms;
use std::sync::{atomic::{AtomicUsize, Ordering}, mpsc};
use std::time::Duration;

pub(in crate::screen::attended_win) fn deadline(ms: u64) -> u64 {
    program_ms().saturating_add(ms.min(crate::screen::attended_visual::delivery::remaining_ms()))
}

struct Slot;
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

impl Drop for Slot {
    fn drop(&mut self) { ACTIVE.fetch_sub(1, Ordering::AcqRel); }
}

/// Never join a timed-out apartment. The worker holds its slot through cleanup
/// and must recheck the absolute deadline immediately before any side effect.
pub(in crate::screen::attended_win) fn run<T: Send + 'static>(until: u64, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if program_ms() >= until { return None }
    ACTIVE.try_update(Ordering::AcqRel, Ordering::Acquire, |n| (n < 4).then_some(n + 1)).ok()?;
    let slot = Slot;
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new().name("window-provider".into()).spawn(move || {
        let _slot = slot;
        if program_ms() < until { let _ = send.send(work()); }
    }).ok()?;
    let left = until.checked_sub(program_ms())?;
    let result = receive.recv_timeout(Duration::from_millis(left)).ok()?;
    (program_ms() < until).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_work_cannot_start_and_a_blocked_provider_cannot_hold_the_caller() {
        assert_eq!(run(0, || panic!("already expired")), None::<()>);
        let (release, blocked) = mpsc::channel::<()>();
        let result = run(deadline(50), move || blocked.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).is_ok());
        drop(release);
        assert!(result.is_none());
        assert_eq!(run(deadline(1000), || 7), Some(7));
    }
}
