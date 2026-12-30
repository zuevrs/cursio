//! Keep the public and host views of a frame together. Only the intersection
//! can identify a control. OCR text alone is never a selector or toggle state.
use super::*;
use super::goal::{Answer, Control, Step, Window};
use super::super::readback;

struct Session<'a, F> {
    controller: &'a Controller,
    thread: &'a str,
    id: &'a Arc<AtomicBool>,
    turn: &'a DelegatedTurn,
    call: &'a mut F,
    origin: (String, String, String),
    seen: Option<Seen>,
    page: Option<Vec<Control>>,
    count: usize,
}

pub(super) fn follow(controller: &Controller, thread: &str, id: &Arc<AtomicBool>, turn: &DelegatedTurn,
    steps: &[Step], stop: &AtomicBool, call: &mut impl FnMut(&Value) -> Value,
) -> Option<SpokenResult> {
    let origin = {
        let desk = controller.desk.locked();
        let lease = suggestion::current(&desk, thread, id, 0)?;
        (lease.id.clone(), lease.window.clone(), lease.generation.clone())
    };
    let mut session = Session { controller, thread, id, turn, call, origin, seen: None, page: None, count: 0 };
    let answer = match goal::run(steps, stop, &mut session) {
        Ok(outcome) => Some(outcome),
        Err(reason) => reason,
    };
    if stop.load(std::sync::atomic::Ordering::Acquire) { return None }
    answer
}

// A question needs neither a delegated plan nor permission to send input.
// Keep both projections bound to one live, unpaused window across the look.
pub(super) fn inspect(controller: &Controller, thread: &str, mark: &str, stop: &AtomicBool,
    call: &mut impl FnMut(&Value) -> Value,
) -> Option<SpokenResult> {
    let snapshot = || {
        let mut desk = controller.desk.locked();
        desk.expire(controller.now());
        let live = desk.lease.as_ref()?;
        if stop.load(std::sync::atomic::Ordering::Acquire) || live.thread != thread || live.scope != Scope::Window
            || live.pause.is_some() || live.replaying.is_some() || desk.slate.pending.is_some() || desk.slate.ticket.is_some()
            || desk.acting == Some(desk.epoch) || crate::screen::attended_agent::mcp::mark_of(&live.id) != mark {
            return None;
        }
        Some(((desk.epoch, live.id.clone(), live.window.clone(), live.generation.clone()), live.used.clone(), live.seen.clone()))
    };
    let (origin, used, _) = snapshot()?;
    let reply = call(&json!({"op":"preview"}));
    let (current, now, seen) = snapshot()?;
    if current != origin || used == now || reply["isError"] != false { return None }
    let seen = seen?;
    let root = suggestion::scoped_tree(&reply, &seen.frame, &origin.2, &origin.3)?;
    let choices = controls(&seen.tree, &root)?;
    match goal::enabled(&choices) { Ok(result) => Some(result), Err(reason) => reason }
}

fn controls(tree: &Value, public: &Value) -> Option<Vec<Control>> {
    let titles = suggestion::public_titles(public)?;
    let mut stack = vec![(tree, true)];
    let mut controls = Vec::new();
    let mut keys = std::collections::HashSet::new();
    while let Some((node, visible)) = stack.pop() {
        let map = node.as_object()?;
        if map.get("omitted").is_some_and(|v| v != 0)
            || ["partial", "truncated"].iter().any(|k| map.get(*k).is_some_and(|v| v != false)) { return None }
        let role = node["role"].as_str().unwrap_or_default();
        let visible = visible && !crate::screen::attended_agent::scoped::is_secure_role(role)
            && ["secure", "protected"].iter().all(|k| map.get(*k).is_none_or(|v| v == false))
            && map.get("enabled").is_none_or(|v| v == true);
        if let Some(children) = map.get("children") {
            stack.extend(children.as_array()?.iter().rev().map(|child| (child, visible)));
        }
        if !button(role) { continue }
        let Some(name) = node["name"].as_str().filter(|s| !s.trim().is_empty()) else { continue };
        let key = node["ref"].as_str()?;
        if key.is_empty() || !keys.insert(key) { return None }
        let available = visible && name.len() <= 96 && !name.contains(char::is_control)
            && titles.get(key).is_some_and(|s| s == name);
        let state = match readback::toggle(node) { Some(0) => Some(false), Some(1) => Some(true), _ => None };
        controls.push(Control { key: key.into(), name: name.into(), role: role.into(),
            toggle: readback::toggle_role(role), state, available });
    }
    Some(controls)
}

fn changed_window(reply: &Value, window: &str) -> bool {
    let Some(body) = reply.pointer("/content/0/text").and_then(Value::as_str)
        .and_then(|s| serde_json::from_str::<Value>(s).ok()) else { return false };
    matches!(body["evidence"]["code"].as_str(), Some("wrong_window" | "window_gone"))
        || body["evidence"]["result"]["status"] == "gone"
        || ["/tree/window", "/evidence/result/window", "/observation/tree/window"].iter()
            .any(|path| body.pointer(path).and_then(Value::as_str).is_some_and(|id| id != window))
}

impl<F: FnMut(&Value) -> Value> Session<'_, F> {
    fn current<'a>(&self, desk: &'a mut Desk) -> Answer<&'a Lease> {
        desk.expire(self.controller.now());
        if desk.slate.pending.is_some() || desk.slate.ticket.is_some() { return Err(None) }
        let lease = suggestion::current(desk, self.thread, self.id, self.count).ok_or(None)?;
        if lease.id != self.origin.0 || lease.generation != self.origin.2 { return Err(None) }
        if lease.window != self.origin.1 { return Err(Some(SpokenResult::NeedsNewWindow)) }
        Ok(lease)
    }
}

impl<F: FnMut(&Value) -> Value> Window for Session<'_, F> {
    fn preview(&mut self) -> Answer<Vec<Control>> {
        if let Some(page) = self.page.take() {
            let mut desk = self.controller.desk.locked();
            if self.current(&mut desk)?.seen != self.seen { return Err(None) }
            return Ok(page);
        }
        let before = self.current(&mut self.controller.desk.locked())?.used.clone();
        let reply = (self.call)(&json!({"op":"preview"}));
        if changed_window(&reply, &self.origin.1) { return Err(Some(SpokenResult::NeedsNewWindow)) }
        if reply["isError"] != false { return Err(None) }
        let seen = {
            let mut desk = self.controller.desk.locked();
            let lease = self.current(&mut desk)?;
            if lease.used == before { return Err(None) }
            lease.seen.clone().ok_or(None)?
        };
        let root = suggestion::scoped_tree(&reply, &seen.frame, &self.origin.1, &self.origin.2).ok_or(None)?;
        let choices = controls(&seen.tree, &root).ok_or(None)?;
        self.seen = Some(seen);
        Ok(choices)
    }

    fn press(&mut self, control: &Control) -> Answer<()> {
        let seen = self.seen.take().ok_or(None)?;
        {
            let mut desk = self.controller.desk.locked();
            let live = self.current(&mut desk)?;
            if live.frame.as_ref() != Some(&seen.frame) || live.seen.as_ref() != Some(&seen) { return Err(None) }
            desk.delegated.get_mut(self.thread).ok_or(None)?.bind_goal(control.name.to_lowercase(),
                seen.frame.clone(), control.key.clone(), control.role.clone(), control.state);
        }
        let request = crate::screen::attended_agent::mcp::resolved_press(&seen.frame, json!({"id":control.key}), true);
        let reply = (self.call)(&request);
        if changed_window(&reply, &self.origin.1) { return Err(Some(SpokenResult::NeedsNewWindow)) }
        if let Some(n) = self.turn.covered_after() { return Err(Some(SpokenResult::Covered(n as u8))) }
        let change = observed_change(&reply);
        let verified = change.as_ref().is_some_and(|body| {
            let effect = body["evidence"]["result"]["effect"].as_str();
            if control.toggle {
                effect == Some("toggled") && control.state.is_some_and(|was| body["evidence"]["result"]["checked"] == !was)
            } else {
                matches!(effect, Some("disabled" | "replaced" | "selection_changed" | "page_changed"))
            }
        });
        if !verified { return Err(Some(SpokenResult::Unverified(control.name.clone()))) }
        self.count += 1;
        let mut desk = self.controller.desk.locked();
        let live = self.current(&mut desk)?;
        // Resolve the next clause against the exact page the adapter confirmed.
        // A later unrelated redraw must not supply a substitute target.
        if control.toggle || change.is_some_and(|body| body["evidence"]["result"]["effect"] == "page_changed") {
            let page = live.seen.as_ref().filter(|p| p.frame != seen.frame && live.frame.as_ref() == Some(&p.frame)).ok_or(None)?;
            let root = suggestion::scoped_tree(&reply, &page.frame, &live.window, &live.generation).ok_or(None)?;
            self.page = Some(controls(&page.tree, &root).ok_or(None)?);
            self.seen = Some(page.clone());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_public_control_with_a_consistent_host_state_can_be_set() {
        let mut host = json!({"role":"AXSwitch","ref":"a","name":"Dark Mode","checked":true});
        let public = json!({"role":"AXSwitch","id":"a","name":"Dark Mode"});
        let one = |host: &Value, public: &Value| controls(host, public).unwrap().pop().unwrap();
        let c = one(&host, &public);
        assert!(c.available && c.toggle && c.state == Some(true));
        host["value"] = json!(0);
        assert_eq!(one(&host, &public).state, None);
        let hidden = json!({"protected":true,"children":[public]});
        assert!(!one(&host, &hidden).available);
        assert!(!one(&host, &json!({"role":"AXButton","id":"b","name":"Dark Mode"})).available);
        assert!(!one(&json!({"role":"AXSecureTextField","children":[host]}), &public).available);
        assert!(controls(&json!({"partial":true,"children":[host]}), &public).is_none());
    }

    #[test]
    fn a_replacement_or_lost_window_requires_another_grant() {
        let reply = |body: Value| json!({"content":[{"type":"text","text":body.to_string()}]});
        assert!(!changed_window(&reply(json!({"tree":{"window":"w"}})), "w"));
        assert!(changed_window(&reply(json!({"tree":{"window":"preferences"}})), "w"));
        assert!(changed_window(&reply(json!({"evidence":{"code":"wrong_window"}})), "w"));
        assert!(changed_window(&reply(json!({"evidence":{"result":{"status":"gone"}}})), "w"));
    }
}
