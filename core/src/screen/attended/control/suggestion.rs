//! A delegated window goal. Suggestions are never
//! permissions. Review is bound to the exact observation and consumed by
//! this caller only. Normal risk checks still apply to every action.
use super::*;
use crate::screen::attended::{WindowChoice, spoken_text};

#[path = "suggestion/block.rs"]
mod block;
#[cfg(test)]
#[path = "suggestion/action_tests.rs"]
mod action_tests;

// The model sees only the existing public button list and the spoken task.
// Locate the keyboard receiver independently in both projections of this frame.
// Never guess a field by index, move focus or replace existing text.
fn receiver<'a>(tree: &'a Value, key: &str) -> Option<(&'a str, Target)> {
    focused(tree, key, true)
}

fn focused<'a>(tree: &'a Value, key: &str, empty: bool) -> Option<(&'a str, Target)> {
    let mut walk = vec![(tree, true)];
    let mut found = None;
    // Focus can move between two identical empty fields while a button is
    // being reviewed. Such a label cannot identify the original receiver.
    let mut fields = std::collections::HashMap::new();
    while let Some((node, visible)) = walk.pop() {
        let map = node.as_object()?;
        if map.get("omitted").is_some_and(|v| v != 0)
            || ["partial", "truncated"].iter().any(|k| map.get(*k).is_some_and(|v| v != false)) { return None }
        let visible = visible && ["protected", "secure"].iter().all(|k| map.get(*k).is_none_or(|v| v == false))
            && map.get("enabled").is_none_or(|v| v == true);
        if let Some(children) = map.get("children") {
            walk.extend(children.as_array()?.iter().map(|child| (child, visible)));
        }
        if !matches!(node["role"].as_str(), Some("AXTextField" | "AXTextArea" | "Edit")) { continue }
        if let Some(name) = node["name"].as_str() {
            *fields.entry(name.trim().to_lowercase()).or_insert(0usize) += 1;
        }
        if node["focused"] != true { continue }
        let name = node["name"].as_str()?;
        if found.is_some() || !visible || name.trim().is_empty() || name.len() > 96 || name.contains(char::is_control)
            || empty && map.get("value").is_some_and(|v| v != "") { return None }
        let id = node[key].as_str()?;
        if id.trim() != id { return None }
        found = Some((id, Target::of(node)));
    }
    found.filter(|(id, target)| !id.is_empty() && fields.get(&target.name.trim().to_lowercase()) == Some(&1))
}

fn candidate(node: &Value) -> bool {
    node["role"].as_str().is_some_and(button) || node["role"] == "AXScrollArea"
        || node["scrollable"] == true && block::scrollable(&Target::of(node))
}

fn options(tree: &Value) -> Option<Vec<(&str, Target)>> {
    let mut list = Vec::new();
    let mut names = std::collections::HashSet::new();
    let mut handles = std::collections::HashSet::new();
    let mut todo = vec![(tree, true)];
    while let Some((node, visible)) = todo.pop() {
        let map = node.as_object()?;
        if map.get("omitted").is_some_and(|v| v != 0)
            || ["partial", "truncated"].iter().any(|key| map.get(*key).is_some_and(|v| v != false)) { return None }
        let handle = match map.get("ref") {
            Some(value) => {
                let key = value.as_str()?;
                if key.trim().is_empty() || !handles.insert(key) { return None }
                Some(key)
            }
            None => None,
        };
        let visible = visible && ["protected", "secure"].iter().all(|key| map.get(*key).is_none_or(|v| v == false))
            && map.get("enabled").is_none_or(|v| v == true);
        if let Some(children) = node.get("children") {
            todo.extend(children.as_array()?.iter().rev().map(|child| (child, visible)));
        }
        if !candidate(node) { continue }
        let Some(name) = node["name"].as_str().filter(|s| !s.trim().is_empty()) else { continue };
        // Named dispatch matches even an unavailable sibling after trimming.
        if !names.insert(name.trim().to_lowercase()) { return None }
        if !visible || name.len() > 96 || name.trim() != name || name.contains(char::is_control) { continue }
        let Some(key) = handle else { continue };
        list.push((key, Target::of(node)));
        if list.len() > 32 { return None }
    }
    Some(list)
}

// The adapter can hide additional controls, including secret-looking
// labels and descendants of secure fields. It can only narrow the host list.
pub(super) fn scoped_tree(reply: &Value, frame: &str, window: &str, generation: &str) -> Option<Value> {
    let [part] = reply.get("content")?.as_array()?.as_slice() else { return None };
    if part["type"] != "text" { return None }
    let body: Value = serde_json::from_str(part["text"].as_str()?).ok()?;
    let tree = &body["tree"];
    if body["ok"] != true || tree["frame"] != frame || tree["truncated"] != false
        || tree["scope"] != "window" || tree["window"] != window || tree["generation"] != generation { return None }
    Some(tree["root"].clone())
}

pub(super) fn public_titles(root: &Value) -> Option<std::collections::HashMap<String, String>> {
    let mut titles = std::collections::HashMap::new();
    let mut nodes = vec![(root, true)];
    while let Some((node, visible)) = nodes.pop() {
        let map = node.as_object()?;
        if map.get("omitted").is_some_and(|v| v != 0) { return None }
        let visible = visible && map.get("protected").is_none_or(|v| v == false)
            && map.get("enabled").is_none_or(|v| v == true);
        if let Some(children) = node.get("children") {
            nodes.extend(children.as_array()?.iter().map(|child| (child, visible)));
        }
        if visible && candidate(node) {
            let key = node["id"].as_str()?;
            let Some(name) = node.get("name") else { continue };
            if titles.insert(key.to_owned(), name.as_str()?.to_owned()).is_some() { return None }
        }
    }
    Some(titles)
}

pub(super) fn current<'a>(desk: &'a Desk, thread: &str, id: &Arc<AtomicBool>, index: usize) -> Option<&'a Lease> {
    let plan = desk.delegated.get(thread)?;
    if !Arc::ptr_eq(id, plan.identity()) || !plan.reviewing(desk.epoch, index) { return None }
    desk.lease.as_ref().filter(|l| l.thread == thread && l.authority == Authority::Do && l.scope == Scope::Window
        && l.pause.is_none() && l.replaying.is_none())
}

const MAX_SUGGESTED_STEPS: usize = 10;

/// Bind every target to the original observation before asking for the first approval.
/// Each proposal is resolved again against its own fresh preview in suggest_steps.
fn bind_sequence(steps: Vec<WindowChoice>, words: &str, used: &[Option<String>],
                 targets: &[(&str, Target)], field: Option<&(String, Target)>)
    -> Option<std::collections::VecDeque<block::Proposal>>
{
    if steps.is_empty() || steps.len() > MAX_SUGGESTED_STEPS.saturating_sub(used.len()) { return None }
    let mut pressed: std::collections::HashSet<_> = used.iter().flatten().map(|name| name.to_lowercase()).collect();
    let mut entered = false;
    let mut queue = std::collections::VecDeque::with_capacity(steps.len());
    for step in steps {
        match &step {
            WindowChoice::Press(n) => {
                let (_, target) = targets.get(n.checked_sub(1)?)?;
                if !pressed.insert(target.name.to_lowercase()) { return None }
            }
            WindowChoice::TypeText(_) if entered => return None,
            WindowChoice::TypeText(_) => entered = true,
            _ => {}
        }
        // The small-block binder verifies the action and its receiver. The turn-wide
        // budget and duplicate checks above also apply across binding calls.
        queue.extend(block::bind(vec![step], words, &[], targets, field)?);
    }
    Some(queue)
}

impl Controller {
    pub(super) fn suggest_steps(&self, thread: &str, id: &Arc<AtomicBool>, turn: &DelegatedTurn, words: &str,
        advise: &mut crate::screen::attended::Adviser<'_>, call: &mut impl FnMut(&Value) -> Value,
    ) -> Option<SpokenResult> {
        let mut used: Vec<Option<String>> = Vec::new();
        let trace = std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some();
        let mut remaining = std::collections::VecDeque::<block::Proposal>::new();
        let mut completes = false;
        let mut origin = None;
        loop {
            let index = used.len();
            let stop = || Some(SpokenResult::NeedsTitle(index as u8));
            let (lease_id, window, generation, before) = {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                let live = current(&desk, thread, id, index)?;
                if desk.slate.pending.is_some() || desk.slate.ticket.is_some() { return None }
                (live.id.clone(), live.window.clone(), live.generation.clone(), live.used.clone())
            };
            let scope = (&lease_id, &window, &generation);
            if let Some((lease, owner, build)) = &origin {
                if scope != (lease, owner, build) { return None }
            } else {
                origin = Some((lease_id.clone(), window.clone(), generation.clone()));
            }
            let preview = call(&json!({"op":"preview"}));
            if preview["isError"] != false { return stop() }
            let seen = {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                let live = current(&desk, thread, id, index)?;
                if desk.slate.pending.is_some() || desk.slate.ticket.is_some() { return None }
                if live.id != lease_id || live.window != window || live.generation != generation { return None }
                // A direct controller look may return just its acknowledgement.
                // Never reuse a cached observation on a no-op callback.
                if live.used == before { return stop() }
                live.seen.clone()?
            };
            let frame = seen.frame.clone();
            let Some(mut targets) = options(&seen.tree) else { return stop() };
            let mut field = None;
            let mut can_type = false;
            if preview.get("content").is_some() {
                let Some(root) = scoped_tree(&preview, &frame, &window, &generation) else { return stop() };
                let Some(public) = public_titles(&root) else { return stop() };
                can_type = receiver(&seen.tree, "ref").is_some() && receiver(&root, "id").is_some();
                if let (Some((key, target)), Some((visible, other))) = (focused(&seen.tree, "ref", false), focused(&root, "id", false))
                    && key == visible && target.name == other.name && target.role == other.role {
                    field = Some((key.to_owned(), target));
                }
                targets.retain(|(key, target)| public.get(*key) == Some(&target.name));
            } else if preview.as_object()?.len() != 1 {
                return stop()
            }
            let unchanged = |live: &Lease| live.id == lease_id && live.window == window && live.generation == generation
                && live.frame.as_ref() == Some(&frame) && live.seen.as_ref() == Some(&seen);
            {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                if desk.slate.pending.is_some() || desk.slate.ticket.is_some()
                    || !unchanged(current(&desk, thread, id, index)?) { return stop() }
            }
            let names: Vec<_> = targets.iter().map(|(_, t)| t.name.clone()).collect();
            if trace { println!("Window options {}", names.len()); }
            if names.is_empty() && field.is_none() { return stop() }
            // No lock over inference, user review or the adapter.
            let choice = if let Some(next) = remaining.pop_front() {
                let Some(action) = next.resolve(&targets, field.as_ref()) else { return stop() };
                action
            } else {
                let Some((choice, last)) = advise(&used, &names) else { return stop() };
                completes = last;
                if let WindowChoice::Block(steps) = choice {
                    if !can_type && steps.iter().any(|step| matches!(step, WindowChoice::TypeText(_))) { return stop() }
                    let Some(queue) = bind_sequence(steps, words, &used, &targets, field.as_ref()) else { return stop() };
                    remaining = queue;
                    let Some(action) = remaining.pop_front()?.resolve(&targets, field.as_ref()) else { return stop() };
                    action
                } else {
                    choice
                }
            };
            let last = completes && remaining.is_empty();
            // Completion also belongs to this turn and this ordered observation.
            if choice == WindowChoice::Finish && last && index > 0 {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                let live = current(&desk, thread, id, index)?;
                if desk.slate.pending.is_some() || desk.slate.ticket.is_some() || !unchanged(live) { return stop() }
                return Some(SpokenResult::Pressed(index as u8))
            }
            if index >= MAX_SUGGESTED_STEPS { return stop() }
            let (target, entry, args, title) = match choice {
                WindowChoice::Press(n) if (1..=targets.len()).contains(&n) => {
                    let (key, target) = targets.swap_remove(n - 1);
                    if !button(&target.role) { return stop() }
                    let label = target.name.to_lowercase();
                    if used.iter().flatten().any(|s| s.to_lowercase() == label) { return stop() }
                    if preview.get("content").is_some() {
                        let args = json!({"op":"act","frame":frame,"selector":{"id":key},"action":{"kind":"press"}});
                        let entry = Some((key.to_owned(), target.role.clone(), Action::Click));
                        (target, entry, args, Some(names[n - 1].clone()))
                    } else {
                        (target, None, json!({"op":"act","button":label}), Some(names[n - 1].clone()))
                    }
                }
                WindowChoice::TypeText(value) if can_type && spoken_text(words, &value) => {
                    let Some((key, target)) = field else { return stop() };
                    let args = json!({"op":"act","frame":frame,"selector":{"id":key},
                        "action":{"kind":"set_value","value":value}});
                    let entry = Some((key, target.role.clone(), Action::Type(value)));
                    (target, entry, args, None)
                }
                WindowChoice::PressKey { chord } => {
                    let key = crate::screen::attended_guard::reviewed_chord(&chord)?;
                    let (reference, target) = field?;
                    let args = json!({"op":"act","frame":frame,"selector":{"id":reference},"action":{"kind":"press_key","chord":chord}});
                    let entry = Some((reference, target.role.clone(), Action::Key(vec![key])));
                    (target, entry, args, None)
                }
                WindowChoice::Scroll { target, delta: delta @ (-1 | 1) } => {
                    let (reference, area) = targets.get(target.checked_sub(1)?)?;
                    if !block::scrollable(area) { return stop() }
                    let args = json!({"op":"act","frame":frame,"selector":{"id":reference},"action":{"kind":"scroll","delta":delta}});
                    (area.clone(), Some((reference.to_string(), area.role.clone(), Action::Scroll(delta.into()))), args, None)
                }
                WindowChoice::Wait { ms: ms @ 50..=3000 } => {
                    let (reference, anchor) = field.or_else(|| targets.first().map(|(id, t)| (id.to_string(), t.clone())))?;
                    let args = json!({"op":"act","frame":frame,"selector":{"id":reference},"action":{"kind":"wait","ms":ms}});
                    let entry = Some((reference, anchor.role.clone(), Action::Wait(ms)));
                    (anchor, entry, args, None)
                }
                _ => return stop(),
            };
            let label = target.name.to_lowercase();
            let question = (self.ids)("approval");
            #[cfg(target_os = "macos")]
            let review = if self.live_window {
                let held = crate::screen::attended_mac::review::begin(thread, &lease_id, &window, &generation);
                if trace { println!("Window interlock {}", if held.is_some() { "held" } else { "unavailable" }); }
                Some(held?)
            } else { None };
            {
                let mut lock = self.desk.locked();
                let desk = &mut *lock;
                let now = self.now();
                desk.expire(now);
                let live = current(desk, thread, id, index)?;
                if !unchanged(live) || desk.slate.pending.is_some() || desk.slate.ticket.is_some()
                    || desk.slate.declined.as_ref().is_some_and(|no| no.frame == frame && no.lease == live.id) {
                    return None
                }
                let action = entry.as_ref().map(|(_, _, a)| a).unwrap_or(&Action::Click);
                let kind = action.kind();
                let why = match action {
                    Action::Type(_) => tr!("Enter the spoken text in the focused field"),
                    Action::Click => tr!("Review the suggested button"),
                    _ => tr!("Review the suggested action"),
                };
                let review = crate::screen::attended::Review::new(&target, kind, action);
                let asking = Asking { id: question.clone(), target, kind, why: why.to_string() };
                desk.slate.pending = Some(Pending {
                    review, id: question.clone(), lease: live.id.clone(), frame: frame.clone(),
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
                    if !live.is_some_and(unchanged) || started.elapsed().as_millis() >= APPROVAL_MS as u128 {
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
                        desk.delegated.get_mut(thread)?.reviewed_action(label, frame.clone(), question, entry);
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            #[cfg(target_os = "macos")]
            if review.is_some_and(|hold| !hold.answered()) {
                if trace { println!("Window interlock interrupted"); }
                return None
            }
            let result = call(&args);
            if let Some(prefix) = turn.covered_after() {
                return (prefix == index).then_some(SpokenResult::Covered(prefix as u8));
            }
            let receipt = observed_change(&result)?;
            let effect = &receipt["evidence"]["result"]["effect"];
            let matches = match args["action"]["kind"].as_str() {
                Some("set_value") => effect == "text_entered",
                Some("scroll") => effect == "scrolled",
                Some("wait") => effect == "waited",
                Some("press_key") => effect == "key_sent",
                _ => matches!(effect.as_str(), Some("disabled" | "replaced" | "selection_changed" | "page_changed" | "toggled")),
            };
            if !matches { return None }
            {
                let mut desk = self.desk.locked();
                desk.expire(self.now());
                current(&desk, thread, id, index + 1)?;
            }
            used.push(title);
            if trace { println!("Window change verified {}", used.len()); }
            // Stop only after the observed effect and the current lease agree.
            // Do not offer an extra action on the resulting screen.
            if last { return Some(SpokenResult::Pressed(used.len() as u8)) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adviser_cannot_recover_protected_or_old_titles_from_the_host_tree() {
        let scoped_titles = |reply: &Value, frame: &str, window: &str, generation: &str| {
            public_titles(&scoped_tree(reply, frame, window, generation)?)
        };
        let root = json!({"children":[{"role":"AXButton","id":"slot","name":"Panel","protected":true},
            {"role":"button","id":"child","name":"Inspect","value":"unrelated"}]});
        let preview = |tree: Value| json!({"content":[{"type":"text","text":json!({"ok":true,"tree":tree}).to_string()}]});
        let tree = json!({"root":root,"scope":"window","frame":"f","window":"w","generation":"g","truncated":false});
        let reply = preview(tree.clone());
        let safe = scoped_titles(&reply, "f", "w", "g").unwrap();
        assert_eq!(safe.len(), 1);
        assert_eq!(safe["child"], "Inspect");
        assert!(scoped_titles(&reply, "next", "w", "g").is_none());
        assert!(scoped_titles(&reply, "f", "other", "g").is_none());
        assert!(scoped_titles(&reply, "f", "w", "old").is_none());
        let mut cut = tree;
        cut["truncated"] = true.into();
        assert!(scoped_titles(&preview(cut), "f", "w", "g").is_none());
    }

    #[test]
    fn only_unique_addressable_titles_in_tree_order_can_be_numbered() {
        let first = json!({"role":"Button","name":"Découpe","ref":"a"});
        let second = json!({"role":"AXButton","name":"Blend","ref":"b"});
        let tree = json!({"children":[{"children":[first]},second]});
        let targets = options(&tree).unwrap();
        assert_eq!(targets.iter().map(|(_, t)| t.name.as_str()).collect::<Vec<_>>(), ["Découpe", "Blend"]);
        for sibling in [
            json!({"role":"button","name":" DÉCOUPE ","ref":"c","enabled":false}),
            json!({"role":"button","name":"découpe"}),
            json!({"role":"entry","ref":"a"}),
            json!({"children":{},"secure":true}),
            json!({"omitted":1}),
        ] {
            assert!(options(&json!({"children":[first,sibling]})).is_none());
        }
        for key in ["secure", "protected", "enabled"] {
            let branch = json!({(key):"invalid","children":[first]});
            assert!(options(&branch).unwrap().is_empty());
        }
    }

    #[test]
    fn only_one_focused_empty_ordinary_field_can_receive_speech() {
        let field = json!({"role":"AXTextField","name":"Location","ref":"8","focused":true,"enabled":true});
        assert_eq!(receiver(&field, "ref").unwrap().0, "8");
        for (key, value) in [("role", json!("AXSecureTextField")), ("value", json!("present")),
            ("enabled", json!(false)), ("focused", json!(false)), ("protected", json!(true)), ("name", json!(""))] {
            let mut changed = field.clone();
            changed[key] = value;
            assert!(receiver(&changed, "ref").is_none());
        }
        let mut sibling = field.clone();
        sibling["focused"] = false.into();
        sibling["ref"] = "other".into();
        assert!(receiver(&json!({"children":[field, sibling]}), "ref").is_none());
        for tree in [json!({"children":[field, field]}), json!({"children":[field],"truncated":true}),
            json!({"children":[field],"protected":true})] {
            assert!(receiver(&tree, "ref").is_none());
        }
        assert!(spoken_text("Назови встречу Зелёный Луг", "Зелёный Луг"));
        assert!(!spoken_text("Назови встречу Зелёный Луг", "Отправить"));
        assert!(!spoken_text("a\nb", "a\nb"));
    }

    #[test]
    fn proposals_never_include_inputs_values_disabled_controls_or_protected_children() {
        let button = json!({"role":"AXButton","ref":"a","name":"Autumn","value":"private","enabled":true});
        let tree = json!({"children":[button,{"role":"entry","name":"Alias","value":"private"},
            {"protected":true,"children":[{"role":"button","name":"Secret","ref":"b"}]}, {"role":"Button","ref":"q","enabled":false,"name":"Pause"}]});
        let choices = options(&tree).unwrap();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].1.name, "Autumn");
        assert!(options(&json!({"children":[button,button]})).is_none());
        assert!(options(&json!({"children":[button],"truncated":true})).is_none());
    }
}

#[test]
fn one_inference_still_requires_a_new_decision_after_every_verified_change() {
    use crate::screen::attended::{fake::{Element, Fake}, rig::Rig};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use WindowChoice::{Block, Press};

    let owner = "operator";
    for interrupt in [true, false] {
        let mut app = Fake::new("Palette");
        let titles = ["Amber", "Quartz", "Jade", "Violet", "Coral", "Sand", "Ivory", "Slate", "Ruby", "Spruce"];
        for title in titles { app = app.with_element(Element::new("button", title)); }
        let rig = Rig::over(app);
        let grant = rig.grant(owner, Authority::Do);
        let mark = crate::screen::attended_agent::mcp::mark_of(&grant.lease);
        let weak = Arc::downgrade(&rig.controller);
        let reviews = Arc::new(AtomicUsize::new(0));
        let count = reviews.clone();
        rig.controller.subscribe(move |event| {
            if let Event::Approval { id, .. } = event {
                let controller = weak.upgrade().unwrap();
                if count.fetch_add(1, Ordering::SeqCst) == 1 && interrupt {
                    controller.decline(owner, id).unwrap();
                } else {
                    controller.approve(owner, id).unwrap();
                }
            }
        });
        let mut previews = 0;
        let result = rig.controller.follow_window_goal(owner, &mark, "Adjust the palette for printing",
            Arc::new(AtomicBool::new(false)), Some(&mut |used, names| {
                assert!(used.is_empty());
                let steps = titles.iter().rev().map(|title| Press(names.iter().position(|name| name == *title).unwrap() + 1));
                Some((Block(steps.collect()), true))
            }), |args| {
                if args["op"] == "preview" {
                    previews += 1;
                    assert_eq!(rig.look(owner, &grant)["ok"], true);
                    return json!({"isError":false});
                }
                rig.controller.delegated_call(owner, args, || {
                    let seen = rig.look(owner, &grant);
                    // Like named_press, resolve the case-folded lookup to the actual native title.
                    let key = args["button"].as_str().unwrap();
                    let title = titles.iter().copied().find(|name| name.to_lowercase() == key).unwrap();
                    assert_eq!(rig.click(owner, &grant, &seen["frame"], title)["ok"], true);
                    let data = json!({"ok":true,"evidence":{"next":"check_goal","result":{"status":"changed","effect":"disabled"}}});
                    json!({"isError":false,"content":[{"type":"text","text":data.to_string()}]})
                })
            });
        assert_eq!(reviews.load(Ordering::SeqCst), previews);
        if interrupt {
            assert_eq!(previews, 2);
            assert_eq!(rig.fake.clicks(), ["Spruce"]);
            assert!(result.is_none());
        } else {
            assert_eq!(previews, titles.len());
            assert_eq!(rig.fake.clicks(), titles.into_iter().rev().collect::<Vec<_>>());
            assert_eq!(result, Some(SpokenResult::Pressed(10)));
        }
    }
}

#[test]
fn the_whole_sequence_must_fit_before_review_starts() {
    use WindowChoice::Press;
    let targets: Vec<_> = (1..=11).map(|i| ("id", Target {
        role: "Button".into(), name: i.to_string(), ..Target::default()
    })).collect();
    let bind = |steps, used: &[Option<String>]| bind_sequence(steps, "", used, &targets, None);
    assert!(bind(vec![], &[]).is_none());
    assert!(bind((1..=11).map(Press).collect(), &[]).is_none());
    assert!(bind((1..=10).map(Press).collect(), &[None]).is_none());
    assert!(bind((1..=9).map(Press).collect(), &[None]).is_some());
    assert!(bind(vec![Press(1), Press(2), Press(3), Press(1)], &[]).is_none());
    assert!(bind(vec![Press(1)], &[Some("1".into())]).is_none());
}
