//! The look at the window once a step was done, so that the answer says what the step came to and not only that it was sent.
//!
//! A backend says that a press went out, and a press that went out is not a press that did something. So when the controller is told to (`look_after_steps`), a step that
//! was done is followed by a bounded check, and the agent is told what it came to: the window changed, it did not, it is not there any more, or it could not be seen. The tree
//! of that look is the window's words and is shaped like any look (what is protected left out, the size cut); it goes to the agent's adapter, which says of it what is fit
//! to say. A lease that lapses while the step is under way (stopped, held, replaced, run out) leaves nothing to look under: that is told as what it is, a step that was
//! sent and a window that was not checked after it, and never as a step that went well.

#[path = "after_signal.rs"]
mod signal;
use signal::Button;
use super::{Action, Adapter, Asker, Code, Controller, Host, Intent, Lease, Refusal, Request, Response, budget, forwarded};
use crate::screen::attended::Came;
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};
use std::sync::Arc;

/// The longest the backend's own words of why it could not look are told on.
const MOST_WHY: usize = 160;

/// What the look at the window after a step came to.
pub(super) enum After {
    /// The window is not there any more, or is another one now: the lease went with it.
    Gone,
    /// There was nothing to compare the window by: the backend would not look, or gave no tree or no frame.
    Unseen { why: String, code: Option<Code> },
    /// The window as it is now, shaped as any look is, the frame of that look, and whether it differs from the window the step was made in.
    Seen { changed: bool, tree: Value, frame: String },
}

/// A lapse of the lease while a step was under way, in the words of what the agent must make of it: the step was sent first.
fn sent_but(lapse: Refusal) -> Refusal {
    Refusal::new(lapse.code, format!("{}; the step was sent before that, and the window was not checked after it: look again before you rely on it", lapse.reason))
}

// This only decides whether to keep reading. The scoped adapter verifies the
// selected control. Frame-local references and changing text are not effects.
fn buttons<'a>(tree: &'a Value, states: &mut Vec<Button<'a>>) -> bool {
    // The bridge drops branches without handles. Reject incomplete evidence
    // here, before a hidden sibling can look like a single substitution.
    if tree.get("omitted").is_some_and(|count| count != 0) || tree.get("truncated").is_some_and(|flag| flag != false) {
        return false;
    }
    let role = tree["role"].as_str().unwrap_or_default().trim();
    if role.eq_ignore_ascii_case("button") || role.eq_ignore_ascii_case("AXButton") {
        let Some(handle) = tree["ref"].as_str().filter(|id| !id.is_empty()) else { return false };
        if states.iter().any(|button| button.handle == handle) { return false }
        let Some(enabled) = tree.get("enabled").map_or(Some(true), Value::as_bool) else { return false };
        states.push(Button { handle, role, name: tree["name"].as_str().unwrap_or_default(), enabled });
    }
    tree.get("children").is_none_or(|children| children.as_array().is_some_and(|nodes| {
        nodes.iter().all(|node| node["ref"].is_string() && buttons(node, states))
    }))
}

fn incomplete() -> After {
    After::Unseen { why: "the window gave an incomplete view of its controls".into(), code: Some(Code::Failed) }
}

impl Controller {
    /// Whether the lease is still the one the step was made under, its time included: a lease that ran out while the step was under way is ended here as it is anywhere else.
    fn held_since(&self, epoch: u64) -> Result<(), Refusal> {
        self.desk.locked().expire(self.now());
        self.still(epoch).map_err(sent_but)
    }

    /// Checks the window after a step that was done, when this controller is told to. `Err` when the lease lapsed meanwhile: the step was sent and nothing was
    /// checked after it, and the window is not looked at under a lease that is held, gone or run out.
    pub(super) fn look_after(&self, adapter: &Arc<dyn Adapter>, asker: &Asker, lease: &Lease, request: &Request, epoch: u64,
        target: &super::Target, verified: bool) -> Result<Option<After>, Refusal> {
        let Some(&wait) = self.wait_after.get() else { return Ok(None) };
        let held = lease.seen.as_ref().filter(|kept| Some(&kept.frame) == request.frame.as_ref());
        self.held_since(epoch)?;
        let mut original = Vec::new();
        if matches!(request.action, Some(Action::Click))
            && let Some(kept) = held
            && !buttons(&kept.tree, &mut original)
        {
            return Ok(Some(incomplete()));
        }
        // Keep the normal first read. Allow two more intervals for a late
        // native update, charging backend time too. A frozen clock still stops.
        let started = std::time::Instant::now();
        let mut retries = 2;
        let limit = wait.saturating_mul(1 + retries);
        loop {
            if !wait.is_zero() {
                std::thread::sleep(wait.min(limit.saturating_sub(started.elapsed())));
            }
            let after = self.observe(adapter, asker, lease, request, epoch)?;
            let After::Seen { tree, .. } = &after else { return Ok(Some(after)) };
            if let Some(matches) = super::readback::confirmed(request.action.as_ref(), target, held.map(|seen| &seen.tree), tree, verified) {
                if matches { return Ok(Some(after)) }
                if retries == 0 || !wait.is_zero() && started.elapsed() >= limit {
                    return Ok(Some(After::Unseen { why: "The control did not confirm the change. Check the window before continuing.".into(), code: None }));
                }
                retries -= 1;
                continue;
            }
            if original.is_empty() {
                return Ok(Some(after));
            }
            let mut current = Vec::new();
            if !buttons(tree, &mut current) {
                return Ok(Some(incomplete()));
            }
            let selected = request.selector.as_ref();
            let reference = selected.and_then(|s| s.reference.as_deref());
            let name = selected.and_then(|s| s.name.as_deref());
            if signal::settled(&original, &current, reference, name) || retries == 0 || (!wait.is_zero() && started.elapsed() >= limit) {
                return Ok(Some(after));
            }
            retries -= 1;
        }
    }

    fn observe(&self, adapter: &Arc<dyn Adapter>, asker: &Asker, lease: &Lease, request: &Request, epoch: u64) -> Result<After, Refusal> {
        self.held_since(epoch)?;
        let now = self.now();
        let host = Host { thread: asker.thread.clone(), caller: asker.caller, now_ms: now, lease: Some(lease.facts(now)), target: None };
        // The window is looked at as an agent would look at it with nothing named: no element, no picture, and no frame to hold the look to.
        let look = Request { selector: None, frame: None, image: false, image_bound: None, ..Intent::Look.forward(request) };
        let seen = self.ask(adapter, &forwarded(&look, &host));
        self.held_since(epoch)?;
        // A window that went, or is another one now, takes the lease with it; the step was done in the window that is gone.
        if self.reconcile(lease, &seen, false).is_err() {
            return Ok(After::Gone);
        }
        if !seen.ok {
            return Ok(After::Unseen { why: seen.reason, code: seen.code });
        }
        // The adapter will stamp the lease identity on the returned tree.
        // Never let that supply a missing or contradictory origin.
        if seen.window.as_ref() != Some(&lease.window) || seen.generation.as_ref() != Some(&lease.generation)
            || seen.lease.as_ref().is_some_and(|id| id != &lease.id)
        {
            return Ok(After::Unseen { why: "the window identity could not be confirmed".into(), code: Some(Code::WrongWindow) });
        }
        let shaped = budget::shape(seen.tree, None, None);
        let (Some(tree), Some(frame)) = (shaped.tree, seen.frame) else {
            return Ok(After::Unseen { why: "the window gave no tree to compare after the step".to_string(), code: None });
        };
        // What the agent could see is the tree, so the trees decide where there is the one it was given to compare with: a backend may give every look a frame of its own whether
        // or not the window changed, and a value that a press changes is in the tree and in no frame. Where it was given none for this frame, the frames are all there is.
        let changed = match lease.seen.as_ref().filter(|kept| Some(&kept.frame) == request.frame.as_ref()) {
            Some(kept) => kept.tree != tree,
            None => request.frame.as_ref() != Some(&frame),
        };
        Ok(After::Seen { changed, tree, frame })
    }
}

impl After {
    /// What the look came to, for the person: the same four things that `evidence.result.status` tells the agent, and none of the tree.
    pub(super) fn came(&self) -> Came {
        match self {
            After::Gone => Came::Gone,
            After::Unseen { .. } => Came::Unseen,
            After::Seen { changed: true, .. } => Came::Changed,
            After::Seen { changed: false, .. } => Came::Unchanged,
        }
    }

    /// The words of what the look came to, for `evidence.result` of the answer to the step.
    fn result(&self) -> Value {
        match self {
            After::Gone => json!({ "status": "gone", "why": "the window is not there any more: the lease ended with it" }),
            After::Unseen { why, code } => {
                let mut result = json!({ "status": "unverified", "why": crate::graphemes::head(why, MOST_WHY) });
                if let Some(code) = code {
                    result["code"] = json!(code.word());
                }
                result
            }
            After::Seen { changed, .. } => json!({ "status": if *changed { "changed" } else { "unchanged" } }),
        }
    }

    /// The answer to a step, with what the look after it came to beside it: its words in `evidence.result`, and where the window could be seen, the tree of the look (with the
    /// frame it was of, which no agent is given: it only lets the adapter read the tree). A lease that is gone any more gives no tree.
    pub(super) fn tell(self, said: &mut Response) {
        let result = self.result();
        // An action can itself carry a tree. Only the separate read is a receipt.
        said.tree = None;
        if let Some(map) = said.evidence.as_mut().and_then(Value::as_object_mut) {
            map.insert("result".to_string(), result);
        } else {
            said.evidence = Some(json!({ "result": result }));
        }
        match self {
            After::Gone => said.reason = format!("{}; the window is not there any more", said.reason),
            After::Unseen { .. } => {}
            After::Seen { tree, frame, .. } if said.lease.is_some() => {
                said.tree = Some(tree);
                said.frame = Some(frame);
            }
            After::Seen { .. } => {}
        }
    }
}
