//! A door to the tasks that has no store behind it, for the tests of what is drawn and gone to by it (`palette/task_look_tests.rs`, `workspace/rules_tests/palette_tasks_tests.rs`): it says what it was
//! told to say, notes what it was asked, and its stamp moves when a test moves it, as the stamp of the real door does when an assistant is let go of.

use super::hit::{Executor, Found, Gone, Hit, Owner, Part, Place, Source};
use super::port::Tasks;
use crate::session_index::Index;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// The stamp that a look says it judged by when the rights were another's for a moment in the middle of it: one that no state of the stand-in has.
const OTHER_RIGHTS: u64 = 1_000;

struct State {
    stamp: u64,
    found: Found,
    /// What the looks find from the next one on, once the one that is going on has been given what is found now: the rights change in the middle of it.
    during: Option<Found>,
    /// What the next look is given, though the rights it was made under were another's for a moment in the middle of it and are as they were again before it ends.
    flicker: Option<Found>,
    opened: Result<Source, Gone>,
    asked: Vec<String>,
    opens: Vec<String>,
}

/// What a test holds of the door that the window was given.
pub struct StandIn {
    state: Mutex<State>,
}

impl StandIn {
    /// A door whose looks find `hits` (and nothing else is said), and whose hits are gone to nowhere.
    pub fn new(hits: Vec<Hit>) -> Arc<StandIn> {
        let found = Found { hits, ..Found::default() };
        Arc::new(StandIn { state: Mutex::new(State { stamp: 1, found, during: None, flicker: None, opened: Ok(Source::Nowhere), asked: Vec::new(), opens: Vec::new() }) })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// What the looks find from now on, with the rights as they were.
    pub fn finds(&self, found: Found) {
        self.state().found = found;
    }

    /// What may be looked at changed (an assistant was let go of): the looks find `found` from now on, and the stamp moves.
    pub fn changes_to(&self, found: Found) {
        let mut state = self.state();
        state.found = found;
        state.stamp += 1;
    }

    /// What may be looked at changes while the next look is going on: that look is given what is found now, the stamp moves before it ends, and the looks after it find `found`.
    pub fn changes_during_the_next_look(&self, found: Found) {
        self.state().during = Some(found);
    }

    /// What may be looked at is another's for a moment while the next look is going on (an account turned and turned back): that look is given `found`, and the stamp is the same on both sides of it as it was.
    pub fn flickers_during_the_next_look(&self, found: Found) {
        self.state().flicker = Some(found);
    }

    /// Where a hit is gone to, or why not, from now on.
    pub fn opens_as(&self, opened: Result<Source, Gone>) {
        self.state().opened = opened;
    }

    /// What every look was asked for, in order.
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    /// The tasks that were asked to be gone to, in order.
    pub fn opens(&self) -> Vec<String> {
        self.state().opens.clone()
    }
}

impl Tasks for StandIn {
    fn find(&self, typed: &str, _index: Option<&Index>, _stop: &AtomicBool) -> Found {
        let mut state = self.state();
        state.asked.push(typed.to_string());
        // A look says which rights it judged by: those as they are as it begins, which the stamp of the same read is.
        let mut said = Found { stamp: Some(state.stamp), ..state.found.clone() };
        if let Some(next) = state.during.take() {
            state.found = next;
            state.stamp += 1;
        }
        if let Some(other) = state.flicker.take() {
            said = Found { stamp: Some(state.stamp + OTHER_RIGHTS), ..other };
        }
        said
    }

    fn open(&self, hit: &Hit) -> Result<Source, Gone> {
        let mut state = self.state();
        state.opens.push(hit.task.clone());
        state.opened.clone()
    }

    fn stamp(&self) -> u64 {
        self.state().stamp
    }
}

/// A hit of the task `task`, that says `sentence` in its `part`: given by the personal assistant Helper to Claude Code in the project api, and gone to nowhere.
pub fn hit(task: &str, sentence: &str, part: Part) -> Hit {
    Hit {
        task: task.to_string(),
        owner: Owner { id: "asst-1".to_string(), name: "Helper".to_string(), personal: true, own_project: None, computer: String::new(), clash: false },
        project: Place { id: "proj-1".to_string(), root: "/work/api".to_string(), name: "api".to_string(), parent: "work".to_string(), computer: String::new(), clash: false },
        executor: Executor { agent: "claude".to_string(), name: "Claude Code".to_string(), model: None },
        part,
        who: None,
        sentence: sentence.to_string(),
        marks: Vec::new(),
        at: 1_700_000_000,
        source: Source::Nowhere,
        words: None,
    }
}
