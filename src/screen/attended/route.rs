//! Showing is not doing: what a request is for, and what the person's window is told of it.
//!
//! A request is read once into an `Intent`, and the backend is asked what the intent says and nothing more: pointing at an element is a `show` that has no
//! action in it, working one is an `act` that has the one action. What happens is told as typed `Event`s (the strip, the highlight and the voice
//! listen to them), after the change has been made and with no lock held, so that a listener can ask the controller anything.

use super::lease::{Ended, Pause};
use super::{Action, Authority, Code, Op, Request, Scope};
use serde_json::Value;

/// What a request is for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Intent {
    /// To look: the tree of the window, and the element a selector finds in it.
    Look,
    /// To point at an element, and nothing else: it is highlighted, and no input is made.
    Point,
    /// To work an element with one action.
    Work(Action),
}

impl Intent {
    /// What `request` is for. Anything that has an action is work, and only an `act` has one (a request is not read otherwise).
    pub fn of(request: &Request) -> Intent {
        match (request.op, &request.action) {
            (Op::Act, Some(action)) => Intent::Work(action.clone()),
            (Op::Show, _) => Intent::Point,
            _ => Intent::Look,
        }
    }

    /// The op the backend is asked, which is the intent's and never the request's own word.
    pub fn op(&self) -> Op {
        match self {
            Intent::Look => Op::Preview,
            Intent::Point => Op::Show,
            Intent::Work(_) => Op::Act,
        }
    }

    /// The request as it goes to the backend: the keys of the intent, and no others. A look and a point carry no action.
    pub fn forward(&self, request: &Request) -> Request {
        Request {
            op: self.op(),
            action: match self {
                Intent::Work(action) => Some(action.clone()),
                Intent::Look | Intent::Point => None,
            },
            recipe: None,
            ..request.clone()
        }
    }
}

/// Where an element is, for the highlight: the backend's own numbers, in the display's points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    /// Whether `other` is the same place within half a point, which is the platform's own rounding, so that a window that did not move is never told as one that did. A number that is
    /// no number is no move either.
    pub fn is_same_place(&self, other: &Rect) -> bool {
        [(self.x, other.x), (self.y, other.y), (self.w, other.w), (self.h, other.h)].iter().all(|(was, now)| (was - now).abs() <= 0.5 || (was - now).is_nan())
    }
}

/// The element a request found, as the backend said it: what the person is told, and nothing the agent said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub role: String,
    pub name: String,
    /// A password or another field that is typed by hand.
    pub secure: bool,
    pub rect: Option<Rect>,
}

impl Target {
    /// The facts of an element (`evidence.target` of a backend's reply). Missing words are empty and a missing `secure` is not read as safe: it is read as secure.
    pub fn of(facts: &Value) -> Target {
        let text = |key: &str| facts.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
        let number = |rect: &Value, key: &str| rect.get(key).and_then(Value::as_f64).filter(|number| number.is_finite());
        let rect = facts.get("rect").and_then(|rect| {
            Some(Rect { x: number(rect, "x")?, y: number(rect, "y")?, w: number(rect, "w")?, h: number(rect, "h")? })
        });
        Target {
            role: text("role"),
            name: text("name"),
            secure: facts.get("secure").and_then(Value::as_bool).unwrap_or(true),
            rect,
        }
    }

    /// The element as the host rings it for a point: what the lookup named, with the place that the window says it drew its mark at (`facts` is `evidence.target` of the reply to the
    /// point, if there is one). The place is believed only when the reply is of the same element that was found and let through, of the same kind, the same name and the same
    /// secrecy; a reply of another element, or one that gives no place, takes the place away, and a reply that says nothing of an element leaves what the lookup named.
    pub fn marked_by(self, facts: Option<&Value>) -> Target {
        let Some(facts) = facts else { return self };
        let said = Target::of(facts);
        let same = said.role == self.role && said.name == self.name && said.secure == self.secure;
        Target { rect: if same { said.rect } else { None }, ..self }
    }
}

/// What the look at the window after a step came to, for the person: the agent is told the same four things (`evidence.result.status`) with the tree of that look, and the person is
/// shown these words and no tree. A step that the platform carried out is not yet a step that did something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// The window is not as it was before the step.
    Changed,
    /// The window is as it was: the step went out and may have done nothing.
    Unchanged,
    /// The window is not there any more, or is another one now.
    Gone,
    /// The window could not be seen after the step: nothing is known of what it came to.
    Unseen,
}

/// What happened to the person's window, as the host's own parts are told. Nothing typed is in one.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The person's yes was taken: `thread` may look at (or work) a window of `app` until `expires_ms`.
    Lent { thread: String, app: String, scope: Scope, authority: Authority, expires_ms: u64 },
    /// The agent looked at the window.
    Looked { thread: String },
    /// The agent points at an element. It is highlighted; nothing is touched. `frame` is the screen the point named, which is the one the highlight is drawn for.
    Pointed { thread: String, target: Target, frame: Option<String> },
    /// The agent worked an element: the one action that was done, by its kind, and what the look at the window after it came to (`None` where no look is made after a step).
    Worked { thread: String, target: Target, kind: &'static str, came: Option<Came> },
    /// The lease is held back; only the person lets it go on.
    Held { thread: String, why: Pause },
    /// The person let it go on.
    Resumed { thread: String },
    /// The lease is over.
    Ended { thread: String, why: Ended },
    /// A `show` or an `act` that was not done, and why. `frame` is the screen the request named, which is what a refusal that says the screen is not as it was seen is about: a
    /// request that names an older screen than the one a highlight was drawn for says nothing of that highlight.
    Refused { thread: String, op: Op, code: Code, reason: String, frame: Option<String> },
    /// The person is asked, on the screen, whether the agent may do this one thing: `kind` of action on `target`, and `why` the policy asks (its words, not
    /// the agent's). The answer is `Controller::approve(thread, id)` or `Controller::decline(thread, id)`; no text that would be typed is told here.
    Approval { thread: String, id: String, target: Target, kind: &'static str, why: String },
    /// The person said yes to the question `id`: the agent may ask again, once.
    Approved { thread: String, id: String },
    /// The person said no to the question `id`.
    Declined { thread: String, id: String },
    /// The question `id` is not asked any more: it ran out, the lease was held back or ended, or another question took its place.
    Withdrawn { thread: String, id: String },
}

impl Event {
    /// The Thread the event is of.
    pub fn thread(&self) -> &str {
        match self {
            Event::Lent { thread, .. }
            | Event::Looked { thread }
            | Event::Pointed { thread, .. }
            | Event::Worked { thread, .. }
            | Event::Held { thread, .. }
            | Event::Resumed { thread }
            | Event::Ended { thread, .. }
            | Event::Refused { thread, .. }
            | Event::Approval { thread, .. }
            | Event::Approved { thread, .. }
            | Event::Declined { thread, .. }
            | Event::Withdrawn { thread, .. } => thread,
        }
    }
}
