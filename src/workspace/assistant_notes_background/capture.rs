//! One instance per open assistant and account. A worker keeps a permit for
//! this activation only. Switching off and on cannot revive an earlier scan.
#![cfg(feature = "gui")]

use crate::assistant_memory::global_index::GlobalMemoryIndex;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use crate::assistant_memory::capture::IDLE_SECONDS;

// The normal trigger tick asks for a permit before skipping unchanged logs.
// Invalidate that skip once at the idle deadline, even with no new messages.
#[derive(Default)]
struct Activity {
    last: u32,
    at: u64,
    revisit: Option<u64>,
    arrivals: std::collections::VecDeque<(u32, u64)>,
}

impl Activity {
    fn observe(&mut self, last: u32, now: u64) -> Option<u64> {
        if last < self.last { return None }
        if last > self.last {
            self.last = last;
            self.at = now;
            self.revisit = Some(now.saturating_add(IDLE_SECONDS));
            self.arrivals.push_back((last, now));
        }
        Some(self.at)
    }

    fn expire(&mut self, now: u64) -> Option<u32> {
        let mut through = None;
        while self.arrivals.front().is_some_and(|(_, at)| now.saturating_sub(*at) >= 86_400) {
            through = self.arrivals.pop_front().map(|(last, _)| last);
        }
        through
    }

    fn due(&mut self, now: u64) -> bool {
        if self.revisit.is_none_or(|at| now < at) { return false }
        self.revisit = None;
        true
    }
}

#[derive(Default)]
struct Activation {
    enabled: AtomicBool,
    activity: Mutex<Activity>,
}

#[derive(Default)]
pub(crate) struct CaptureState {
    active: Option<Arc<Activation>>,
    inherited: usize,
    pub(crate) through: Option<u32>,
    pub(crate) observed: Option<(u32, usize)>,
}

#[derive(Clone)]
pub(crate) struct CapturePermit(Arc<Activation>);

impl CapturePermit {
    pub(crate) fn enabled(&self) -> bool { self.0.enabled.load(Ordering::Acquire) }
}

impl CaptureState {
    pub(crate) fn enabled(&self) -> bool { self.active.is_some() }

    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.active.get_or_insert_with(|| Arc::new(Activation { enabled: AtomicBool::new(true), ..Default::default() }));
        } else if let Some(flag) = self.active.take() {
            flag.enabled.store(false, Ordering::Release);
            self.observed = None;
            self.through = None;
        }
    }

    pub(crate) fn permit(&mut self) -> Option<CapturePermit> {
        let active = self.active.as_ref()?;
        let mut activity = active.activity.lock().ok()?;
        let now = crate::manager_notes::now();
        if activity.due(now) { self.observed = None; }
        if let Some(expired) = activity.expire(now) {
            self.through = Some(self.through.unwrap_or_default().max(expired));
        }
        Some(CapturePermit(Arc::clone(active)))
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
    fn an_unchanged_log_gets_one_idle_pass_after_the_last_turn() {
        let mut clock = Activity::default();
        assert_eq!(clock.observe(3, 10), Some(10));
        assert_eq!(clock.observe(4, 111), Some(111));
        assert_eq!(clock.observe(3, 112), None);
        assert!(!clock.due(230));
        assert!(clock.due(231));
        assert_eq!(clock.observe(4, 231), Some(111));
        assert!(!clock.due(232));
        assert_eq!(clock.expire(86_410), Some(3));
        assert_eq!(clock.expire(86_511), Some(4));
    }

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
        let Some(&(last, _, _)) = self.turns.last() else { return false };
        let Some(activity) = self.permit.0.activity.lock().ok().and_then(|mut clock| clock.observe(last, now)) else { return false };
        let turns = self.turns.iter().map(|(message, text, declined)| UserTurn { message: *message, text, declined: *declined }).collect::<Vec<_>>();
        let cursor = CaptureCursor::new(&crate::config::data_dir().join("assistant-capture"), &self.binding, &self.thread);
        let window = CaptureWindow { turns: &turns, last_activity_ms: activity.saturating_mul(1000), now_ms: now.saturating_mul(1000), running: false };
        let mut changed = false;
        let result = cursor.review(window, || self.permit.enabled(), |notes| {
            changed = memory.change(|book, at| {
                let base = people.inspect();
                let stale = || crate::assistant_memory::Fault::Scope("capture source changed");
                let (owner, tie) = base.sole_holder_of(&self.thread).filter(|(owner, tie)| {
                    owner.id == self.owner && tie.id == self.binding && tie.project == self.project
                        && tie.part == super::Part::Talks && tie.who.host.is_empty() && tie.is_active()
                        && owner.talks.agent == tie.who.agent
                }).ok_or_else(stale)?;
                let grant = owner.bound_folder(&self.project).ok_or_else(stale)?;
                if !owner.check_use("", std::path::Path::new(&grant.root)).is_ok_and(|place| place.project == self.project) {
                    return Err(stale());
                }
                let anchor = Anchor::check(&base, &self.owner, &self.project)?;
                let mut added = false;
                for note in notes {
                    if !self.permit.enabled() { return Err(stale()) }
                    // The stored line is also what the person reviews. Skip
                    // a quote if text normalization would alter their words.
                    if note.text() != note.quote() || ReaddGuard::new(book, &anchor).check(note.text()).is_err()
                        || crate::assistant_memory::source::recorded(book, &self.owner, &self.project, note.quote()).is_some() { continue }
                    let source = Source { host: String::new(), agent: tie.who.agent.clone(), thread: self.thread.clone(),
                        message: Some(note.message()), task: None, title: String::new(), at };
                    book.put_forward(&anchor, note.text(), Some(source), at)?;
                    added = true;
                }
                if !self.permit.enabled() { return Err(stale()) }
                Ok(added)
            }).map_err(|_| std::io::ErrorKind::WouldBlock)?;
            Ok(())
        });
        if let Ok(mut clock) = self.permit.0.activity.lock() && clock.last == last {
            if result.is_err() {
                clock.revisit = Some(now.saturating_add(600));
            } else if result.is_ok_and(|notes| notes.len() == 8) {
                clock.revisit = Some(now);
            }
        }
        changed
    }
}
