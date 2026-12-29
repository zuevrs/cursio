//! What a Thread's strip shows, as one value: the view draws it and keeps nothing else.
//!
//! The strip (and the highlight, and the voice) can be built after the lease was given, so what it shows cannot only be what it was told since it was built: `Controller::state`
//! is what the host holds now, and `State::apply` takes the events that come after. Both give the same state, so a view that is built late and one that was there from
//! the start draw the same strip. Only what the person would read is in it; no typed text, and no place on the screen.

use super::lease::{Ended, Pause};
use super::route::{Event, Target};
use super::{Authority, Code, Op, Scope};

/// The window that is lent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lent {
    pub app: String,
    pub scope: Scope,
    pub authority: Authority,
    pub expires_ms: u64,
    /// Why it is held back, if it is: the agent may not go on until the person says so.
    pub held: Option<Pause>,
}

/// What the person is asked, on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Asking {
    pub id: String,
    pub target: Target,
    pub kind: &'static str,
    pub why: String,
}

/// What the agent did last, for the line that says it.
#[derive(Clone, Debug, PartialEq)]
pub enum Doing {
    Looked,
    Pointed(Target),
    Worked { kind: &'static str, target: Target },
    Refused { op: Op, code: Code, reason: String },
}

/// The strip of one Thread.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub thread: String,
    /// The window lent to this Thread, while it is lent.
    pub lent: Option<Lent>,
    /// How its last lease ended, until another is lent: a stop is said clearly, and the agent is not let go on from it.
    pub ended: Option<Ended>,
    pub asking: Option<Asking>,
    pub review: Option<super::Review>,
    /// What it did last. Events say it; `Controller::state` does not know it.
    pub last: Option<Doing>,
}

impl State {
    pub fn new(thread: &str) -> State {
        State { thread: thread.to_string(), lent: None, ended: None, asking: None, review: None, last: None }
    }

    /// Takes one event into the state. What is of another Thread changes nothing.
    pub fn apply(&mut self, event: &Event) {
        if event.thread() != self.thread {
            return;
        }
        match event {
            Event::Lent { app, scope, authority, expires_ms, .. } => {
                *self = State {
                    lent: Some(Lent { app: app.clone(), scope: *scope, authority: *authority, expires_ms: *expires_ms, held: None }),
                    ..State::new(&self.thread)
                };
            }
            Event::Looked { .. } => self.last = Some(Doing::Looked),
            Event::Pointed { target, .. } => self.last = Some(Doing::Pointed(target.clone())),
            Event::Worked { kind, target, .. } => self.last = Some(Doing::Worked { kind, target: target.clone() }),
            Event::Held { why, .. } => {
                if let Some(lent) = self.lent.as_mut() {
                    lent.held = Some(*why);
                }
                self.review = None;
                self.asking = None;
            }
            Event::Resumed { .. } => {
                if let Some(lent) = self.lent.as_mut() {
                    lent.held = None;
                }
            }
            Event::Ended { why, .. } => {
                self.lent = None;
                self.review = None;
                self.asking = None;
                self.ended = Some(*why);
            }
            Event::Refused { op, code, reason, .. } => self.last = Some(Doing::Refused { op: *op, code: *code, reason: reason.clone() }),
            Event::Approval { id, target, kind, why, .. } => {
                self.review = None;
                self.asking = Some(Asking { id: id.clone(), target: target.clone(), kind, why: why.clone() });
            }
            Event::Approved { id, .. } | Event::Declined { id, .. } | Event::Withdrawn { id, .. } => {
                if self.asking.as_ref().is_some_and(|asking| asking.id == *id) {
                    self.review = None;
                    self.asking = None;
                }
            }
        }
    }
}
