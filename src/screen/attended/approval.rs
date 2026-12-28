//! The person's separate yes for a risky action: asked on the screen, fresh, for exactly one thing, used once.
//!
//! The policy says which actions are risky (it answers `needs_approval`); the controller only keeps the person's answer. An approval is for one element in one place,
//! one action, the thing that the policy said it does and one sight of the screen of one lease: another element, another place, another text, other words, another
//! frame or another lease finds none. It is spent when the policy has taken it, runs out after a minute, and is gone when the lease is held back, ends, or is given
//! to another Thread, or when the person says no to it before it is spent. A question that is still open is taken back as soon as the agent has seen another screen
//! than the one it was asked of, because nobody can say yes to it any more; a yes that was given is kept for a layout that comes back. A "no" stands for as long as the
//! screen is as it was.
//! Nothing here is written to disk, and no typed text is told to anybody.

use super::route::{Event, Target};
use super::state::Asking;
use super::{Action, Request};

/// How long a question stays open, and how long a yes stays good.
pub const APPROVAL_MS: u64 = 60_000;

/// What a request would do, kept to be compared; whatever may have been typed in it is not shown by `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Fingerprint(String);

// Separate namespace. A suggested action must never spend a policy ticket
// or authorize an unrelated renewal, even on an identical screen.
pub(super) fn suggestion(id: &str) -> Fingerprint {
    Fingerprint(format!("suggestion:{id}"))
}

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
    pub review: super::Review,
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

/// What a request would do, as one string: the element, the action and its text, and the words in which the policy asked. Two requests that would do the same are
/// equal; it is kept in memory for a minute at the most, and never told to anybody.
///
/// The element is what the person was shown, so it is told by what it is and not only by how the agent pointed: a reference points at a place in a tree, and a tree
/// that was laid out again points it at another element. The kind, the name and the place of the element found now are part of the string, so that a yes to one
/// thing is never spent on another that stands where it stood, or on one of the same kind and name that stands where it was not. A place that the backend did not
/// say is no place, and the same as another that it did not say: only what can be told to differ is told apart.
///
/// The words are what the person was told the thing does ("this sends something", "this deletes something"): a yes is for that, and when the policy asks for the
/// same thing in other words, because it is a graver thing now, it is another question.
pub(super) fn fingerprint(request: &Request, target: &Target, words: &str) -> Fingerprint {
    let selector = request.selector.as_ref().map(|selector| selector.to_value().to_string()).unwrap_or_default();
    let action = request.action.as_ref().map(Action::to_value).map(|action| action.to_string()).unwrap_or_default();
    // A kind, a name or the words can hold a line break, and so each is written with its length: two elements never come out as one string.
    let (role, name) = (&target.role, &target.name);
    // To a whole point: a place that the backend gives a hair apart on two looks is the same place.
    let place = target.rect.map_or_else(
        || "-".to_string(),
        |rect| format!("{}:{}:{}:{}", rect.x.round() as i64, rect.y.round() as i64, rect.w.round() as i64, rect.h.round() as i64),
    );
    // A control can become protected without changing its label or position.
    Fingerprint(format!("{selector}\n{action}\n{}:{role}\n{}:{name}\n{place}\n{}\n{}:{words}", role.len(), name.len(), target.secure, words.len()))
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
