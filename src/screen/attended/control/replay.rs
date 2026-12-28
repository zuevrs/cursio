//! A replay: the steps of a task done again against the screen as it is now, each found afresh and each as much a request as if the agent had made it.
//!
//! After a code fix and a fresh build the window is another one: the old lease went with it, and the person lends the new window before anything is done. A replay
//! then walks the steps; for each one it looks at the window (a new frame), finds the element by what it is (never by a reference of an older frame, never by a
//! place), and works it through the same checks as any `act`: the lease, the policy, a risky step's question to the person, the person's hands. So a step that the
//! screen no longer has, or finds twice, stops the replay where it is, and so does a hand on the mouse. What was done and what was not is said.

use super::{Action, Asker, Caller, Code, Controller, Event, Lease, Op, Refusal, Request, Response, Target, WorkSource, not_connected};
use super::super::{Selector, Step};
use crate::unpoisoned::Locked as _;
use serde_json::{Value, json};

#[path = "replay_receipt.rs"]
mod receipt;
pub(crate) use receipt::Control;

// AX exposes a toggle through its value. Do not treat arbitrary field
// edits as a checked state, or hold the text of a field in a checkpoint.
fn selection(node: &Value, role: &str) -> Option<Option<bool>> {
    if let Some(state) = node.get("checked").or_else(|| node.get("selected")) {
        return state.as_bool().map(Some);
    }
    let kind = role.trim_start_matches("AX");
    if ["checkbox", "switch", "radiobutton"].iter().any(|word| kind.eq_ignore_ascii_case(word)) {
        return match node.get("value").and_then(Value::as_str) {
            Some("0") => Some(Some(false)),
            Some("1") => Some(Some(true)),
            _ => Some(None),
        };
    }
    Some(None)
}

fn screen(tree: &Value) -> Option<Vec<Control>> {
    fn visit(node: &Value, parent: usize, controls: &mut Vec<Control>) -> Option<()> {
        if node.get("omitted").is_some_and(|count| count.as_u64() != Some(0))
            || node.get("truncated").is_some_and(|flag| flag.as_bool() != Some(false))
        {
            return None;
        }
        let role = match node.get("role") {
            None if parent == usize::MAX => "window",
            role => role?.as_str()?.trim(),
        };
        if role.is_empty() {
            return None;
        }
        let here = controls.len();
        controls.push(Control {
            parent,
            role: role.to_string(),
            name: node.get("name").map_or(Some(""), Value::as_str)?.to_string(),
            enabled: node.get("enabled").map_or(Some(true), Value::as_bool)?,
            focused: node.get("focused").map_or(Some(false), Value::as_bool)?,
            selected: selection(node, role)?,
            secure: node.get("secure").map_or(Some(false), Value::as_bool)?,
        });
        if let Some(children) = node.get("children") {
            for child in children.as_array()? {
                visit(child, here, controls)?;
            }
        }
        Some(())
    }
    let mut controls = Vec::new();
    visit(tree, usize::MAX, &mut controls)?;
    Some(controls)
}

// Never retain field contents in the lease checkpoint.
fn field(tree: Option<&Value>, mut at: usize) -> Option<&str> {
    fn find<'a>(node: &'a Value, at: &mut usize) -> Option<&'a str> {
        if *at == 0 {
            return node["value"].as_str();
        }
        *at -= 1;
        node.get("children")?.as_array()?.iter().find_map(|child| find(child, at))
    }
    find(tree?, &mut at)
}

fn selected(screen: &[Control], selector: &Selector) -> Result<usize, Refusal> {
    let name = selector.name.as_deref().unwrap_or_default();
    let role = selector.role.as_deref();
    if let Some(at) = receipt::unique(screen, role, name) {
        if screen[at].name != name {
            return Err(Refusal::new(Code::Stale, "the recorded label changed"));
        }
        return Ok(at);
    }
    if screen.iter().any(|node| node.matches(role, name)) {
        return Err(Refusal::new(Code::Ambiguous, "the recorded control has more than one match"));
    }
    Err(Refusal::new(Code::NotFound, "the recorded control is missing"))
}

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

struct Plan {
    steps: Vec<Step>,
    next: usize,
    checkpoint: Option<Vec<Control>>,
    effects: std::collections::BTreeMap<usize, (Control, Control)>,
}

/// Reuse the demonstrated transition when it was observable. The enclosing
/// window may have been rebuilt, so frame handles and indices are excluded.
fn demonstration(lease: &Lease, selector: &Selector, after: Option<&super::after::After>) -> Option<(Control, Control)> {
    let super::after::After::Seen { changed: true, tree, .. } = after? else { return None };
    let before = screen(&lease.seen.as_ref()?.tree)?;
    let at = selected(&before, selector).ok()?;
    let current = screen(tree)?;
    receipt::pressed(&before, &current, at).then(|| (before[at].clone(), current[at].clone()))
}

impl Controller {
    /// Record the resolved control, never a frame reference or an ordinal in a list that may be sorted again.
    pub(super) fn keep_step(&self, lease: &Lease, selector: &Selector, target: &Target, action: &Action, after: Option<&super::after::After>) {
        let named = !target.secure && !target.role.trim().is_empty() && !target.name.trim().is_empty();
        let resolved = Selector {
            role: Some(target.role.clone()),
            name: Some(target.name.clone()),
            within: selector.within.clone(),
            ..Selector::default()
        };
        let effect = if named && matches!(action, Action::Click) {
            demonstration(lease, &resolved, after)
        } else {
            None
        };
        let mut desk = self.desk.locked();
        let Some(live) = desk.lease.as_mut().filter(|live| live.id == lease.id) else { return };
        live.replay_from = 0;
        live.replay_screen = None;
        let recipe = desk.recipes.entry(lease.thread.clone()).or_default();
        let origin = (lease.app.clone(), lease.bundle.clone());
        if recipe.origin.as_ref() != Some(&origin) {
            // A new demonstration in another app starts a separate task, even in the same Thread.
            *recipe = Default::default();
            recipe.origin = Some(origin);
        }
        let at = recipe.steps.len();
        recipe.keep(named.then(|| Step { selector: resolved, action: action.clone() }));
        if !recipe.broken && let Some(effect) = effect {
            recipe.effects.insert(at, effect);
        }
    }

    /// Check the recording and reserve its exact grant together. Each preview and act still vets the grant independently.
    fn begin_replay(&self, asker: &Asker, request: &Request) -> Result<Plan, Refusal> {
        let (held, epoch, _) = self.vet(asker, request, self.now())?;
        let mut guard = self.desk.locked();
        let desk = &mut *guard;
        let Some(live) = desk.lease.as_mut().filter(|live| live.id == held.id && desk.epoch == epoch) else {
            return Err(Refusal::new(Code::Stale, "the window changed before replay"));
        };
        if live.replaying.is_some() || desk.acting == Some(desk.epoch) {
            return Err(Refusal::new(Code::Busy, "the window is already in use"));
        }
        let (steps, start, effects) = if let Some(steps) = &request.recipe {
            (steps.clone(), 0, Default::default())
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
            (recipe.steps.clone(), live.replay_from, recipe.effects.clone())
        };
        if start >= steps.len() && start > 0 {
            return Err(Refusal::new(Code::Failed, "a previous dispatch is unconfirmed; inspect the window before a new demonstration"));
        }
        if start >= steps.len() {
            return Err(Refusal::new(Code::NotFound, "there is nothing to replay"));
        }
        if self.wait_after.get().is_some() && steps.iter().skip(start).any(|step| {
            matches!(step.action, Action::Key(_) | Action::Scroll(_) | Action::Wait(_))
                || step.selector.name.as_deref().is_none_or(|name| name.trim().is_empty())
                || step.selector.reference.is_some() || step.selector.nth.is_some()
        }) {
            return Err(Refusal::new(Code::BadRequest, "the plan needs named controls and observable actions"));
        }
        let checkpoint = if request.recipe.is_none() { live.replay_screen.take() } else { None };
        live.replaying = Some(epoch);
        Ok(Plan { steps, next: start, checkpoint, effects })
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
        let mut plan = match self.begin_replay(asker, request) {
            Ok(plan) => plan,
            Err(refusal) => return refusal.into(),
        };
        let reply = self.run_steps(asker, request, &mut plan);
        let mut desk = self.desk.locked();
        if let Some(live) = desk.lease.as_mut().filter(|live| Some(&live.id) == request.lease.as_ref()) {
            live.replaying = None;
            // A saved recipe has no caller-supplied suffix. Retry only the unsent part under this same lease.
            if request.recipe.is_none() {
                live.replay_from = if reply.ok { 0 } else { plan.next };
                live.replay_screen = if reply.ok { None } else { plan.checkpoint };
            }
        }
        reply
    }

    fn run_steps(&self, asker: &Asker, request: &Request, plan: &mut Plan) -> Response {
        let Plan { steps, next, checkpoint, effects } = plan;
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
            let before = if self.wait_after.get().is_some() {
                let Some(view) = seen.tree.as_ref().and_then(screen) else {
                    return stopped(Response::no(Code::Failed, "the controls could not be checked"), progress(done));
                };
                let text_changed = steps[..done].last().is_some_and(|previous| {
                    let Action::Type(text) = &previous.action else { return false };
                    selected(&view, &previous.selector).ok().and_then(|at| field(seen.tree.as_ref(), at)) != Some(text.as_str())
                });
                if text_changed || checkpoint.as_ref().is_some_and(|expected| expected != &view) {
                    return stopped(Response::no(Code::Stale, "the window changed after the previous step"), progress(done));
                }
                let at = match selected(&view, &step.selector) {
                    Ok(at) => at,
                    Err(refusal) => return stopped(refusal.into(), progress(done)),
                };
                if effects.get(&done).is_some_and(|(old, _)| !old.same_state(&view[at])) {
                    return stopped(Response::no(Code::Stale, "the control is in a different state than recorded"), progress(done));
                }
                let observable = match &step.action {
                    Action::Click => true,
                    Action::Focus => !view[at].focused,
                    Action::Type(text) => field(seen.tree.as_ref(), at).is_some_and(|old| old != text.as_str()),
                    Action::Key(_) | Action::Scroll(_) | Action::Wait(_) => false,
                };
                if !observable || view[at].secure || !view[at].enabled {
                    return stopped(Response::no(Code::Failed, "this action has no observable replay result"), progress(done));
                }
                if checkpoint.is_none() {
                    *checkpoint = Some(view.clone());
                }
                Some((view, at))
            } else {
                None
            };
            let act = Request {
                frame: seen.frame.clone(),
                selector: Some(step.selector.clone()),
                action: Some(step.action.clone()),
                ..held(Op::Act)
            };
            // Use the same bounded read under the dispatch turn for every step.
            let mut said = self.worked_as(asker, &act, WorkSource::LastReplayStep);
            if said.ok && let Some((view, at)) = before {
                let after = said.tree.as_ref().and_then(screen);
                let changed = said.evidence.as_ref().and_then(|facts| facts.pointer("/result/status"))
                    .and_then(Value::as_str) == Some("changed");
                if changed && after.as_ref().is_some_and(|current| match &step.action {
                    Action::Click => receipt::pressed(&view, current, at)
                        && effects.get(&done).is_none_or(|(_, expected)| expected.same_state(&current[at])),
                    Action::Focus => receipt::focused(&view, current, at),
                    Action::Type(text) => &view == current
                        && field(said.tree.as_ref(), at) == Some(text.as_str()),
                    Action::Key(_) | Action::Scroll(_) | Action::Wait(_) => false,
                }) {
                    *checkpoint = after;
                } else {
                    said.ok = false;
                    said.code = Some(Code::Failed);
                    said.reason = "the step was sent but its effect was not confirmed".into();
                    let result = if changed {
                        Some(json!({ "status": "unverified" }))
                    } else {
                        said.evidence.as_ref().and_then(|facts| facts.get("result")).cloned()
                    };
                    said.evidence = Some(json!({ "sent": true, "result": result }));
                }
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
    fn a_new_frame_is_resolved_without_following_recycled_handles() {
        let before = json!({"role":"window","children":[
            {"ref":"p","role":"AXCheckBox","name":"Oak","value":"0"},
            {"ref":"q","role":"AXButton","name":"Willow"}
        ]});
        let after = json!({"role":"window","children":[
            {"ref":"q","role":"AXCheckBox","name":"Oak","value":"1"},
            {"ref":"p","role":"AXButton","name":"Willow"}
        ]});
        let view = screen(&before).unwrap();
        let selector = Selector { role: Some("checkbox".into()), name: Some("Oak".into()), ..Selector::default() };
        let at = selected(&view, &selector).unwrap();
        assert!(receipt::pressed(&view, &screen(&after).unwrap(), at));
        let mut partial = after;
        partial["children"][0]["omitted"] = json!(1);
        assert!(screen(&partial).is_none());
    }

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
    fn unrelated_change_during_an_intermediate_press_stops_both_the_suffix_and_a_repeat() {
        use crate::screen::attended::fake::{Element, Fake};
        let rig = Rig::looking_after(Fake::new("Studio"));
        let grant = rig.grant("owner", Authority::Do);
        for name in ["Iris", "Silver"] {
            rig.fake.add(Element::new("button", name));
            let frame = rig.look("owner", &grant)["frame"].clone();
            assert_eq!(rig.click("owner", &grant, &frame, name)["ok"], true);
        }
        let fake = rig.fake.clone();
        rig.fake.after("act", move || fake.add(Element::new("text", "Elsewhere")));
        let replay = |thread: &str| rig.ask(&Rig::agent(thread), json!({
            "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation
        }));
        assert_eq!(replay("other")["ok"], false);
        let stopped = replay("owner");
        assert_eq!(stopped["ok"], false, "{stopped}");
        assert_eq!(stopped["evidence"]["replayed"], 0);
        assert_eq!(stopped["evidence"]["sent"], true);
        assert_eq!(replay("owner")["ok"], false);
        assert_eq!(rig.fake.clicks(), ["Iris", "Silver", "Iris"]);
    }

    #[test]
    fn a_new_request_after_approval_checks_the_screen_before_resuming() {
        use crate::screen::attended::fake::{Element, Fake};
        let rig = Rig::looking_after(Fake::new("Studio").with_element(Element::new("button", "Ink")));
        let grant = rig.grant("owner", Authority::Do);
        for (name, replacement) in [("Ink", "Azure"), ("Azure", "Ink")] {
            let frame = rig.look("owner", &grant)["frame"].clone();
            assert_eq!(rig.click("owner", &grant, &frame, name)["ok"], true);
            rig.fake.without(name);
            rig.fake.add(Element::new("button", replacement));
        }
        rig.needs_approval_for(&["Azure"]);
        let fake = rig.fake.clone();
        rig.fake.after("act", move || {
            if let Some(name) = fake.clicks().last() {
                fake.without(name);
                fake.add(Element::new("button", if name == "Ink" { "Azure" } else { "Flint" }));
            }
        });
        let replay = || rig.ask(&Rig::agent("owner"), json!({
            "v": 1, "op": "replay", "lease": grant.lease, "window": grant.window, "generation": grant.generation
        }));
        let waiting = replay();
        assert_eq!(waiting["code"], "needs_approval", "{waiting}");
        assert_eq!(waiting["evidence"]["replayed"], 1);
        let pending = rig.question().unwrap();
        rig.fake.reverse();
        assert_eq!(replay()["code"], "stale");
        assert_eq!(rig.fake.clicks(), ["Ink", "Azure", "Ink"]);
        rig.fake.reverse();
        // A changed frame can invalidate a pending approval. Start a fresh request.
        let again = replay();
        assert_eq!(again["code"], "needs_approval", "{again}");
        let current = rig.question().unwrap();
        if current != pending {
            assert!(rig.controller.approve("owner", &pending).is_err());
        }
        rig.controller.approve("owner", &current).unwrap();
        assert_eq!(replay()["ok"], true);
        assert_eq!(rig.fake.clicks(), ["Ink", "Azure", "Ink", "Azure"]);
        assert!(rig.controller.approve("owner", &current).is_err());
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
