//! Host lifetime only. The command line recognizer releases weights after each piece.
use super::super::{bundle_health::BackendHealth, engine::Backend};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Cold,
    Prewarming,
    Warm { last_used: Instant },
    IdleUnloaded,
}

#[derive(Debug)]
pub struct RuntimeState {
    phase: Phase,
    backend: Backend,
    active: bool,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self { phase: Phase::Cold, backend: Backend::Auto, active: false }
    }
}

impl RuntimeState {
    pub fn begin_prewarm(&mut self) -> bool {
        if self.phase == Phase::Prewarming { return false }
        self.phase = Phase::Prewarming;
        true
    }

    pub fn mark_warm(&mut self, now: Instant) {
        self.phase = Phase::Warm { last_used: now };
    }

    pub fn backend(&self) -> Backend { self.backend }

    /// The host owns the actual retry. Retain its decision even across idle eviction.
    pub fn record_gpu_failure(&mut self) -> bool {
        if self.backend == Backend::Cpu { return false }
        self.backend = Backend::Cpu;
        true
    }

    pub(super) fn observe_host(&mut self, active: bool, now: Instant) {
        if matches!(self.phase, Phase::Cold | Phase::IdleUnloaded) { self.mark_warm(now); }
        self.set_active(active, now);
    }

    pub fn set_active(&mut self, active: bool, now: Instant) {
        if self.active && !active && matches!(self.phase, Phase::Warm { .. }) {
            self.mark_warm(now);
        }
        self.active = active;
    }

    pub fn check_idle(&mut self, now: Instant, timeout: Duration) -> bool {
        let Phase::Warm { last_used } = self.phase else { return false };
        if self.active || now.saturating_duration_since(last_used) < timeout { return false }
        self.phase = Phase::IdleUnloaded;
        true
    }

    pub fn invalidate(&mut self) { *self = Self::default(); }

    pub(super) fn snapshot(&self) -> BackendHealth {
        BackendHealth {
            backend: self.backend,
            prewarming: self.phase == Phase::Prewarming,
            warm: matches!(self.phase, Phase::Warm { .. }),
            idle_unloaded: self.phase == Phase::IdleUnloaded,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prewarm_and_capture_delay_expiry_until_a_full_idle_period() {
        let mut state = RuntimeState::default();
        let now = Instant::now();
        let timeout = Duration::from_secs(3);
        assert_eq!(state.phase, Phase::Cold);
        assert!(state.begin_prewarm());
        assert!(!state.begin_prewarm());
        assert!(state.snapshot().prewarming);
        assert!(!state.check_idle(now, Duration::ZERO));
        state.mark_warm(now);
        assert!(state.snapshot().warm);
        state.set_active(true, now);
        let end = now + timeout;
        assert!(!state.check_idle(end, timeout));
        state.set_active(false, end);
        assert!(!state.check_idle(end + timeout - Duration::from_nanos(1), timeout));
        assert!(state.check_idle(end + timeout, timeout));
        assert!(state.snapshot().idle_unloaded);
        assert!(!state.check_idle(end + timeout, timeout));
    }

    #[test]
    fn only_invalidation_resets_the_session_fallback() {
        let mut state = RuntimeState::default();
        let now = Instant::now();
        state.mark_warm(now);
        assert!(state.record_gpu_failure());
        assert!(!state.record_gpu_failure());
        assert!(state.check_idle(now, Duration::ZERO));
        assert!(state.begin_prewarm());
        state.mark_warm(now);
        assert_eq!(state.backend(), Backend::Cpu);
        assert!(!state.record_gpu_failure());
        state.invalidate();
        assert_eq!(state.phase, Phase::Cold);
        assert_eq!(state.backend(), Backend::Auto);
    }
}
