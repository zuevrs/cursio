//! Idle accounting is independent of whether the cached host can keep a model resident.
use super::super::{bundle_health::{BackendHealth, RecognizerState}, engine::Backend};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct RuntimeState {
    backend: Backend,
    idle_since: Option<Instant>,
    idle_unloaded: bool,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self { backend: Backend::Auto, idle_since: None, idle_unloaded: false }
    }
}

impl RuntimeState {
    pub fn backend(&self) -> Backend { self.backend }

    /// Retain the host's fallback decision across idle eviction.
    pub fn record_gpu_failure(&mut self) -> bool {
        if self.backend == Backend::Cpu { return false }
        self.backend = Backend::Cpu;
        true
    }

    pub fn set_active(&mut self, active: bool, now: Instant) {
        if active {
            self.idle_since = None;
            self.idle_unloaded = false;
        } else {
            self.idle_since.get_or_insert(now);
        }
    }

    pub fn check_idle(&mut self, now: Instant, timeout: Duration) -> bool {
        let Some(since) = self.idle_since else { return false };
        if self.idle_unloaded || now.saturating_duration_since(since) < timeout { return false }
        self.idle_unloaded = true;
        true
    }

    pub fn invalidate(&mut self) { *self = Self::default(); }

    pub(super) fn snapshot(&self, state: Option<RecognizerState>) -> BackendHealth {
        BackendHealth {
            backend: self.backend,
            prewarming: state == Some(RecognizerState::Loading),
            warm: state == Some(RecognizerState::Ready),
            idle_unloaded: self.idle_unloaded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_activity_never_implies_residency() {
        let mut state = RuntimeState::default();
        let now = Instant::now();
        let timeout = Duration::from_secs(3);
        state.set_active(true, now);
        assert!(!state.snapshot(None).warm);
        assert!(!state.snapshot(Some(RecognizerState::Verified)).warm);
        assert!(state.snapshot(Some(RecognizerState::Loading)).prewarming);
        assert!(state.snapshot(Some(RecognizerState::Ready)).warm);
        let end = now + timeout;
        assert!(!state.check_idle(end, timeout));
        state.set_active(false, end);
        assert!(!state.check_idle(end + timeout - Duration::from_nanos(1), timeout));
        assert!(state.check_idle(end + timeout, timeout));
        assert!(state.snapshot(None).idle_unloaded);
        assert!(!state.check_idle(end + timeout, timeout));
    }

    #[test]
    fn only_invalidation_resets_the_session_fallback() {
        let mut state = RuntimeState::default();
        let now = Instant::now();
        assert!(state.record_gpu_failure());
        assert!(!state.record_gpu_failure());
        state.set_active(false, now);
        assert!(state.check_idle(now, Duration::ZERO));
        state.set_active(true, now);
        assert_eq!(state.backend(), Backend::Cpu);
        assert!(!state.record_gpu_failure());
        state.invalidate();
        assert_eq!(state.backend(), Backend::Auto);
    }
}
