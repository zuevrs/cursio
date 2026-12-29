//! One outstanding approval per binding. Count dispatched steps separately from verified effects.
use super::{Attended, Op, Request, after, reply};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(super) struct Steps {
    pub gate: Arc<Mutex<()>>,
    lease: String,
    count: u64,
    halted: bool,
    observations: std::collections::HashSet<String>,
}

impl Steps {
    pub fn stopped(&self, lease: &str) -> bool {
        self.halted && self.lease == lease
    }

    // A changed frame can substantiate only one transition on this share.
    fn reconcile(&mut self, request: &Request, observation: &mut after::Observation) {
        if let Some(frame) = &request.frame {
            self.observations.insert(frame.clone());
        }
        if observation.result["status"] == "changed"
            && let Some(receipt) = &observation.frame
            && !self.observations.insert(receipt.id.clone())
        {
            observation.result = json!({"status":"unverified"});
        }
    }

    pub fn stop(&mut self) {
        self.halted = true;
    }

    pub fn uncertain(&mut self, lease: &str) {
        self.bind(lease);
        self.stop();
    }

    fn bind(&mut self, lease: &str) {
        if self.lease != lease {
            self.lease = lease.to_owned();
            self.count = 0;
            self.halted = false;
            self.observations.clear();
        }
    }

    pub fn sent(&mut self, lease: &str) -> u64 {
        self.bind(lease);
        self.count += 1;
        self.count
    }
}

impl Attended {
    // The caller holds the approval gate across the read. The thread table
    // must remain available to a person interrupting or replacing the share.
    pub(super) fn finish_step(
        &self, request: &Request, ticket: u64, gate: &Arc<Mutex<()>>, step: u64, mut observation: after::Observation, mut said: Value,
    ) -> Value {
        let mut next = {
            let mut threads = self.threads();
            let Some(held) = threads.get_mut(&request.thread).filter(|held| held.ticket == ticket) else {
                return reply::interrupted(said);
            };
            held.progress.reconcile(request, &mut observation);
            disposition(&observation)
        };
        let mut result = observation.result;
        let mut preview = Value::Null;
        let confirm = result["effect"] != "state_observed" && (request.return_observation
            || matches!(result["effect"].as_str(), Some("toggled" | "page_changed" | "selection_changed")));
        if confirm && next == "check_goal" && (result["status"] == "changed" || matches!(result["effect"].as_str(), Some("waited" | "scrolled" | "key_sent" | "text_entered"))) {
            let look = Request {
                op: Op::Preview, frame: None, selector: None, action: None,
                image: None, return_observation: false, ..request.clone()
            };
            preview = self.look(&look, ticket);
        }
        let mut threads = self.threads();
        let Some(held) = threads.get_mut(&request.thread).filter(|held| Arc::ptr_eq(&held.progress.gate, gate)) else {
            return reply::interrupted(said);
        };
        if held.ticket != ticket {
            result = json!({"status":"unverified"});
            next = "stop_unverified";
        } else if confirm && next != "stop_unverified" {
            let fresh = preview.pointer("/tree/frame").and_then(Value::as_str)
                .filter(|id| !held.progress.observations.contains(*id) || observation.frame.as_ref().is_some_and(|receipt| receipt.id == *id))
                .and_then(|id| held.frames_for(request).ok()?.of(id, request.window.as_deref(), request.generation.as_deref()).ok());
            if fresh.zip(observation.frame.as_ref()).is_some_and(|(tree, receipt)| after::consistent(receipt, tree, &result)) {
                if request.return_observation { said["tree"] = preview["tree"].take(); }
            } else {
                // A failed continuation must not forward a stale replacement.
                if next == "check_goal" {
                    result = json!({"status":"unverified"});
                }
                next = "stop_unverified";
            }
        }
        if matches!(next, "stop" | "stop_unverified") {
            // Dispatch metadata may describe the wrong control or contain
            // unscoped native text. Keep the delivery fact and scoped result.
            if let Some(map) = said.as_object_mut() { map.remove("tree"); }
            if let Some(evidence) = said["evidence"].as_object_mut() {
                evidence.remove("target");
            }
            held.progress.stop();
            if held.ticket == ticket {
                held.invalidate(&self.bindings);
            }
        }
        if matches!(next, "stop" | "stop_unverified" | "dispatch_only") {
            said["evidence"]["recovery"] = "observe_only_do_not_repeat".into();
        }
        said["evidence"]["step"] = step.into();
        said["evidence"]["next"] = next.into();
        after::attach(&mut said, result);
        said
    }
}

/// Only an observation of both complete frames permits checking the goal. Dispatch is
/// counted independently, including older cores that supply no observation at all.
fn disposition(observation: &after::Observation) -> &'static str {
    let result = &observation.result;
    if observation.dispatch_only {
        return "dispatch_only";
    }
    if result["status"] == "changed" && !matches!(result["effect"].as_str(), Some("state_observed" | "disabled" | "replaced" | "selection_changed" | "page_changed" | "text_entered" | "toggled" | "scrolled" | "waited" | "key_sent")) {
        return "stop_unverified";
    }
    next(result["status"].as_str(), result.get("why").is_some() || result.get("partial").is_some())
}

fn next(status: Option<&str>, missing_observation: bool) -> &'static str {
    match status {
        Some("changed" | "unchanged") if !missing_observation => "check_goal",
        Some("gone") => "stop",
        _ => "stop_unverified",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_excludes_overlap_and_new_share_restarts_progress() {
        let mut steps = Steps::default();
        let gate = steps.gate.clone();
        let permit = gate.try_lock().unwrap();
        assert!(steps.gate.try_lock().is_err());
        assert_eq!(steps.sent("a"), 1);
        drop(permit);
        let _second = gate.try_lock().unwrap();
        assert_eq!(steps.sent("a"), 2);
        steps.stop();
        assert!(steps.stopped("a"));
        assert!(!steps.stopped("b"));
        assert_eq!(steps.sent("b"), 1);
        assert!(!steps.stopped("b"));
    }

    #[test]
    fn only_observed_outcomes_allow_goal_evaluation() {
        for status in ["changed", "unchanged"] {
            assert_ne!(next(Some(status), false), next(Some(status), true));
        }
        assert_eq!(next(None, false), next(Some("unverified"), false));
        assert_ne!(next(Some("gone"), false), next(Some("changed"), false));
    }

    #[test]
    fn assistants_with_the_same_share_name_have_separate_approvals_and_stops() {
        let mut first = Steps::default();
        let mut second = Steps::default();
        let _pending = first.gate.try_lock().unwrap();
        assert!(second.gate.try_lock().is_ok());
        drop(_pending);
        first.sent("same");
        first.stop();
        assert!(!second.stopped("same"));
        assert_eq!(second.sent("same"), 1);
        assert!(first.stopped("same"));
    }
}

#[cfg(test)]
#[path = "tests/control_effect_tests.rs"]
mod control_effect_tests;

#[cfg(any(test, test_support))]
use super::{Core, Origin, mcp};

#[cfg(test)]
#[path = "tests/continuation_tests.rs"]
mod continuation_tests;
