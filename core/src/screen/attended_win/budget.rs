//! A provider may block even during COM initialization or proxy destruction.
//! Keep all proxies on the worker. Never queue more work behind a stuck call.
use super::super::door::program_ms;
use std::sync::{Mutex, mpsc};
use std::time::Duration;

pub(in crate::screen::attended_win) fn deadline(ms: u64) -> u64 {
    program_ms().saturating_add(ms.min(crate::screen::attended_visual::delivery::remaining_ms()))
}

// A provider can own many HWNDs. Even a hung process with several windows
// can retain only one slot. Never hold the registry lock across native work.
struct Slot<const N: usize>(usize, &'static Mutex<[u32; N]>);
static ACTIVE: Mutex<[u32; 4]> = Mutex::new([0; 4]);

// PrintWindow is synchronous and cannot be interrupted safely. Keep the two
// picker slots separate so even two stalled captures leave all UIA slots free.
static PREVIEWS: Mutex<[u32; 2]> = Mutex::new([0; 2]);

impl<const N: usize> Slot<N> {
    fn reserve(pool: &'static Mutex<[u32; N]>, pid: u32) -> Option<Self> {
        let mut active = pool.lock().ok()?;
        if pid == 0 || active.contains(&pid) { return None }
        let index = active.iter().position(|&id| id == 0)?;
        active[index] = pid;
        Some(Self(index, pool))
    }
}

impl<const N: usize> Drop for Slot<N> {
    fn drop(&mut self) { self.1.lock().unwrap_or_else(|e| e.into_inner())[self.0] = 0; }
}

/// Never join a timed-out apartment. The worker holds its slot through cleanup
/// and must recheck the absolute deadline immediately before any side effect.
pub(in crate::screen::attended_win) fn run<T: Send + 'static>(pid: u32, until: u64, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    on(&ACTIVE, pid, until, work)
}

pub(super) fn preview<T: Send + 'static>(pid: u32, until: u64, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    on(&PREVIEWS, pid, until, work)
}

fn on<const N: usize, T: Send + 'static>(pool: &'static Mutex<[u32; N]>, pid: u32, until: u64, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if program_ms() >= until { return None }
    let slot = Slot::reserve(pool, pid)?;
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new().name("window-provider".into()).spawn(move || {
        if program_ms() < until {
            let result = work();
            drop(slot);
            let _ = send.send(result);
        }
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
        assert_eq!(run(11, 0, || panic!("already expired")), None::<()>);
        let (release, blocked) = mpsc::channel::<()>();
        let result = run(11, deadline(50), move || blocked.recv_timeout(crate::testkit::slack_for(Duration::from_secs(2))).is_ok());
        assert!(result.is_none());
        assert_eq!(preview(11, deadline(1000), || 6), Some(6));
        assert_eq!(run(12, deadline(1000), || 7), Some(7));
        drop(release);
    }

    #[test]
    fn one_provider_cannot_exhaust_the_pool_and_cleanup_allows_retry() {
        let slot = Slot::reserve(&ACTIVE, 31).unwrap();
        for _ in 0..8 { assert!(Slot::reserve(&ACTIVE, 31).is_none()); }
        assert!(Slot::reserve(&ACTIVE, 32).is_some());
        drop(slot);
        assert!(Slot::reserve(&ACTIVE, 31).is_some());
        assert!(Slot::reserve(&ACTIVE, 0).is_none());
    }
}
