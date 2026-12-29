#[path = "scope_receipt.rs"]
mod receipt;
#[path = "suggestion.rs"]
mod suggestion;
use super::*;
use std::sync::atomic::AtomicBool;

fn outside() -> Refusal {
    Refusal::new(Code::Denied, "this step is outside the spoken request")
}

fn observed_change(reply: &Value) -> Option<Value> {
    if reply["isError"] != false { return None }
    let text = reply.pointer("/content/0/text")?.as_str()?;
    let data: Value = serde_json::from_str(text).ok()?;
    let facts = &data["evidence"];
    (data["ok"] == true && facts["next"] == "check_goal" && (facts["result"]["status"] == "changed"
        || facts["result"]["status"] == "unchanged" && matches!(facts["result"]["effect"].as_str(), Some("waited" | "scrolled" | "key_sent" | "text_entered")))
        && matches!(facts["result"]["effect"].as_str(), Some("disabled" | "replaced" | "selection_changed" | "page_changed" | "text_entered" | "toggled" | "scrolled" | "waited" | "key_sent"))).then_some(data)
}

// A named press does its own preview before submitting the act. When an
// older list resumes after that preview it must still be checked against
// its original turn, even if a typed message has since cleared the fence.
// The adapter calls the controller synchronously on the calling thread.
thread_local! {
    static LIST_TURN: std::cell::RefCell<Option<Arc<AtomicBool>>> = const { std::cell::RefCell::new(None) };
}

struct PinnedTurn;
impl Drop for PinnedTurn {
    fn drop(&mut self) { LIST_TURN.with(|slot| slot.take()); }
}

mod goal;
mod execute;
pub use goal::SpokenResult;

impl Controller {
    /// Called only by the host, before delivering the final user transcript.
    /// No grant at admission means a text-only turn, including if a window
    /// is shared later. The host mark is never accepted from a tool.
    pub fn delegate_voice(&self, thread: &str, mark: Option<&str>, words: &str, cancelled: Arc<AtomicBool>) -> Option<DelegatedTurn> {
        let now = self.now();
        let mut desk = self.desk.locked();
        desk.expire(now);
        let held = desk.lease.as_ref().filter(|lease| lease.thread == thread);
        if let Some(mark) = mark {
            let lease = held?;
            if crate::screen::attended_agent::mcp::mark_of(&lease.id) != mark || lease.pause.is_some() {
                return None;
            }
        }
        let busy = desk.acting == Some(desk.epoch) || desk.voice_press.is_some_and(|(epoch, _)| epoch == desk.epoch);
        if (held.is_some() && busy) || desk.delegated.get(thread).is_some_and(|plan| plan.pending(desk.epoch))
            || cancelled.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        let (plan, turn) = Delegation::new(desk.epoch, cancelled, if mark.is_some() { words } else { "" });
        desk.delegated.insert(thread.to_owned(), plan);
        Some(turn)
    }

    /// Execute a confirmed voice handoff through this lease alone. Resolve each
    /// control against fresh host observations, including controls that only
    /// appear after a previous step. No user text is ever run as a shell task.
    pub fn follow_spoken_controls(
        &self, thread: &str, mark: &str, words: &str, cancelled: Arc<AtomicBool>,
        call: impl FnMut(&Value) -> Value,
    ) -> Option<SpokenResult> {
        self.follow_window_goal(thread, mark, words, cancelled, None, call)
    }

    pub fn follow_window_goal(
        &self, thread: &str, mark: &str, words: &str, cancelled: Arc<AtomicBool>,
        mut adviser: Option<&mut crate::screen::attended::Adviser<'_>>,
        mut call: impl FnMut(&Value) -> Value,
    ) -> Option<SpokenResult> {
        if LIST_TURN.with(|slot| slot.borrow().is_some()) { return None }
        // Do not give the title-list adapter any authority over a state goal.
        let steps = goal::parse(words);
        if steps.as_deref().is_some_and(goal::inspection) {
            return execute::inspect(self, thread, mark, &cancelled, &mut call);
        }
        if steps.is_none() && goal::state_request(words) && super::delegation::orders(words).is_none() { return None }
        let turn = self.delegate_voice(thread, Some(mark), if steps.is_some() { "" } else { words }, cancelled.clone())?;
        let (id, guided) = {
            let mut desk = self.desk.locked();
            let epoch = desk.epoch;
            let plan = desk.delegated.get_mut(thread)?;
            if !turn.owns(plan.identity()) { return None }
            let guided = (steps.is_some() || adviser.is_some()) && plan.begin_advice(epoch);
            if !plan.pending(epoch) {
                if std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some() {
                    println!("Window order unavailable");
                }
                return None
            }
            (plan.identity().clone(), guided)
        };
        LIST_TURN.with(|slot| slot.replace(Some(id.clone())));
        let _bound = PinnedTurn;
        if let Some(steps) = steps {
            if !guided { return None }
            return execute::follow(self, thread, &id, &turn, &steps, &cancelled, &mut call);
        }
        if guided {
            return self.suggest_steps(thread, &id, &turn, words, adviser.take()?, &mut call);
        }
        for index in 0..8 {
            if cancelled.load(std::sync::atomic::Ordering::Acquire) { return None }
            let seen = call(&json!({"op":"preview"}));
            if seen["isError"] != false { return None }
            let label = {
                let now = self.now();
                let mut desk = self.desk.locked();
                desk.expire(now);
                let lease = desk.lease.as_ref()?;
                if lease.thread != thread || lease.pause.is_some() || desk.slate.pending.is_some()
                    || crate::screen::attended_agent::mcp::mark_of(&lease.id) != mark { return None }
                let plan = desk.delegated.get(thread)?;
                if !Arc::ptr_eq(&id, plan.identity()) || !plan.ready_for(desk.epoch, index) { return None }
                let names = button_names(lease)?;
                let Some(title) = plan.expected(desk.epoch, names.iter().copied()) else {
                    return Some(SpokenResult::NeedsTitle(index as u8))
                };
                if names.iter().filter(|name| name.to_lowercase() == title).count() != 1 {
                    return Some(SpokenResult::NeedsTitle(index as u8))
                }
                title
            };
            // The adapter performs its own lookup and approval. A tool envelope,
            // a model reply, or even a dispatched click is not a receipt.
            let reply = call(&json!({"op":"act","button":label}));
            if cancelled.load(std::sync::atomic::Ordering::Acquire) { return None }
            if let Some(prefix) = turn.covered_after() {
                return (prefix == index).then_some(SpokenResult::Covered(prefix as u8));
            }
            if reply["isError"] != false { return None }
            if turn.report().is_some() { return Some(SpokenResult::Pressed((index + 1) as u8)) }
            observed_change(&reply)?;
        }
        None
    }

    /// Run every step through the same checks as a single agent action.
    /// No lock is held over an adapter call or while the owner decides.
    pub(in crate::screen::attended) fn press_list(&self, thread: &str, lease: &str, labels: &[String],
        mut call: impl FnMut(&Value) -> Value) -> Option<Value> {
        let now = self.now();
        let id = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            let held = desk.lease.as_ref()?;
            if held.thread != thread || held.id != lease || held.pause.is_some() || desk.slate.pending.is_some() { return None }
            let plan = desk.delegated.get(thread)?;
            if !plan.accepts_list(desk.epoch, labels) { return None }
            plan.identity().clone()
        };
        if LIST_TURN.with(|slot| slot.borrow().is_some()) { return None }
        LIST_TURN.with(|slot| slot.replace(Some(id.clone())));
        let _bound = PinnedTurn;
        let mut last = None;
        for (index, label) in labels.iter().enumerate() {
            let current = {
                let desk = self.desk.locked();
                desk.delegated.get(thread).is_some_and(|p| Arc::ptr_eq(&id, p.identity())
                    && p.dispatched() == index && p.pending(desk.epoch))
                    && desk.lease.as_ref().is_some_and(|l| l.id == lease && l.pause.is_none())
                    && desk.slate.pending.is_none()
            };
            if !current { return None }
            let args = json!({"op":"act","button":label});
            let value = self.delegated_call(thread, &args, || call(&args));
            if observed_change(&value).is_none() {
                // Includes the terminal stop returned when the last receipt
                // completes the turn, a pending approval and unverified effects.
                return Some(value);
            }
            last = Some(value);
        }
        last
    }

    /// Named presses can fail in the agent adapter's preview before there is
    /// an act for the controller to vet. Such a failure also ends the list.
    /// The tool result can only take authority away.
    pub(in crate::screen::attended) fn delegated_call(&self, thread: &str, arguments: &Value, call: impl FnOnce() -> Value) -> Value {
        if arguments["op"] != "act" && arguments["op"] != "replay" {
            return call();
        }
        let turn = self.desk.locked().delegated.get(thread).map(|p| (p.identity().clone(), p.dispatched()));
        // A single named act also previews before dispatch. Pin it across
        // that gap just as for a list, without replacing an outer pin.
        let _pin = turn.as_ref().and_then(|(id, _)| LIST_TURN.with(|slot| {
            if slot.borrow().is_some() { return None }
            slot.replace(Some(id.clone()));
            Some(PinnedTurn)
        }));
        let mut reply = call();
        let Some((id, before)) = turn else { return reply };
        // This is the result constructed by our adapter, never a claim from the model.
        let mut answer = observed_change(&reply);
        let now = self.now();
        let finished = {
            let mut desk = self.desk.locked();
            desk.expire(now);
            let epoch = desk.epoch;
            let awaiting = desk.lease.as_ref().is_some_and(|live| live.thread == thread
                && desk.slate.pending.as_ref().is_some_and(|pending| pending.lease == live.id));
            let Some(plan) = desk.delegated.get_mut(thread).filter(|p| Arc::ptr_eq(&id, p.identity())) else { return reply };
            receipt::confirm(plan, epoch, before, awaiting, answer.is_some())
        };
        if finished && let Some(data) = answer.as_mut() {
            data["evidence"]["next"] = json!("stop");
            data["evidence"]["reason"] = json!("All named controls were pressed. No further action is authorized for this turn.");
            reply["content"][0]["text"] = Value::String(data.to_string());
        }
        reply
    }

    pub(super) fn typed_turn(&self, thread: &str) {
        let mut desk = self.desk.locked();
        if let Some(plan) = desk.delegated.get_mut(thread) {
            // A steer can arrive while a delegated job is still running.
            // Revoke its remaining steps without opening an unrestricted path.
            if plan.identity().load(std::sync::atomic::Ordering::Acquire) {
                desk.delegated.remove(thread);
            } else {
                plan.refuse();
            }
        }
    }

    // Snapshot before waiting for the backend. A queued call must not
    // borrow a later turn's plan, including a return to ordinary work.
    pub(super) fn spoken_step<'a>(&'a self, asker: &'a Asker, request: &Request) -> SpokenStep<'a> {
        let id = if request.op == Op::Act {
            LIST_TURN.with(|slot| slot.borrow().clone()).or_else(|| {
                let desk = self.desk.locked();
                desk.delegated.get(&asker.thread).filter(|_| !direct(&desk)).map(|plan| plan.identity().clone())
            })
        } else {
            None
        };
        SpokenStep { controller: self, thread: &asker.thread, id, label: None, approval: None, failed: true }
    }
}

// Only the synchronous named-press path on its own thread can use its
// separate host checks. A concurrent agent never inherits a spoken press.
fn direct(desk: &Desk) -> bool {
    desk.voice_press == Some((desk.epoch, std::thread::current().id()))
}

pub(super) struct SpokenStep<'a> {
    controller: &'a Controller,
    thread: &'a str,
    id: Option<Arc<AtomicBool>>,
    label: Option<String>,
    pub(super) approval: Option<String>,
    failed: bool,
}

impl SpokenStep<'_> {
    pub(super) fn check(&mut self, lease: &Lease, epoch: u64, request: &Request, facts: &Value, source: WorkSource) -> Result<(), Refusal> {
        if request.op != Op::Act { return Ok(()) }
        let names = if self.id.is_some() { button_names(lease).ok_or_else(outside)? } else { Vec::new() };
        let desk = self.controller.desk.locked();
        if self.id.is_none() && direct(&desk) { return Ok(()) }
        let Some(plan) = desk.delegated.get(self.thread) else {
            return if self.id.is_none() { Ok(()) } else { Err(outside()) };
        };
        if !self.id.as_ref().is_some_and(|id| Arc::ptr_eq(id, plan.identity())) { return Err(outside()) }
        if !plan.permitted_here(lease.frame.as_deref()) { return Err(outside()) }
        let expected = plan.expected(epoch, names.into_iter()).ok_or_else(outside)?;
        if let Some(approval) = plan.entry_approval() {
            let Some(value) = &request.action else { return Err(outside()) };
            let Some(reference) = request.selector.as_ref().and_then(|s| s.reference.as_deref()) else { return Err(outside()) };
            let target = Target::of(facts);
            if source != WorkSource::Live || target.secure || facts["enabled"] != true
                || facts["ref"] != reference || target.name.to_lowercase() != expected
                || request.frame != lease.frame || !plan.matches_entry(reference, &target.role, value) {
                return Err(outside());
            }
            self.label = Some(expected);
            self.approval = Some(approval.to_owned());
            return Ok(());
        }
        if let Some((key, role, state)) = plan.goal_control() {
            if request.selector.as_ref().and_then(|s| s.reference.as_deref()) != Some(key)
                || facts["role"] != role || facts["secure"] != false || facts["enabled"] != true
                || state.is_some() && ["checked", "selected", "value"].iter().any(|k| facts.get(*k).is_some())
                    && super::readback::toggle(facts) != state {
                return Err(outside());
            }
        }
        drop(desk);
        let target = Target::of(facts);
        if source != WorkSource::Live || request.action != Some(Action::Click)
            || facts.get("secure").is_some_and(|v| v != false)
            || facts.get("protected").is_some_and(|v| v != false) || facts.get("enabled").is_some_and(|v| v != true)
            || !button(&target.role) || target.name.to_lowercase() != expected
            || !unique(lease, request, facts, &expected) {
            return Err(outside());
        }
        self.label = Some(expected);
        Ok(())
    }

    pub(super) fn spend(&self, epoch: u64) -> Result<(), Refusal> {
        let now = self.id.as_ref().map(|_| self.controller.now());
        let mut desk = self.controller.desk.locked();
        if let Some(now) = now {
            desk.expire(now);
            if desk.epoch != epoch { return Err(outside()) }
        }
        if self.id.is_none() && direct(&desk) { return Ok(()) }
        match (desk.delegated.get_mut(self.thread), &self.id, &self.label) {
            (None, None, None) => Ok(()),
            (Some(plan), Some(id), Some(label)) if Arc::ptr_eq(id, plan.identity()) => {
                if plan.consume(epoch, label) { Ok(()) } else { Err(outside()) }
            }
            _ => Err(outside()),
        }
    }

    pub(super) fn keep(&mut self) {
        self.failed = false;
    }

    pub(super) fn covered(&self) {
        let Some(id) = &self.id else { return };
        let now = self.controller.now();
        let mut desk = self.controller.desk.locked();
        desk.expire(now);
        let epoch = desk.epoch;
        if !desk.lease.as_ref().is_some_and(|lease| lease.thread == self.thread && lease.pause.is_none()) { return }
        if let Some(plan) = desk.delegated.get_mut(self.thread).filter(|plan| Arc::ptr_eq(id, plan.identity())) {
            plan.covered(epoch);
        }
    }

    pub(super) fn retire(&self) {
        if let Some(id) = &self.id
            && let Some(plan) = self.controller.desk.locked().delegated.get_mut(self.thread)
            && Arc::ptr_eq(id, plan.identity()) {
            plan.refuse();
        }
    }
}

impl Drop for SpokenStep<'_> {
    fn drop(&mut self) {
        if self.failed { self.retire() }
    }
}

fn button(role: &str) -> bool {
    role.eq_ignore_ascii_case("button") || role.eq_ignore_ascii_case("AXButton")
        || super::readback::toggle_role(role)
}

// Only host-observed button titles are candidates. The second pass
// checks completeness, uniqueness and the exact handle for the result.
fn button_names(lease: &Lease) -> Option<Vec<&str>> {
    let mut names = Vec::new();
    let mut pending = vec![&lease.seen.as_ref()?.tree];
    while let Some(node) = pending.pop() {
        if let Some(children) = node.get("children") {
            pending.extend(children.as_array()?);
        }
        if node["role"].as_str().is_some_and(button) && let Some(name) = node["name"].as_str() {
            names.push(name);
        }
    }
    Some(names)
}

// Require one button in the host's own complete observation. An index,
// a frame handle or a selector supplied by the agent cannot resolve a tie.
fn unique(lease: &Lease, request: &Request, facts: &Value, expected: &str) -> bool {
    let Some(seen) = &lease.seen else { return false };
    if request.frame.as_ref() != Some(&seen.frame) { return false }
    let mut pending = vec![&seen.tree];
    let mut found = false;
    let mut handles = std::collections::BTreeSet::new();
    while let Some(node) = pending.pop() {
        if !node.is_object() || node.get("omitted").is_some() || node.get("truncated").is_some_and(|v| v != false) {
            return false;
        }
        if let Some(handle) = node.get("ref") {
            let Some(handle) = handle.as_str() else { return false };
            if handle.is_empty() || !handles.insert(handle) { return false }
        }
        if let Some(children) = node.get("children") {
            let Some(list) = children.as_array() else { return false };
            pending.extend(list);
        }
        if node["role"].as_str().is_some_and(button) && node["name"].as_str().is_some_and(|name| name.to_lowercase() == expected) {
            if found || node.get("secure").is_some_and(|v| v != false)
                || node.get("protected").is_some_and(|v| v != false)
                || node.get("enabled").is_some_and(|v| v != true)
                || node.get("ref").and_then(Value::as_str).is_none()
                || facts.get("ref").is_some_and(|handle| handle != &node["ref"])
                || request.selector.as_ref().and_then(|s| s.reference.as_deref()).is_some_and(|id| node["ref"] != id) {
                return false;
            }
            found = true;
        }
    }
    found
}

#[cfg(test)]
mod observation_tests;
