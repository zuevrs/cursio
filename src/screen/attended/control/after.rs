//! The look at the window once a step was done, so that the answer says what the step came to and not only that it was sent.
//!
//! A backend says that a press went out, and a press that went out is not a press that did something. So when the controller is told to (`look_after_steps`), a step that
//! was done is followed by one more look, and the agent is told what it came to: the window changed, it did not, it is not there any more, or it could not be seen. The tree
//! of that look is the window's words and is shaped like any look (what is protected left out, the size cut); it goes to the agent's adapter, which says of it what is fit
//! to say. A lease that lapses while the step is under way (stopped, held, replaced, run out) leaves nothing to look under: that is told as what it is, a step that was
//! sent and a window that was not checked after it, and never as a step that went well.

use super::{Adapter, Asker, Code, Controller, Host, Intent, Lease, Refusal, Request, Response, budget, forwarded};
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

impl Controller {
    /// Whether the lease is still the one the step was made under, its time included: a lease that ran out while the step was under way is ended here as it is anywhere else.
    fn held_since(&self, epoch: u64) -> Result<(), Refusal> {
        self.desk.locked().expire(self.now());
        self.still(epoch).map_err(sent_but)
    }

    /// Looks at the window once more after a step that was done, when this controller is told to. `Err` when the lease lapsed meanwhile: the step was sent and nothing was
    /// checked after it, and the window is not looked at under a lease that is held, gone or run out.
    pub(super) fn look_after(&self, adapter: &Arc<dyn Adapter>, asker: &Asker, lease: &Lease, request: &Request, epoch: u64) -> Result<Option<After>, Refusal> {
        let Some(&wait) = self.wait_after.get() else { return Ok(None) };
        self.held_since(epoch)?;
        // A window takes a moment to show what a press did; nothing waits for it where the clock is not the real one.
        if !wait.is_zero() {
            std::thread::sleep(wait);
            self.held_since(epoch)?;
        }
        let now = self.now();
        let host = Host { thread: asker.thread.clone(), caller: asker.caller, now_ms: now, lease: Some(lease.facts(now)), target: None };
        // The window is looked at as an agent would look at it with nothing named: no element, no picture, and no frame to hold the look to.
        let look = Request { selector: None, frame: None, image: false, image_bound: None, ..Intent::Look.forward(request) };
        let seen = self.ask(adapter, &forwarded(&look, &host));
        self.held_since(epoch)?;
        // A window that went, or is another one now, takes the lease with it; the step was done in the window that is gone.
        if self.reconcile(lease, &seen, false).is_err() {
            return Ok(Some(After::Gone));
        }
        if !seen.ok {
            return Ok(Some(After::Unseen { why: seen.reason, code: seen.code }));
        }
        let shaped = budget::shape(seen.tree, None, None);
        let (Some(tree), Some(frame)) = (shaped.tree, seen.frame) else {
            return Ok(Some(After::Unseen { why: "the window gave no tree to compare after the step".to_string(), code: None }));
        };
        // What the agent could see is the tree, so the trees decide where there is the one it was given to compare with: a backend may give every look a frame of its own whether
        // or not the window changed, and a value that a press changes is in the tree and in no frame. Where it was given none for this frame, the frames are all there is.
        let held = lease.seen.as_ref().filter(|kept| Some(&kept.frame) == request.frame.as_ref());
        let changed = match held {
            Some(kept) => kept.tree != tree,
            None => request.frame.as_ref() != Some(&frame),
        };
        Ok(Some(After::Seen { changed, tree, frame }))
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
        if let Some(map) = said.evidence.get_or_insert_with(|| json!({})).as_object_mut() {
            map.insert("result".to_string(), result);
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
