//! A replay: the steps of a task done again against the screen as it is now, each found afresh and each as much a request as if the agent had made it.
//!
//! After a code fix and a fresh build the window is another one: the old lease went with it, and the person lends the new window before anything is done. A replay
//! then walks the steps; for each one it looks at the window (a new frame), finds the element by what it is (never by a reference of an older frame, never by a
//! place), and works it through the same checks as any `act`: the lease, the policy, a risky step's question to the person, the person's hands. So a step that the
//! screen no longer has, or finds twice, stops the replay where it is, and so does a hand on the mouse. What was done and what was not is said.

use super::{Action, Asker, Caller, Code, Controller, Event, Lease, Op, Refusal, Request, Response, Target, WorkSource, not_connected};
use super::super::{Selector, Step};
use crate::unpoisoned::Locked as _;
use serde_json::json;

impl Lease {
    /// Some backends also identify the app on each look. A matching frame never overrides conflicting ownership.
    pub(super) fn replay_changed_app(&self, reply: &Response) -> bool {
        if self.replaying.is_none() {
            return false;
        }
        // Reconciliation stamps the lease on a preview. Reject conflicting
        // backend identity before a matching frame can be used for an act.
        if reply.window.as_ref().is_some_and(|id| id != &self.window)
            || reply.lease.as_ref().is_some_and(|id| id != &self.id)
        {
            return true;
        }
        let Some(window) = reply.evidence.as_ref().and_then(|facts| facts.get("window")) else { return false };
        window.get("app").is_some_and(|app| app != &self.app)
            || window.get("bundle").is_some_and(|bundle| bundle.as_str() != self.bundle.as_deref())
    }
}

impl Controller {
    /// Record the resolved control, never a frame reference or an ordinal in a list that may be sorted again.
    pub(super) fn keep_step(&self, lease: &Lease, selector: &Selector, target: &Target, action: &Action) {
        let mut desk = self.desk.locked();
        let Some(live) = desk.lease.as_mut().filter(|live| live.id == lease.id) else { return };
        live.replay_from = 0;
        let recipe = desk.recipes.entry(lease.thread.clone()).or_default();
        let origin = (lease.app.clone(), lease.bundle.clone());
        if recipe.origin.as_ref() != Some(&origin) {
            // A new demonstration in another app starts a separate task, even in the same Thread.
            *recipe = Default::default();
            recipe.origin = Some(origin);
        }
        let named = !target.role.trim().is_empty() && !target.name.trim().is_empty();
        recipe.keep(named.then(|| Step {
            selector: Selector {
                role: Some(target.role.clone()),
                name: Some(target.name.clone()),
                within: selector.within.clone(),
                ..Selector::default()
            },
            action: action.clone(),
        }));
    }

    /// Check the recording and reserve its exact grant together. Each preview and act still vets the grant independently.
    fn begin_replay(&self, asker: &Asker, request: &Request) -> Result<(Vec<Step>, usize), Refusal> {
        let (held, epoch, _) = self.vet(asker, request, self.now())?;
        let mut guard = self.desk.locked();
        let desk = &mut *guard;
        let Some(live) = desk.lease.as_mut().filter(|live| live.id == held.id && desk.epoch == epoch) else {
            return Err(Refusal::new(Code::Stale, "the window changed before replay"));
        };
        if live.replaying.is_some() || desk.acting == Some(desk.epoch) {
            return Err(Refusal::new(Code::Busy, "the window is already in use"));
        }
        let (steps, start) = if let Some(steps) = &request.recipe {
            (steps.clone(), 0)
        } else {
            let Some(recipe) = desk.recipes.get(&asker.thread) else {
                return Err(Refusal::new(Code::NotFound, "nothing was done in this Thread yet: give the steps to replay"));
            };
            if recipe.broken {
                return Err(Refusal::new(
                    Code::NotFound,
                    "what was done cannot be replayed from memory (too many steps, or an element without a name): give the steps",
                ));
            }
            if recipe.origin.as_ref().is_none_or(|(app, bundle)| *app != live.app || *bundle != live.bundle) {
                return Err(Refusal::new(Code::WrongWindow, "the saved steps belong to another application"));
            }
            (recipe.steps.clone(), live.replay_from)
        };
        if start >= steps.len() {
            return Err(Refusal::new(Code::NotFound, "there is nothing to replay"));
        }
        live.replaying = Some(epoch);
        Ok((steps, start))
    }

    /// `replay`: the given steps, or the ones this Thread has worked, one after the other. It stops at the first that is not done, and says how far it got
    /// (`evidence.replayed` of `evidence.of`), so that the agent can go on from there with the steps that are left once the cause is mended or answered.
    pub(super) fn replay_by(&self, asker: &Asker, request: &Request) -> Response {
        if self.adapter.is_none() {
            return not_connected("the window backend").into();
        }
        if asker.caller == Caller::Bot {
            return Refusal::new(Code::BotPrepares, "a bot prepares a replay and does not do it").into();
        }
        let (steps, mut next) = match self.begin_replay(asker, request) {
            Ok(plan) => plan,
            Err(refusal) => return refusal.into(),
        };
        let reply = self.run_steps(asker, request, &steps, &mut next);
        let mut desk = self.desk.locked();
        if let Some(live) = desk.lease.as_mut().filter(|live| Some(&live.id) == request.lease.as_ref()) {
            live.replaying = None;
            // A saved recipe has no caller-supplied suffix. Retry only the unsent part under this same lease.
            if request.recipe.is_none() {
                live.replay_from = if reply.ok { 0 } else { next };
            }
        }
        reply
    }

    fn run_steps(&self, asker: &Asker, request: &Request, steps: &[Step], next: &mut usize) -> Response {
        let held = |op: Op| Request {
            lease: request.lease.clone(),
            window: request.window.clone(),
            generation: request.generation.clone(),
            ..Request::of(op)
        };
        let progress = |done: usize| json!({ "replayed": done, "of": steps.len() });
        let mut last = None;
        for (done, step) in steps.iter().enumerate().skip(*next) {
            // Every step starts from what is on the screen now: a new look, and the element found again in it.
            let seen = self.worked_as(asker, &held(Op::Preview), WorkSource::Replay);
            if !seen.ok {
                return stopped(seen, progress(done));
            }
            let act = Request {
                frame: seen.frame.clone(),
                selector: Some(step.selector.clone()),
                action: Some(step.action.clone()),
                ..held(Op::Act)
            };
            let source = if done + 1 == steps.len() { WorkSource::LastReplayStep } else { WorkSource::Replay };
            let mut said = self.worked_as(asker, &act, source);
            if said.ok && self.wait_after.get().is_some() && source == WorkSource::LastReplayStep
                && said.evidence.as_ref().and_then(|facts| facts.pointer("/result/status")).and_then(|v| v.as_str()) != Some("changed")
            {
                said.ok = false;
                said.code = Some(Code::Failed);
                said.reason = "the last step was sent but its effect was not confirmed".into();
                let result = said.evidence.as_ref().and_then(|facts| facts.get("result"));
                said.evidence = Some(json!({ "sent": true, "result": result }));
            }
            if !said.ok {
                if said.evidence.as_ref().is_some_and(|facts| facts["sent"] == true) {
                    // Neither repeating an uncertain dispatch nor automatically
                    // running its dependent suffix is safe on the same grant.
                    *next = steps.len();
                }
                return stopped(said, progress(done));
            }
            *next = done + 1;
            last = Some(said);
        }
        let mut reply = last.unwrap_or_default();
        let mut evidence = progress(steps.len());
        if let Some(result) = reply.evidence.as_ref().and_then(|value| value.get("result")) {
            evidence["result"] = result.clone();
        }
        reply.reason = format!("{} steps sent: look again before more", steps.len());
        reply.tree = None;
        reply.evidence = Some(evidence);
        reply
    }

    /// A look, a point or an act, counted, and told as a refusal to the person's window when it is one.
    pub(super) fn worked(&self, asker: &Asker, request: &Request) -> Response {
        self.worked_as(asker, request, WorkSource::Live)
    }

    fn worked_as(&self, asker: &Asker, request: &Request, source: WorkSource) -> Response {
        self.desk.locked().stats.entry(asker.thread.clone()).or_default().requests += 1;
        let reply = self.work(asker, request, source);
        if !reply.ok {
            let mut desk = self.desk.locked();
            desk.stats.entry(asker.thread.clone()).or_default().refused += 1;
            // A question put to the person is told as a question, and not as a refusal as well.
            if request.op != Op::Preview && reply.code != Some(Code::NeedsApproval) {
                let (code, reason) = (reply.code.unwrap_or(Code::Failed), reply.reason.clone());
                desk.outbox.push(Event::Refused { thread: asker.thread.clone(), op: request.op, code, reason, frame: request.frame.clone() });
            }
        }
        reply
    }
}

/// A replay that was stopped by `reply`: its own words, and how far it got.
fn stopped(reply: Response, mut progress: serde_json::Value) -> Response {
    let (done, of) = (progress["replayed"].as_u64().unwrap_or(0), progress["of"].as_u64().unwrap_or(0));
    let mut stopped = Response::no(reply.code.unwrap_or(Code::Failed), format!("{} (stopped after {done} of {of} steps)", reply.reason));
    // A stop during verification leaves the last action sent but unconfirmed. Do not invite a second press.
    if reply.evidence.as_ref().and_then(|value| value.get("sent")) == Some(&json!(true)) {
        progress["sent"] = json!(true);
        if let Some(result) = reply.evidence.as_ref().and_then(|facts| facts.get("result")) {
            progress["result"] = result.clone();
        }
    }
    stopped.evidence = Some(progress);
    stopped
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::attended::{Authority, rig::Rig};

    #[test]
    fn a_dispatch_without_an_observed_change_does_not_restart_the_recording() {
        use crate::screen::attended::fake::{Element, Fake};
        let rig = Rig::looking_after(Fake::new("Studio").with_element(Element::new("button", "Mica")));
        let grant = rig.grant("owner", Authority::Do);
        let frame = rig.look("owner", &grant)["frame"].clone();
        assert_eq!(rig.click("owner", &grant, &frame, "Mica")["ok"], true);
        let replay = || rig.ask(&Rig::agent("owner"), json!({
            "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation
        }));
        let first = replay();
        assert_eq!(first["ok"], false, "{first}");
        assert_eq!(first["evidence"]["sent"], true);
        assert_eq!(first["evidence"]["replayed"], 0);
        assert_eq!(replay()["ok"], false);
        assert_eq!(rig.fake.clicks().len(), 2);
    }

    #[test]
    fn replay_rejects_another_window_or_grant_even_with_the_same_frame() {
        let rig = Rig::new();
        let grant = rig.grant("owner", Authority::Do);
        let mut desk = rig.controller.desk.locked();
        let epoch = desk.epoch;
        let live = desk.lease.as_mut().unwrap();
        live.replaying = Some(epoch);
        let mut reply = Response::yes("preview");
        live.frame = Some("shared-frame".into());
        reply.frame = live.frame.clone();
        reply.window = Some(grant.window);
        reply.lease = Some(grant.lease);
        assert!(!live.replay_changed_app(&reply));
        reply.window = Some(format!("{}-other", live.window));
        assert!(live.replay_changed_app(&reply));
        reply.window = Some(live.window.clone());
        reply.lease = Some(format!("{}-other", live.id));
        assert!(live.replay_changed_app(&reply));
    }
}
