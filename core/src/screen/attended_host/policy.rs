//! The policy of the controller: the deny-by-default guard (`attended_guard`), asked before anything is pointed at or done in the person's window.
//!
//! The controller finds the element first and then asks its policy, with the request and, beside it, what only the host knows (`Host`): the Thread it authenticated, the
//! lease, the element that was found and, once the person has said yes to this one thing on the screen, the ticket of that yes. This adapter rebuilds the request in the guard's
//! words, tells the guard what is true (which Thread the person has open, which window it is, what the element is) and answers in the controller's codes. The guard's lease is
//! the controller's: it is granted as the person's yes to work is taken and it ends when the lease does, and a lease that the guard does not hold is no lease. Whatever the guard
//! cannot be told is refused.
//!
//! Looking and pointing are one thing and working is another, and what the person's yes was for is the lease's own word, not the request's: a lease to look is no right to work, a
//! display is only ever looked at, a lease that is held back does nothing, and a lease that this policy was not told of is not judged at all. The controller says all of it first;
//! it is said again here (`by_the_lease`), so that nothing done to a window rests on the controller having looked.
//!
//! The guard clears a step before the platform has made it. What the platform made of it comes back as the controller's word (`Adapter::delivered`), which the policy gives the guard for the one step
//! that it let through last: a step that was refused, dropped or never answered is not said, and the guard then keeps what it noted of a selection.

use super::super::attended::{self, Adapter, Authority, Code, Controller, Event, Host, LeaseFacts, Op, Response, Scope};
use super::super::attended_guard::{self as guard, Facts, Guard, Lookup, Reason, Verdict, WindowFacts};
use super::risk::{self, Risk};
use crate::unpoisoned::Locked as _;
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex, Weak};

/// What the host sees of the person's screen, which neither the request nor the controller can say. The guard asks it at every request.
pub trait Sight: Send + Sync {
    /// The Thread the person has open and in front of them, if they have one.
    fn selected(&self) -> Option<String>;

    /// The station has already blocked input while a hold reaches the controller.
    fn holding(&self) -> bool { false }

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
    controller: Weak<Controller>,
    /// The lease that the guard was given, to be ended with the controller's.
    held: Option<Held>,
    /// The lease that was lent last, whatever it allows: what the person's yes named is known of a window that is only looked at and pointed at, and not only of one that is worked.
    lent: Option<Lent>,
    /// The latest time that the guard was told, which is the controller's clock.
    now: u64,
    /// The step that was let through last and the Thread it was for, until the platform has said that it was done. Every decision begins by letting it go, so a step whose
    /// answer never came is never taken for the next one.
    cleared: Option<(String, guard::Cleared)>,
}

struct Held {
    thread: String,
    lease: String,
}

mod binding;
use binding::Lent;

impl GuardPolicy {
    pub fn new(sight: Arc<dyn Sight>) -> Arc<GuardPolicy> {
        Arc::new(GuardPolicy { sight, inner: Mutex::new(Inner::default()) })
    }

    /// Joins the guard's lease to the controller's: what is lent to work is granted to the guard as it is taken, and what ends there ends here. A look-only lease is no
    /// right to work and the guard is given nothing for it, but the policy is told which window it is, so that what is pointed at is held to the same rules. Call it before
    /// anything can be lent: a lease that this policy was not told of is not judged, and nothing is done under it.
    pub fn attach(self: &Arc<Self>, controller: &Arc<Controller>) {
        let (policy, held_by) = (Arc::downgrade(self), Arc::downgrade(controller));
        self.inner.locked().controller = held_by.clone();
        controller.subscribe(move |event: &Event| {
            let (Some(policy), Some(controller)) = (Weak::upgrade(&policy), Weak::upgrade(&held_by)) else { return };
            policy.heard(&controller, event);
        });
    }

    fn heard(&self, controller: &Controller, event: &Event) {
        match event {
            // One lease is held at a time, so a lease that is lent means every earlier one is over. What it allows is the lease's own word, as the controller holds it now.
            Event::Lent { thread, app, expires_ms, .. } => {
                let facts = controller.lease_facts(thread);
                let mut inner = self.inner.locked();
                inner.end_held();
                inner.lent = None;
                if let Some(facts) = facts && let Some(block_risk) = controller.blocks_risk(thread, &facts.id) {
                    inner.lend(&facts, app, *expires_ms, block_risk);
                }
            }
            // The controller invalidates its frame on hold and publishes Resumed only
            // after the platform checks the same window. Retiring the guard here
            // would leave a running controller unable to act for the rest of the lease.
            Event::Held { thread, .. } | Event::Resumed { thread } => {
                let Some(facts) = controller.lease_facts(thread) else { return };
                let mut inner = self.inner.locked();
                if inner.lent.as_ref().is_some_and(|lent| lent.covers(thread, &facts))
                    && facts.paused == matches!(event, Event::Held { .. })
                {
                    inner.cleared = None;
                    inner.guard.controller_pause(thread, &facts.id, facts.paused);
                }
            }
            Event::Ended { thread, .. } => {
                let mut inner = self.inner.locked();
                if inner.lent.as_ref().is_some_and(|lent| lent.thread == *thread) {
                    inner.lent = None;
                }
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
        inner.cleared = None;
        by_the_lease(request, &host.thread, &lease, &inner)?;
        let now = host.now_ms.max(inner.now);
        inner.now = now;
        let facts = self.facts(&inner, &host, &lease);
        if self.sight.holding() { return Err(Response::no(Code::Paused, "the lease is held back")); }
        let mut verdict = inner.guard.decide(&asked, &facts, now);
        if approved && matches!(verdict, Verdict::Deny(Reason::ApprovalNeeded)) {
            // The controller took the person's yes to this very request, and asking has just put exactly it as the guard's open question: the yes is for that one.
            if let Some(open) = inner.guard.pending(now) {
                if inner.guard.approve(open.id, guard::Channel::Screen, now).is_ok() {
                    verdict = inner.guard.decide(&asked, &facts, now);
                }
            }
        }
        let spends = weight_of(host.target.as_ref()) == Some(Risk::Payment);
        let result = match verdict {
            Verdict::Allow(permit) => {
                // A screen approval or a slow host lookup can span a takeover.
                let current = self.facts(&inner, &host, &lease);
                if self.sight.holding() { return Err(Response::no(Code::Paused, "the lease is held back")); }
                match inner.guard.execute(permit, &current, now) {
                    Ok(cleared) => {
                        inner.cleared = Some((host.thread.clone(), cleared));
                        Ok(())
                    }
                    Err(why) => Err(refusal(why, &inner, now, spends)),
                }
            }
            Verdict::Deny(why) => Err(refusal(why, &inner, now, spends)),
        };
        // A genuine loss discovered by the guard ends this grant on both
        // sides. Drop the policy lock before the controller publishes Ended.
        if inner.held.as_ref().is_some_and(|h| h.thread == host.thread && h.lease == lease.id)
            && inner.guard.holder(now).is_none() && let Some(controller) = inner.controller.upgrade()
        {
            drop(inner);
            controller.revoke_control(&host.thread, &lease.id);
        }
        result
    }

    fn facts(&self, inner: &Inner, host: &Host, lease: &LeaseFacts) -> Facts {
        // What the person's yes named is what is known of the window's app, for a lease to look as much as for one to work; a lease that this policy was not told of has none,
        // and `by_the_lease` refuses it before it matters.
        let app = inner.lent.as_ref().filter(|lent| lent.lease == lease.id).map_or("", |lent| lent.app.as_str());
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

    /// The platform did the step that was let through last. The guard is told of it only for the Thread that the step was let through for: a word for any other is no word for this step.
    fn delivered(&self, thread: &str) {
        let mut inner = self.inner.locked();
        if let Some((owner, cleared)) = inner.cleared.take()
            && owner == thread
        {
            inner.guard.delivered(cleared);
        }
    }
}

impl Inner {
    /// A lease was lent: which window it is, as the person's yes named it, is kept, and the guard is given the lease only when the lease itself is the right to work a window.
    /// A look is no right to work, and a display is only ever looked at, whatever else was said of the lease.
    fn lend(&mut self, facts: &LeaseFacts, app: &str, expires_ms: u64, block_risk: bool) {
        self.lent = Some(Lent::new(facts, app));
        if facts.authority == Authority::Do && facts.scope == Scope::Window {
            self.grant(facts, expires_ms, block_risk);
        }
    }

    fn grant(&mut self, facts: &LeaseFacts, expires_ms: u64, block_risk: bool) {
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
        if self.guard.grant_with_risk_block(given, now, block_risk).is_ok() {
            self.held = Some(Held { thread: facts.thread.clone(), lease: facts.id.clone() });
        }
    }

    fn end_held(&mut self) {
        let Some(held) = self.held.take() else { return };
        let facts = Facts { caller: guard::Caller::Agent, thread: Some(held.thread.clone()), ..Facts::default() };
        let stop = json!({ "v": 1, "op": "stop", "thread": held.thread, "lease": held.lease });
        let _ = self.guard.decide(&stop, &facts, self.now);
    }

    /// What the person is asked: the one thing, and why it needs their own yes. The guard knows three kinds and money is told as a kind of its own: it is the graver of what is allowed,
    /// and `spends` says that what the element does is to pay.
    fn question(&self, now: u64, spends: bool) -> String {
        match self.guard.pending(now).map(|open| open.risk) {
            Some(guard::Risk::Send) => "this sends something and cannot be taken back".to_string(),
            Some(guard::Risk::Delete) => "this deletes something and cannot be taken back".to_string(),
            Some(guard::Risk::Permission) if spends => "this spends money and cannot be taken back".to_string(),
            Some(guard::Risk::Permission) => "this allows something and cannot be taken back".to_string(),
            None => "this cannot be taken back".to_string(),
        }
    }
}

/// The request as the guard reads it: the keys of its version, with the Thread, the lease, the window and what the lease is for as the controller holds them and not as the agent
/// wrote them.
fn in_the_guards_words(request: &Value, host: &Host, lease: &LeaseFacts) -> Value {
    let mut out = Map::new();
    out.insert("v".to_string(), json!(1));
    out.insert("op".to_string(), request.get("op").cloned().unwrap_or(Value::Null));
    out.insert("thread".to_string(), json!(host.thread));
    out.insert("lease".to_string(), json!(lease.id));
    out.insert("window".to_string(), json!(lease.window));
    out.insert("scope".to_string(), json!(lease.scope.word()));
    for key in ["generation", "frame", "selector", "action"] {
        if let Some(value) = request.get(key).filter(|value| !value.is_null()) {
            out.insert(key.to_string(), value.clone());
        }
    }
    Value::Object(out)
}

/// What the lease itself allows, held against the request before the guard is asked. The agent's words are claims and the lease is what the host knows: what it is for (a window or a
/// display), whether it is held back, whether it is for looking or for work, and whether it is one that this policy was told of, which is how it knows the window's app.
fn by_the_lease(request: &Value, thread: &str, lease: &LeaseFacts, inner: &Inner) -> Result<(), Response> {
    let Some(op) = request.get("op").and_then(Value::as_str).and_then(Op::parse) else { return Ok(()) };
    // Holding, stopping and going on are the lease's own business and the guard has its own rules for them.
    if !matches!(op, Op::Preview | Op::Show | Op::Act | Op::Replay) {
        return Ok(());
    }
    if inner.lent.as_ref().is_none_or(|lent| !lent.covers(thread, lease)) {
        return Err(Response::no(Code::NoLease, "the host has no record of that lease: ask the person to lend the window again"));
    }
    let claimed = match request.get("scope") {
        None | Some(Value::Null) => Some(Scope::Window),
        Some(Value::String(word)) => Scope::parse(word),
        Some(_) => None,
    };
    if claimed != Some(lease.scope) {
        return Err(Response::no(Code::WrongWindow, format!("the lease is for a {}", lease.scope.word())));
    }
    let moves = matches!(op, Op::Show | Op::Act | Op::Replay);
    if moves && lease.paused {
        return Err(Response::no(Code::Paused, "the lease is held back: the person lets it go on"));
    }
    if moves && lease.scope == Scope::Display {
        return Err(Response::no(Code::ViewOnly, "a display is looked at, and nothing else is done to it"));
    }
    if matches!(op, Op::Act | Op::Replay) && lease.authority != Authority::Do {
        return Err(Response::no(Code::ViewOnly, "the person lent this window for looking, not for working"));
    }
    Ok(())
}

/// What pressing the element that was found cannot take back, if it is something that cannot be: the host's word, which tells money from the rest.
fn weight_of(target: Option<&Value>) -> Option<Risk> {
    let facts = target?;
    let text = |key: &str| facts.get(key).and_then(Value::as_str).unwrap_or_default();
    risk::risk_of(text("role"), text("name"))
}

/// The one element that was found, as the guard is told of it. What the backend did not say is not read as safe: a missing word of `secure` is a secret.
fn lookup(target: Option<&Value>) -> Lookup {
    let Some(facts) = target else { return Lookup::Nothing };
    let flag = |key: &str, otherwise: bool| facts.get(key).and_then(Value::as_bool).unwrap_or(otherwise);
    let weight = weight_of(target).map(|risk| match risk {
        Risk::Send => guard::Risk::Send,
        Risk::Delete => guard::Risk::Delete,
        Risk::Permission | Risk::Payment => guard::Risk::Permission,
    });
    Lookup::One(guard::Target { risk: weight, protected: flag("secure", true), reachable: flag("enabled", false) })
}

/// Apps whose windows hold what a person keeps secret: signing in, a password, a key. Nothing is pointed at or done in them, under a lease to look as under one to work. The system
/// names its own apps in the person's language, so the Russian names stand beside the English ones, each cut before the letter that the system may write in two ways.
const SECRETS: &[&str] = &[
    "securityagent",
    "keychain",
    "password",
    "bitwarden",
    "lastpass",
    "dashlane",
    "keepassxc",
    "enpass",
    "nordpass",
    "связка ключ",
    "парол",
];

/// Apps whose windows ask the person to allow something: anything pressed in them is a permission given, and is asked for each time.
const PROMPTS: &[&str] = &[
    "usernotificationcenter",
    "universalaccessauthwarn",
    "coreservicesuiagent",
    "system settings",
    "system preferences",
    "installer",
    "системные настро",
    "установщик",
];

fn names(app: &str, list: &[&str]) -> bool {
    let app = app.to_lowercase();
    list.iter().any(|name| app.contains(name))
}

/// What the person is told and what the agent is told when the guard says no: the controller's code, and the guard's reason in plain words. `spends` is whether the element that
/// was found pays, for the words of the question.
fn refusal(why: Reason, inner: &Inner, now: u64, spends: bool) -> Response {
    let code = match why {
        Reason::ApprovalNeeded => return Response::no(Code::NeedsApproval, inner.question(now, spends)),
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
        Reason::OwnWindow => crate::screen::OWN_WINDOW_REFUSAL.to_string(),
        Reason::ProtectedInput => "this holds a secret: the person works it by hand, and the Thread is the place to ask them".to_string(),
        Reason::StaleGeneration | Reason::StaleFrame => "the screen is not as it was seen: look again".to_string(),
        Reason::WrongWindow | Reason::AppChanged => "that is not the window the person lent".to_string(),
        Reason::DisplayIsViewOnly => "a display is looked at, and nothing else is done to it".to_string(),
        other => format!("the policy says no ({})", other.code().replace('_', " ")),
    }
}

#[cfg(test)]
mod tests;

#[cfg(any(test, target_os = "macos"))]
pub mod calm;
