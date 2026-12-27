//! A delegated goal without literal button titles. Suggestions are never
//! permissions. Review is bound to the exact observation and consumed by
//! this caller only. Normal risk checks still apply to every named press.
use super::*;

fn options(tree: &Value) -> Option<Vec<Target>> {
    let mut list = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut todo = vec![tree];
    while let Some(node) = todo.pop() {
        let map = node.as_object()?;
        if map.get("omitted").is_some_and(|n| n.as_u64() != Some(0))
            || map.get("truncated").is_some_and(|v| v != false) { return None }
        if ["protected", "secure"].iter().any(|key| map.get(*key).is_some_and(|v| v != false)) { continue }
        if let Some(children) = node.get("children") { todo.extend(children.as_array()?.iter().rev()) }
        if !node["role"].as_str().is_some_and(button) { continue }
        let Some(name) = node["name"].as_str().filter(|s| !s.trim().is_empty()) else { continue };
        if !names.insert(name.to_lowercase()) { return None }
        if name.len() > 96 || name.trim() != name || name.contains(char::is_control)
            || node.get("enabled").is_some_and(|v| v != true)
            || node["ref"].as_str().is_none_or(str::is_empty) { continue }
        let target = Target::of(node);
        list.push(target);
        if list.len() > 32 { return None }
    }
    Some(list)
}

fn current<'a>(desk: &'a Desk, thread: &str, id: &Arc<AtomicBool>, index: usize) -> Option<&'a Lease> {
    let plan = desk.delegated.get(thread)?;
    if !Arc::ptr_eq(id, plan.identity()) || !plan.reviewing(desk.epoch, index) { return None }
    desk.lease.as_ref().filter(|l| l.thread == thread && l.authority == Authority::Do && l.scope == Scope::Window
        && l.pause.is_none() && l.replaying.is_none())
}

impl Controller {
    pub(super) fn suggest_steps(&self, thread: &str, id: &Arc<AtomicBool>, turn: &DelegatedTurn,
        advise: &mut dyn FnMut(&[String], &[String]) -> Option<usize>, call: &mut impl FnMut(&Value) -> Value,
    ) -> Option<SpokenResult> {
        let mut used = Vec::<String>::new();
        let trace = std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some();
        for index in 0..8 {
            let stop = || Some(SpokenResult::NeedsTitle(index as u8));
            if call(&json!({"op":"preview"}))["isError"] != false { return None }
            let (mut targets, frame) = {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                let live = current(&desk, thread, id, index)?;
                if desk.slate.pending.is_some() || desk.slate.ticket.is_some() { return None }
                (options(&live.seen.as_ref()?.tree)?, live.frame.clone()?)
            };
            let names: Vec<_> = targets.iter().map(|t| t.name.clone()).collect();
            if trace { println!("Window options {}", names.len()); }
            if names.is_empty() {
                return if index > 0 { Some(SpokenResult::Pressed(index as u8)) } else { stop() }
            }
            // No lock over inference, user review or the adapter.
            let Some(number) = advise(&used, &names) else { return stop() };
            if number == 0 && index > 0 { return Some(SpokenResult::Pressed(index as u8)) }
            if number == 0 || number > targets.len() { return stop() }
            let target = targets.swap_remove(number - 1);
            let label = target.name.to_lowercase();
            if used.iter().any(|s| s.to_lowercase() == label) { return stop() }
            let question = (self.ids)("approval");
            {
                let mut lock = self.desk.locked();
                let desk = &mut *lock;
                let now = self.now();
                desk.expire(now);
                let live = current(desk, thread, id, index)?;
                if live.frame.as_ref() != Some(&frame) || desk.slate.pending.is_some() || desk.slate.ticket.is_some()
                    || desk.slate.declined.as_ref().is_some_and(|no| no.frame == frame && no.lease == live.id) {
                    return None
                }
                let asking = Asking { id: question.clone(), target, kind: "click", why: tr!("Review the suggested button").to_string() };
                desk.slate.pending = Some(Pending {
                    id: question.clone(), lease: live.id.clone(), frame: frame.clone(),
                    fingerprint: approval::suggestion(&question), expires_ms: now.saturating_add(APPROVAL_MS), asking: asking.clone(),
                });
                desk.outbox.push(approval::question(thread, &asking));
            }
            self.flush();
            if trace { println!("Window review requested"); }
            let started = std::time::Instant::now();
            loop {
                {
                    let mut lock = self.desk.locked();
                    let desk = &mut *lock;
                    desk.expire(self.now());
                    let live = current(desk, thread, id, index);
                    let pending = desk.slate.pending.as_ref().is_some_and(|p| p.id == question);
                    let ticket = desk.slate.ticket.as_ref().is_some_and(|t| t.id == question);
                    if !live.is_some_and(|l| l.frame.as_ref() == Some(&frame)) || started.elapsed().as_millis() >= APPROVAL_MS as u128 {
                        if trace {
                            println!("Window review invalidated {}", if live.is_none() { "lease" }
                                else if started.elapsed().as_millis() >= APPROVAL_MS as u128 { "timeout" } else { "frame" });
                        }
                        if pending { desk.slate.withdraw(thread, &mut desk.outbox); }
                        if ticket { desk.slate.ticket = None; }
                        drop(lock);
                        self.flush();
                        return None
                    }
                    if !pending {
                        if trace { println!("Window review {}", if ticket { "answered" } else { "withdrawn" }); }
                        let lease = live?;
                        if !desk.slate.ticket.as_ref().is_some_and(|t| t.id == question && t.lease == lease.id
                            && t.frame == frame && t.fingerprint == approval::suggestion(&question)) { return None }
                        desk.slate.ticket = None;
                        desk.delegated.get_mut(thread)?.reviewed_button(label.clone(), frame.clone());
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            let result = call(&json!({"op":"act","button":label}));
            if let Some(prefix) = turn.covered_after() {
                return (prefix == index).then_some(SpokenResult::Covered(prefix as u8));
            }
            if observed_change(&result).is_none() { return None }
            {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                current(&desk, thread, id, index + 1)?;
            }
            used.push(names[number - 1].clone());
            if trace { println!("Window change verified {}", used.len()); }
        }
        Some(SpokenResult::Pressed(used.len() as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proposals_never_include_inputs_values_disabled_controls_or_protected_children() {
        let button = json!({"role":"AXButton","ref":"a","name":"Autumn","value":"private","enabled":true});
        let tree = json!({"children":[button,{"role":"entry","name":"Alias","value":"private"},
            {"protected":true,"children":[button]}, {"role":"Button","ref":"q","enabled":false,"name":"Pause"}]});
        let choices = options(&tree).unwrap();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].name, "Autumn");
        assert!(options(&json!({"children":[button,button]})).is_none());
        assert!(options(&json!({"children":[button],"truncated":true})).is_none());
    }
}
