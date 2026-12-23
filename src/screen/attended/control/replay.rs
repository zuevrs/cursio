//! A replay: the steps of a task done again against the screen as it is now, each found afresh and each as much a request as if the agent had made it.
//!
//! After a code fix and a fresh build the window is another one: the old lease went with it, and the person lends the new window before anything is done. A replay
//! then walks the steps; for each one it looks at the window (a new frame), finds the element by what it is (never by a reference of an older frame, never by a
//! place), and works it through the same checks as any `act`: the lease, the policy, a risky step's question to the person, the person's hands. So a step that the
//! screen no longer has, or finds twice, stops the replay where it is, and so does a hand on the mouse. What was done and what was not is said.

use super::{Asker, Caller, Code, Controller, Event, Op, Refusal, Request, Response, Step, WorkSource, not_connected};
use crate::unpoisoned::Locked as _;
use serde_json::json;

impl Controller {
    /// The steps the Thread has worked so far, to be done again: those of its recipe, if it has one that can be replayed.
    fn kept_steps(&self, thread: &str) -> Result<Vec<Step>, Refusal> {
        let desk = self.desk.locked();
        match desk.recipes.get(thread) {
            Some(recipe) if recipe.broken => Err(Refusal::new(
                Code::NotFound,
                "what was done cannot be replayed from memory (too many steps, or an element without a name): give the steps",
            )),
            Some(recipe) if !recipe.steps.is_empty() => Ok(recipe.steps.clone()),
            _ => Err(Refusal::new(Code::NotFound, "nothing was done in this Thread yet: give the steps to replay")),
        }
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
        let steps = match &request.recipe {
            Some(steps) => steps.clone(),
            None => match self.kept_steps(&asker.thread) {
                Ok(steps) => steps,
                Err(refusal) => return refusal.into(),
            },
        };
        if steps.is_empty() {
            return Refusal::new(Code::NotFound, "there is nothing to replay").into();
        }
        let held = |op: Op| Request {
            lease: request.lease.clone(),
            window: request.window.clone(),
            generation: request.generation.clone(),
            ..Request::of(op)
        };
        let progress = |done: usize| json!({ "replayed": done, "of": steps.len() });
        let mut last = None;
        for (done, step) in steps.iter().enumerate() {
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
            let said = self.worked_as(asker, &act, source);
            if !said.ok {
                return stopped(said, progress(done));
            }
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
    }
    stopped.evidence = Some(progress);
    stopped
}
