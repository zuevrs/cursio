//! The policy of the controller: the deny-by-default guard (`attended_guard`), asked before anything is pointed at or done in the person's window.
//!
//! The controller finds the element first and then asks its policy, with the request and, beside it, what only the host knows (`Host`): the Thread it authenticated, the
//! lease, the element that was found and, once the person has said yes to this one thing on the screen, the ticket of that yes. This adapter rebuilds the request in the guard's
//! words, tells the guard what is true (which Thread the person has open, which window it is, what the element is) and answers in the controller's codes. The guard's lease is
//! the controller's: it is granted as the person's yes to work is taken and it ends when the lease does, and a lease that the guard does not hold is no lease. Whatever the guard
//! cannot be told is refused.

use super::super::attended::{self, Adapter, Authority, Code, Controller, Event, Host, LeaseFacts, Response};
use super::super::attended_guard::{self as guard, Facts, Guard, Lookup, Reason, Verdict, WindowFacts};
use super::risk::{self, Risk};
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex, Weak};

/// What the host sees of the person's screen, which neither the request nor the controller can say. The guard asks it at every request.
pub trait Sight: Send + Sync {
    /// The Thread the person has open and in front of them, if they have one.
    fn selected(&self) -> Option<String>;

    /// Whether the window of the lease is the one in front of the person.
    fn foreground(&self) -> bool;
}

/// The guard, behind the controller's door for a policy.
pub struct GuardPolicy {
    sight: Arc<dyn Sight>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    guard: Guard,
    /// The lease that the guard was given, to be ended with the controller's.
    held: Option<Held>,
    /// The latest time that the guard was told, which is the controller's clock.
    now: u64,
}

struct Held {
    thread: String,
    lease: String,
    /// The app of the window, as the person's yes named it.
    app: String,
}

impl GuardPolicy {
    pub fn new(sight: Arc<dyn Sight>) -> Arc<GuardPolicy> {
        Arc::new(GuardPolicy { sight, inner: Mutex::new(Inner::default()) })
    }

    /// Joins the guard's lease to the controller's: what is lent to work is granted to the guard as it is taken, and what ends there ends here. A look-only lease is no
    /// right to work and the guard is given nothing for it. Call it before anything can be lent.
    pub fn attach(self: &Arc<Self>, controller: &Arc<Controller>) {
        let (policy, held_by) = (Arc::downgrade(self), Arc::downgrade(controller));
        controller.subscribe(move |event: &Event| {
            let (Some(policy), Some(controller)) = (Weak::upgrade(&policy), Weak::upgrade(&held_by)) else { return };
            policy.heard(&controller, event);
        });
    }

    fn heard(&self, controller: &Controller, event: &Event) {
        match event {
            // One lease is held at a time, so a lease that is lent means every earlier one is over.
            Event::Lent { thread, app, authority, expires_ms, .. } => {
                let facts = controller.lease_facts(thread);
                let mut inner = self.inner.locked();
                inner.end_held();
                if let (Authority::Do, Some(facts)) = (authority, facts) {
                    inner.grant(&facts, app, *expires_ms);
                }
            }
            Event::Ended { thread, .. } => {
                let mut inner = self.inner.locked();
                if inner.held.as_ref().is_some_and(|held| held.thread == *thread) {
                    inner.end_held();
                }
            }
            _ => {}
        }
    }

    fn decide(&self, request: &Value) -> Result<(), Response> {
        let Some(host) = Host::of(request) else {
            return Err(Response::no(Code::NotConnected, "the controller did not vouch for this request"));
        };
        let Some(lease) = host.lease.clone() else {
            return Err(Response::no(Code::NoLease, "there is no lease to work under"));
        };
        let asked = in_the_guards_words(request, &host, &lease);
        let approved = request.get(attended::HOST_KEY).and_then(|host| host.get("approval")).is_some_and(Value::is_string);
        let mut inner = self.inner.locked();
        let now = host.now_ms.max(inner.now);
        inner.now = now;
        let facts = self.facts(&inner, &host, &lease);
        let mut verdict = inner.guard.decide(&asked, &facts, now);
        if approved && matches!(verdict, Verdict::Deny(Reason::ApprovalNeeded)) {
            // The controller took the person's yes to this very request, and asking has just put exactly it as the guard's open question: the yes is for that one.
            if let Some(open) = inner.guard.pending(now) {
                if inner.guard.approve(open.id, guard::Channel::Screen, now).is_ok() {
                    verdict = inner.guard.decide(&asked, &facts, now);
                }
            }
        }
        match verdict {
            Verdict::Allow(permit) => inner.guard.execute(permit, &facts, now).map(|_| ()).map_err(|why| refusal(why, &inner, now)),
            Verdict::Deny(why) => Err(refusal(why, &inner, now)),
        }
    }

    fn facts(&self, inner: &Inner, host: &Host, lease: &LeaseFacts) -> Facts {
        // What the person's yes named is what is known of the window's app; a lease that the guard does not hold has no app, and the guard refuses it before it matters.
        let app = inner.held.as_ref().filter(|held| held.lease == lease.id).map_or("", |held| held.app.as_str());
        Facts {
            caller: if host.caller == attended::Caller::Agent { guard::Caller::Agent } else { guard::Caller::Bot },
            thread: Some(host.thread.clone()),
            selected: self.sight.selected(),
            window: Some(WindowFacts {
                id: lease.window.clone(),
                identity: lease.window.clone(),
                generation: lease.generation.clone(),
                frame: lease.frame.clone().unwrap_or_default(),
                foreground: self.sight.foreground(),
                prompt: names(app, PROMPTS),
                own: app.to_lowercase().contains("cursio"),
                protected: names(app, SECRETS),
            }),
            lookup: lookup(host.target.as_ref()),
            protected_input: false,
        }
    }
}

impl Adapter for GuardPolicy {
    fn handle(&self, request: &Value) -> Value {
        match self.decide(request) {
            Ok(()) => Response::yes("allowed").to_value(),
            Err(no) => no.to_value(),
        }
    }
}

impl Inner {
    fn grant(&mut self, facts: &LeaseFacts, app: &str, expires_ms: u64) {
        // The controller's clock at the moment of the yes: the lease has `left_ms` of it left, and it ends at `expires_ms`.
        let now = expires_ms.saturating_sub(facts.left_ms).max(self.now);
        self.now = now;
        let given = guard::Grant {
            lease: facts.id.clone(),
            thread: facts.thread.clone(),
            window: facts.window.clone(),
            identity: facts.window.clone(),
            ttl: facts.left_ms,
            clicked_at: now,
            channel: guard::Channel::Screen,
            caller: guard::Caller::Agent,
        };
        if self.guard.grant(given, now).is_ok() {
            self.held = Some(Held { thread: facts.thread.clone(), lease: facts.id.clone(), app: app.to_string() });
        }
    }

    fn end_held(&mut self) {
        let Some(held) = self.held.take() else { return };
        let facts = Facts { caller: guard::Caller::Agent, thread: Some(held.thread.clone()), ..Facts::default() };
        let stop = json!({ "v": 1, "op": "stop", "thread": held.thread, "lease": held.lease });
        let _ = self.guard.decide(&stop, &facts, self.now);
    }

    /// What the person is asked: the one thing, and why it needs their own yes.
    fn question(&self, now: u64) -> String {
        match self.guard.pending(now).map(|open| open.risk) {
            Some(guard::Risk::Send) => "this sends something and cannot be taken back".to_string(),
            Some(guard::Risk::Delete) => "this deletes something and cannot be taken back".to_string(),
            Some(guard::Risk::Permission) => "this allows something and cannot be taken back".to_string(),
            None => "this cannot be taken back".to_string(),
        }
    }
}

/// The request as the guard reads it: the keys of its version, with the Thread, the lease and the window as the controller holds them and not as the agent wrote them.
fn in_the_guards_words(request: &Value, host: &Host, lease: &LeaseFacts) -> Value {
    let mut out = Map::new();
    out.insert("v".to_string(), json!(1));
    out.insert("op".to_string(), request.get("op").cloned().unwrap_or(Value::Null));
    out.insert("thread".to_string(), json!(host.thread));
    out.insert("lease".to_string(), json!(lease.id));
    out.insert("window".to_string(), json!(lease.window));
    for key in ["generation", "frame", "selector", "action", "scope"] {
        if let Some(value) = request.get(key).filter(|value| !value.is_null()) {
            out.insert(key.to_string(), value.clone());
        }
    }
    Value::Object(out)
}

/// The one element that was found, as the guard is told of it. What the backend did not say is not read as safe: a missing word of `secure` is a secret.
fn lookup(target: Option<&Value>) -> Lookup {
    let Some(facts) = target else { return Lookup::Nothing };
    let text = |key: &str| facts.get(key).and_then(Value::as_str).unwrap_or_default();
    let flag = |key: &str, otherwise: bool| facts.get(key).and_then(Value::as_bool).unwrap_or(otherwise);
    let weight = risk::risk_of(text("role"), text("name")).map(|risk| match risk {
        Risk::Send => guard::Risk::Send,
        Risk::Delete => guard::Risk::Delete,
        Risk::Permission | Risk::Payment => guard::Risk::Permission,
    });
    Lookup::One(guard::Target { risk: weight, protected: flag("secure", true), reachable: flag("enabled", true) })
}

/// Apps whose windows hold what a person keeps secret: signing in, a password, a key. Nothing is looked at or done in them.
const SECRETS: &[&str] = &["securityagent", "keychain", "password", "bitwarden", "lastpass", "dashlane", "keepassxc", "enpass", "nordpass"];

/// Apps whose windows ask the person to allow something: anything pressed in them is a permission given, and is asked for each time.
const PROMPTS: &[&str] = &["usernotificationcenter", "universalaccessauthwarn", "coreservicesuiagent", "system settings", "system preferences", "installer"];

fn names(app: &str, list: &[&str]) -> bool {
    let app = app.to_lowercase();
    list.iter().any(|name| app.contains(name))
}

/// What the person is told and what the agent is told when the guard says no: the controller's code, and the guard's reason in plain words.
fn refusal(why: Reason, inner: &Inner, now: u64) -> Response {
    let code = match why {
        Reason::ApprovalNeeded => return Response::no(Code::NeedsApproval, inner.question(now)),
        Reason::AskRefused => Code::Denied,
        Reason::NoLease | Reason::LeaseMismatch => Code::NoLease,
        Reason::LeaseExpired => Code::Expired,
        Reason::LeaseEnded | Reason::LeaseRevoked | Reason::LeaseRetired => Code::Revoked,
        Reason::Paused | Reason::NotPaused | Reason::TooSoon | Reason::AwaitingAnswer => Code::Paused,
        Reason::OwnWindow => Code::OwnWindow,
        Reason::ProtectedInput => Code::Protected,
        Reason::TargetNotFound => Code::NotFound,
        Reason::AmbiguousTarget => Code::Ambiguous,
        Reason::WindowGone => Code::WindowGone,
        Reason::WrongWindow | Reason::AppChanged => Code::WrongWindow,
        Reason::StaleGeneration | Reason::StaleFrame | Reason::Missing(guard::Field::Generation | guard::Field::Frame) => Code::Stale,
        Reason::DisplayIsViewOnly => Code::ViewOnly,
        Reason::BotPreparesOnly => Code::BotPrepares,
        _ => Code::Denied,
    };
    Response::no(code, words_of(why))
}

fn words_of(why: Reason) -> String {
    match why {
        Reason::ThreadNotSelected => "the person has another Thread open: ask in the Thread and they will answer there".to_string(),
        Reason::NotForeground => "the window is not the one in front".to_string(),
        Reason::TargetCovered => "the element is out of reach: something is in front of it, or it is off".to_string(),
        Reason::ClockWentBack => "the clock went back: nothing is done until it has caught up".to_string(),
        Reason::ActionNotAllowed => "that kind of action is not one that may be asked for".to_string(),
        Reason::AskRefused => "the person said no to this a moment ago".to_string(),
        other => format!("the policy says no ({})", other.code().replace('_', " ")),
    }
}

#[cfg(test)]
mod tests;
