//! The person's separate yes for a risky action: asked on the screen, fresh, for exactly one thing, used once.
//!
//! The policy says which actions are risky (it answers `needs_approval`); the controller only keeps the person's answer. An approval is for one element, one action
//! and one sight of the screen of one lease: another element, another text, another frame or another lease finds none. It is spent when the policy has taken
//! it, runs out after a minute, and is gone when the lease is held back, ends, or is given to another Thread. A "no" stands for as long as the screen is as it was.
//! Nothing here is written to disk, and no typed text is told to anybody.

use super::route::{Event, Target};
use super::state::Asking;
use super::{Action, Request};

/// How long a question stays open, and how long a yes stays good.
pub const APPROVAL_MS: u64 = 60_000;

/// What a request would do, kept to be compared; whatever may have been typed in it is not shown by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Fingerprint(String);

impl std::fmt::Debug for Fingerprint {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Fingerprint(..)")
    }
}

/// What is asked of the person, until they answer.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Pending {
    pub id: String,
    pub lease: String,
    pub frame: String,
    pub fingerprint: Fingerprint,
    pub expires_ms: u64,
    /// What the person is shown.
    pub asking: Asking,
}

/// A yes, waiting for the agent to ask again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Ticket {
    pub id: String,
    pub lease: String,
    pub frame: String,
    pub fingerprint: Fingerprint,
    pub expires_ms: u64,
}

/// A no, standing while the screen is as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Declined {
    pub lease: String,
    pub frame: String,
    pub fingerprint: Fingerprint,
}

/// The one question, the one yes and the one no that the desk can hold.
#[derive(Debug, Default)]
pub(super) struct Slate {
    pub pending: Option<Pending>,
    pub ticket: Option<Ticket>,
    pub declined: Option<Declined>,
}

/// What a request would do, as one string: the element, the action and its text. Two requests that would do the same are equal; it is kept in memory for a minute at
/// the most, and never told to anybody.
///
/// The element is what the person was shown, so it is told by what it is and not only by how the agent pointed: a reference points at a place in a tree, and a tree
/// that was laid out again points it at another element. The kind and the name of the element found now are part of the string, so that a yes to one thing is never
/// spent on another that stands where it stood.
pub(super) fn fingerprint(request: &Request, target: &Target) -> Fingerprint {
    let selector = request.selector.as_ref().map(|selector| selector.to_value().to_string()).unwrap_or_default();
    let action = request.action.as_ref().map(Action::to_value).map(|action| action.to_string()).unwrap_or_default();
    // A kind or a name can hold a line break, and so each is written with its length: two elements never come out as one string.
    let (role, name) = (&target.role, &target.name);
    Fingerprint(format!("{selector}\n{action}\n{}:{role}\n{}:{name}", role.len(), name.len()))
}

/// Whether the element can be told from another: a yes can only be given to what has a kind or a name. What was not told either way is not read as the one that was
/// shown, and nothing that needs a yes is done to it.
pub(super) fn is_told_apart(target: &Target) -> bool {
    !(target.role.is_empty() && target.name.is_empty())
}

impl Slate {
    /// Drops what has run out, and says which question is no longer asked.
    pub fn expire(&mut self, now_ms: u64, thread: &str, told: &mut Vec<Event>) {
        if self.pending.as_ref().is_some_and(|pending| now_ms >= pending.expires_ms) {
            self.withdraw(thread, told);
        }
        if self.ticket.as_ref().is_some_and(|ticket| now_ms >= ticket.expires_ms) {
            self.ticket = None;
        }
    }

    /// Takes the question back, so that nobody answers a question that is not asked any more.
    pub fn withdraw(&mut self, thread: &str, told: &mut Vec<Event>) {
        if let Some(pending) = self.pending.take() {
            told.push(Event::Withdrawn { thread: thread.to_string(), id: pending.id });
        }
    }

    /// Everything of the person's answers that the lease's own change makes void.
    pub fn clear(&mut self, thread: &str, told: &mut Vec<Event>) {
        self.withdraw(thread, told);
        self.ticket = None;
        self.declined = None;
    }
}

/// What the person is asked, in the words of the event: the element, the kind of action, and why the policy asks. Nothing typed.
pub(super) fn question(thread: &str, asking: &Asking) -> Event {
    Event::Approval {
        thread: thread.to_string(),
        id: asking.id.clone(),
        target: asking.target.clone(),
        kind: asking.kind,
        why: asking.why.clone(),
    }
}
