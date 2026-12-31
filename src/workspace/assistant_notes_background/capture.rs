//! One instance per open assistant and account. A worker keeps a permit for
//! this activation only. Switching off and on cannot revive an earlier scan.
#![cfg(feature = "gui")]

use crate::assistant_memory::global_index::GlobalMemoryIndex;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use crate::assistant_memory::capture::COOLDOWN_SECONDS;

// The worker reports its next deadline to the normal trigger tick. No
// transcript or window reference is retained while waiting for silence.
#[derive(Default)]
struct Activity {
    through: Option<u32>,
    revisit: Option<u64>,
}

impl Activity {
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
    settled: std::collections::BTreeMap<u32, u64>,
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
            self.settled.clear();
        }
    }

    /// Live footers usually have no provider timestamp. In that case keep
    /// the first tick that observed settlement, including across retries.
    pub(crate) fn settled_ms(&mut self, number: u32, told: Option<u64>, now: u64) -> u64 {
        *self.settled.entry(number).or_insert_with(|| told.unwrap_or(now).min(now))
    }

    pub(crate) fn permit(&mut self, now: u64) -> Option<CapturePermit> {
        let active = self.active.as_ref()?;
        let mut activity = active.activity.lock().ok()?;
        if activity.due(now) { self.observed = None; }
        if let Some(through) = activity.through.take() {
            self.through = self.through.max(Some(through));
            self.settled.retain(|number, _| *number > through);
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
        let mut state = CaptureState::default();
        state.set_enabled(true);
        assert_eq!(state.settled_ms(3, Some(10_000), 11_000), 10_000);
        assert_eq!(state.settled_ms(4, None, 111_000), 111_000);
        assert_eq!(state.settled_ms(4, None, 231_000), 111_000);
        let permit = state.permit(111_000).unwrap();
        permit.0.activity.lock().unwrap().revisit = Some(231_000);
        state.observed = Some((0, 4));
        state.permit(230_999).unwrap();
        assert!(state.observed.is_some());
        state.permit(231_000).unwrap();
        assert!(state.observed.is_none());
        state.observed = Some((0, 4));
        state.permit(232_000).unwrap();
        assert!(state.observed.is_some());
    }

    #[test]
    fn idle_capture_queues_only_grounded_notes_and_honours_a_dismissal() {
        use crate::assistant_memory::{record::State, store::Memory};
        use crate::assistants::{binding::Identity, opening};
        use crate::testkit::assistants as made;
        let home = crate::testkit::scratch::fresh("capture-review");
        let store = made::store_at(&made::place("capture-review"));
        let root = crate::os_fs::canonical(&home).unwrap();
        let owner = store.create(made::of_project("Mira", &root.to_string_lossy())).unwrap();
        let place = store.clear(&owner, "", &root).unwrap();
        let who = Identity { agent: "claude".into(), ..Default::default() };
        let binding = opening::remember(&store, &owner, &place, &who, "local-turns").unwrap();
        let memory = Memory::at(home.join("notes.json"));
        let cursor = CaptureCursor::new(&home.join("cursor"), &binding, "local-turns");
        let mut state = CaptureState::default();
        state.set_enabled(true);
        let batch = |permit, turns| Batch { owner: owner.clone(), project: place.project.clone(), binding: binding.clone(),
            thread: "local-turns".into(), permit, turns };
        let turns = vec![(1, "Check the build".into(), false, 1000), (2, "We use Rust. Look at this.".into(), false, 3000),
            (3, "Looks good".into(), false, 9000)];
        let permit = state.permit(9000).unwrap();
        assert!(!batch(permit.clone(), turns.clone()).review(&store, &memory, 9000, &cursor));
        assert_eq!(permit.0.activity.lock().unwrap().revisit, Some(129000));
        assert!(batch(state.permit(129000).unwrap(), turns).review(&store, &memory, 129000, &cursor));
        let book = memory.read();
        let [note] = book.all() else { panic!("one proposal") };
        assert_eq!(note.state, State::Proposed);
        assert_eq!(note.text, "We use Rust.");
        let source = note.source.as_ref().unwrap();
        assert_eq!((source.message, source.at), (Some(2), 3));
        memory.change(|book, _| book.remove(&note.id, note.revision)).unwrap();
        let next = vec![(4, "WE USE RUST!".into(), false, 730000), (5, "Never store token=example".into(), false, 731000),
            (6, "Check this".into(), false, 732000), (7, "Thanks".into(), false, 733000)];
        assert!(!batch(state.permit(853000).unwrap(), next).review(&store, &memory, 853000, &cursor));
        assert!(memory.read().all().is_empty());
    }

    #[test]
    fn cancelled_work_stays_cancelled_after_reenable_or_close() {
        let mut state = CaptureState::default();
        assert!(!state.enabled());
        state.set_enabled(true);
        let first = state.permit(0).unwrap();
        state.set_enabled(false);
        state.set_enabled(true);
        assert!(!first.enabled());
        let next = state.permit(0).unwrap();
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
    pub turns: Vec<(u32, String, bool, u64)>,
    pub permit: CapturePermit,
}

impl Batch {
    pub(crate) fn settle(self, people: &crate::assistants::store::Store, memory: &crate::assistant_memory::store::Memory, now: u64) -> bool {
        let cursor = CaptureCursor::new(&crate::config::data_dir().join("assistant-capture"), &self.binding, &self.thread);
        self.review(people, memory, now, &cursor)
    }

    fn review(self, people: &crate::assistants::store::Store, memory: &crate::assistant_memory::store::Memory,
        now: u64, cursor: &CaptureCursor) -> bool
    {
        let (turns, times): (Vec<_>, Vec<_>) = self.turns.iter().map(|&(message, ref text, declined, at)|
            (UserTurn { message, text, declined }, at)).unzip();
        let last_activity_ms = times.iter().copied().max().unwrap_or(now);
        let window = CaptureWindow { turns: &turns, last_activity_ms, now_ms: now, running: false };
        let mut changed = false;
        let result = cursor.review_settled(window, &times, || self.permit.enabled(), |notes| {
            changed = memory.change(|book, at| {
                let base = people.inspect();
                let stale = || crate::assistant_memory::Fault::Scope("capture source changed");
                let (owner, tie) = base.sole_holder_of(&self.thread).filter(|(owner, tie)| {
                    owner.id == self.owner && tie.id == self.binding && tie.project == self.project
                        && tie.part == super::Part::Talks && tie.who.host.is_empty() && tie.is_active()
                        && owner.thread_seat(tie).is_some_and(|seat| seat.agent == tie.who.agent)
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
                    let index = turns.binary_search_by_key(&note.message(), |turn| turn.message).map_err(|_| stale())?;
                    let source = Source { host: String::new(), agent: tie.who.agent.clone(), thread: self.thread.clone(),
                        message: Some(note.message()), task: None, title: String::new(), at: times[index] / 1000 };
                    book.put_forward(&anchor, note.text(), Some(source), at)?;
                    added = true;
                }
                if !self.permit.enabled() { return Err(stale()) }
                Ok(added)
            }).map_err(|_| std::io::ErrorKind::WouldBlock)?;
            Ok(())
        });
        if let Ok(mut clock) = self.permit.0.activity.lock() {
            let next = match result {
                Ok(pass) => {
                    clock.through = clock.through.max(pass.through);
                    pass.revisit_ms
                }
                Err(_) => Some(now.saturating_add(COOLDOWN_SECONDS * 1000)),
            };
            if let Some(at) = next { clock.revisit = Some(clock.revisit.unwrap_or(at).min(at)); }
        }
        changed
    }
}
