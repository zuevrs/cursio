//! One instance per open assistant and account. A worker keeps a permit for
//! this activation only. Switching off and on cannot revive an earlier scan.
#![cfg(feature = "gui")]

use crate::assistant_memory::global_index::GlobalMemoryIndex;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Default)]
pub(crate) struct CaptureState {
    active: Option<Arc<AtomicBool>>,
    inherited: usize,
}

#[derive(Clone)]
pub(crate) struct CapturePermit(Arc<AtomicBool>);

impl CapturePermit {
    pub(crate) fn enabled(&self) -> bool { self.0.load(Ordering::Acquire) }
}

impl CaptureState {
    pub(crate) fn enabled(&self) -> bool { self.active.is_some() }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.active.get_or_insert_with(|| Arc::new(AtomicBool::new(true)));
        } else if let Some(flag) = self.active.take() {
            flag.store(false, Ordering::Release);
        }
    }

    pub(crate) fn permit(&self) -> Option<CapturePermit> {
        self.active.as_ref().map(|flag| CapturePermit(Arc::clone(flag)))
    }

    pub(crate) fn refresh(&mut self, index: &GlobalMemoryIndex<'_>) {
        self.inherited = index.inherited().len();
    }

    pub(crate) fn inherited_count(&self) -> usize { self.inherited }
}

impl Drop for CaptureState {
    fn drop(&mut self) { self.set_enabled(false); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_work_stays_cancelled_after_reenable_or_close() {
        let mut state = CaptureState::default();
        assert!(!state.enabled());
        state.set_enabled(true);
        let first = state.permit().unwrap();
        state.set_enabled(false);
        state.set_enabled(true);
        assert!(!first.enabled());
        let next = state.permit().unwrap();
        assert!(next.enabled());
        drop(state);
        assert!(!next.enabled());
    }
}
