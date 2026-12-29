//! One instance per open assistant and account. A worker keeps a permit for
//! this activation only. Switching off and on cannot revive an earlier scan.
#![cfg(feature = "gui")]

use crate::assistant_memory::global_index::GlobalMemoryIndex;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

#[derive(Default)]
pub(crate) struct CaptureState {
    active: Option<Arc<AtomicBool>>,
    inherited: usize,
    pub(crate) through: Option<u32>,
    pub(crate) observed: Option<(u32, usize)>,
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

use crate::assistant_memory::{capture::{CaptureCursor, CaptureWindow, UserTurn}, readd_guard::ReaddGuard, record::Source, scope::Anchor};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};

pub(crate) struct Batch {
    pub owner: AssistantId,
    pub project: ProjectId,
    pub binding: BindingId,
    pub thread: String,
    pub turns: Vec<(u32, String, bool)>,
    pub permit: CapturePermit,
}

impl Batch {
    pub(crate) fn settle(self, people: &crate::assistants::store::Store, memory: &crate::assistant_memory::store::Memory, now: u64) -> bool {
        let turns = self.turns.iter().map(|(message, text, declined)| UserTurn { message: *message, text, declined: *declined }).collect::<Vec<_>>();
        let cursor = CaptureCursor::new(&crate::config::data_dir().join("assistant-capture"), &self.binding, &self.thread);
        let now_ms = now.saturating_mul(1000);
        let window = CaptureWindow { turns: &turns, last_activity_ms: now_ms, now_ms, running: false };
        let Ok(notes) = cursor.scan(window, || self.permit.enabled(), |_| None) else { return false };
        if notes.is_empty() || !self.permit.enabled() { return false }
        memory.change(|book, at| {
            let base = people.read();
            let Some(tie) = super::own_thread(&base, &self.owner, &self.project)
                .filter(|tie| tie.id == self.binding && tie.conversation.as_ref() == Some(&self.thread)) else { return Ok(false) };
            let anchor = Anchor::check(&base, &self.owner, &self.project)?;
            let mut changed = false;
            for note in notes {
                if !self.permit.enabled() { return Ok(false) }
                if ReaddGuard::new(book, &anchor).check(note.text()).is_err()
                    || crate::assistant_memory::source::recorded(book, &self.owner, &self.project, note.quote()).is_some() { continue }
                let source = Source { host: String::new(), agent: tie.who.agent.clone(), thread: self.thread.clone(),
                    message: Some(note.message()), task: None, title: String::new(), at };
                changed |= book.put_forward(&anchor, note.text(), Some(source), at).is_ok();
            }
            Ok(changed)
        }).unwrap_or(false)
    }
}
