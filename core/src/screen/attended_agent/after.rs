//! What the agent is told of the window after a step that worked it: not only that the step was done, but what the window showed once it was.
//!
//! The core presses and then looks again, and says what the look came to (`evidence.result`: `changed`, `unchanged`, `gone` or `unverified`, and why where nothing could be
//! seen) with the tree of that look. This reads that tree the way every tree is read (`scoped::scope`: nothing protected, nothing placed, every word marked as the window's own),
//! finds the element that was worked and what came and went in the window, and gives the agent that in a few words. The tree itself is not given on and its frame never
//! authorizes another step: what the agent acts on next it looks at again.
//!
//! A step that was done is always answered with a result, so that no answer to a step is a bare yes: where the core did not look, or the look cannot be read, the result is
//! `unverified` and says so. `unchanged` is no failure (a step may show nothing, or take a moment): it only says that the window looks as it did.

use super::request::{Kind, Request, clean};
use crate::screen::attended::control::readback::toggle_role;
use super::scoped::{Frame, NOTE, Node, same, scope};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// The most elements that are named, of those that came and of those that went, each.
const MOST_NAMED: usize = 6;

/// The longest name of such an element.
const MOST_NAME: usize = 80;

/// The longest words of why nothing is known of what the step did.
const MOST_WHY: usize = 240;

/// What the core said when it was not asked, or said nothing of: the step was done and nobody looked.
const NOT_LOOKED: &str = "the window was not looked at after the step: look again before you rely on it";

// Host metadata is optional on older boundaries. When supplied it must
// corroborate the observed tree and the dispatch that requested it.
pub(super) fn same_share(said: &Value, request: &Request) -> bool {
    let evidence = &said["evidence"];
    let tree = &said["tree"];
    let agrees = |part: &Value, key: &str, expected: Option<&str>| {
        part.get(key).is_none_or(|id| id.is_string() && id.as_str() == expected)
    };
    // The Mac link puts the application's display details in evidence.window.
    // They describe a bound tree, never establish or override its identity.
    let details = evidence.get("window").and_then(Value::as_object).is_some_and(|fields| {
        fields.len() == 2 && fields.get("app").is_some_and(Value::is_string) && fields.get("title").is_some_and(Value::is_string)
            && tree["window"].is_string() && (request.window.as_deref() == tree["window"].as_str()
                || (request.scope == super::Scope::Display && request.window.is_none()))
            && tree["generation"].is_string() && tree["generation"].as_str() == request.generation.as_deref()
    });
    if said.get("evidence").is_some_and(|part| !part.is_object())
        || evidence.get("result").is_some_and(|part| !part.is_object())
        || !agrees(said, "window", request.window.as_deref())
        || !agrees(&evidence["result"], "window", request.window.as_deref())
        || !(details || agrees(evidence, "window", request.window.as_deref()))
        || [said, evidence, tree].iter().any(|part| part.get("code").is_some())
        || request.action.is_none() && evidence.get("result").is_some()
    {
        return false;
    }
    // The tree's own generation and window are checked by scope, which
    // preserves the core's reported status even when comparison fails.
    [said, evidence, &evidence["result"]].into_iter().all(|part| {
        agrees(part, "generation", request.generation.as_deref())
            && (said.get("tree").is_none() || agrees(part, "frame", tree["frame"].as_str()))
    }) && [said, evidence, &evidence["result"], tree].into_iter().all(|part| {
        agrees(part, "thread", Some(&request.thread)) && agrees(part, "lease", request.lease.as_deref())
            && agrees(part, "scope", Some(request.scope.word()))
            && agrees(part, "state", Some("running"))
            && part.get("ok").is_none_or(|ok| ok == true)
            && part.get("error").is_none()
            && ["partial", "truncated"].iter().all(|key| part.get(*key).is_none_or(|flag| flag == false))
            && part.get("verified").is_none_or(|flag| flag == true)
    })
}

pub(super) fn missing_readback(said: &Value, request: &Request, node: &Node) -> bool {
    said["ok"] == true && said.get("tree").is_none() && matches_request(said, request)
        && said["evidence"].get("target").is_none_or(|target| dispatch_target(target, node))
        && (said["evidence"]["done"] == "press" || said["evidence"]["sent"] == true)
        && said["evidence"].get("result").is_none_or(|result| result["status"] == "unverified")
}

fn matches_request(said: &Value, request: &Request) -> bool {
    let evidence = &said["evidence"];
    same_share(said, request)
        && evidence.get("sent").is_none_or(|sent| sent == true)
        && evidence.get("done").is_none_or(|done| request.action.as_ref().is_some_and(|action| done == action.kind.word()))
}

// Keep the full scoped identities only until the separate preview has been
// reconciled. The display names in the public receipt may be shortened.
#[derive(Default)]
pub(super) struct Observation {
    pub result: Value,
    pub frame: Option<Frame>,
    pub dispatch_only: bool,
}

impl Observation {
    fn unknown() -> Self {
        Self { result: json!({"status":"unverified", "why":NOT_LOOKED}), ..Self::default() }
    }
}

/// The result of a step that was done, for `evidence.result` of the answer to the agent: what the core said it came to, and, where the window was seen, the element that was worked
/// as it is now (`before` is the frame the step was made in, `node` the element and `alike` which of its likes it was) and what came and went.
pub(super) fn of(said: &Value, request: &Request, before: Option<&Frame>, node: &Node, alike: Option<usize>) -> Observation {
    let mut observation = Observation::default();
    let told = said.get("evidence").and_then(|evidence| evidence.get("result")).and_then(Value::as_object);
    let word = |key: &str| told.and_then(|told| told.get(key)).and_then(Value::as_str).map(|text| clean(text, MOST_WHY)).filter(|text| !text.is_empty());
    let mut out = Map::new();
    if said["ok"] != true || !matches_request(said, request) {
        return Observation::unknown();
    }
    // Protocol tokens must match exactly. Cleaning display text can turn a malformed token into a valid one.
    match told.and_then(|result| result.get("status")).and_then(Value::as_str) {
        Some(status @ ("changed" | "unchanged")) => {
            let result = &said["evidence"]["result"];
            if result.get("why").is_some() || result.get("code").is_some()
                || request.action.as_ref().is_some_and(|action| matches!(action.kind, Kind::Press | Kind::SetValue | Kind::Scroll | Kind::PressKey))
                    && said["evidence"].get("target").is_some_and(|target| !dispatch_target(target, node))
            {
                return Observation::unknown();
            }
            out.insert("status".into(), status.into());
            match seen(said, request, before, node, alike, status == "changed") {
                Ok((facts, frame)) => {
                    out.extend(facts);
                    observation.frame = frame;
                }
                Err(why) => {
                    out.insert("why".into(), clean(&why, MOST_WHY).into());
                }
            }
        }
        Some("gone") => {
            out.insert("status".into(), "gone".into());
            out.insert("why".into(), word("why").unwrap_or_else(|| "the window is not there any more".to_string()).into());
        }
        Some("unverified") => {
            out.insert("status".into(), "unverified".into());
            out.insert("why".into(), word("why").unwrap_or_else(|| NOT_LOOKED.to_string()).into());
            if let Some(code) = word("code") {
                out.insert("code".into(), code.into());
            }
        }
        _ => {
            if said.pointer("/evidence/result").is_none() && said.get("tree").is_none() && said.pointer("/evidence/done").is_some() {
                observation.dispatch_only = true;
            }
            out.insert("status".into(), "unverified".into());
            out.insert("why".into(), NOT_LOOKED.into());
        }
    }
    observation.result = Value::Object(out);
    observation
}

// The native link describes the dispatched element in the original frame.
// Its handle cannot identify the replacement in the subsequent tree.
fn dispatch_target(target: &Value, node: &Node) -> bool {
    target.is_object()
        && ["ref", "id"].iter().all(|key| target.get(*key).is_none_or(|id| id == node.id.as_str()))
        && target.get("role").is_none_or(|role| role == node.role.as_str())
        && target.get("name").is_none_or(|name| name == node.name.as_str())
        && target.get("enabled").is_none_or(|enabled| enabled == node.enabled)
        && ["secure", "protected"].iter().all(|key| target.get(*key).is_none_or(|flag| flag == false))
}

// A flattened sequence can stay identical while a control moves to another
// group. Compare the enclosing roles and labels, never their transient ids.
fn context<'a>(frame: &'a Frame, node: &Node) -> impl Iterator<Item = (&'a str, &'a str, bool, bool)> {
    let mut parent = node.parent;
    std::iter::from_fn(move || {
        let ancestor = frame.nodes.get(parent?)?;
        parent = ancestor.parent;
        Some((ancestor.role.as_str(), ancestor.name.as_str(), ancestor.enabled, ancestor.protected))
    })
}

// A transient disable may have ended by the separate preview. Compare
// identities in context, without relying on frame-local ids or shortened labels.
pub(super) fn consistent(receipt: &Frame, fresh: &Frame, result: &Value) -> bool {
    let mut previous = receipt.nodes.iter().filter(|node| button(node));
    let mut current = fresh.nodes.iter().filter(|node| button(node));
    if fresh.superseded || fresh.partial || receipt.partial || fresh.scope != receipt.scope
        || fresh.window != receipt.window || fresh.generation != receipt.generation
        || fresh.id == receipt.id && fresh.nodes != receipt.nodes
    {
        return false;
    }
    if result["effect"] == "toggled" {
        let switches = |n: &&Node| toggle_role(&n.role);
        return receipt.nodes.iter().filter(switches).map(|n| (&n.role, &n.name, n.toggle, n.protected, n.parent))
            .eq(fresh.nodes.iter().filter(switches).map(|n| (&n.role, &n.name, n.toggle, n.protected, n.parent)))
            && receipt.nodes.iter().filter(switches).zip(fresh.nodes.iter().filter(switches))
                .all(|(a, b)| context(receipt, a).eq(context(fresh, b)));
    }
    if matches!(result["effect"].as_str(), Some("page_changed" | "selection_changed")) {
        // A different page has no corresponding button to fall back on.
        // Require a second complete observation, including non-button roles.
        let signature = |node: &Node| (node.parent, node.enabled, node.protected, node.toggle);
        return fresh.nodes.len() == receipt.nodes.len() && receipt.nodes.iter().zip(&fresh.nodes)
            .all(|(a, b)| a.role == b.role && a.name == b.name && a.label == b.label && signature(a) == signature(b));
    }
    loop {
        match (previous.next(), current.next()) {
            (None, None) => return true,
            (Some(old), Some(new)) if old.role == new.role && old.protected == new.protected
                && context(receipt, old).eq(context(fresh, new)) => {
                if old.name == new.name && old.enabled == new.enabled {
                    continue;
                }
                // A busy control can become a different available control between reads.
                // Keep the original receipt. Only the preview can supply a new selector.
                if result["effect"] != "disabled" || old.enabled || !new.enabled || old.protected
                    || result["target"]["name"] != old.name || new.name.trim().is_empty()
                    || !unique_button(receipt, old) || !unique_button(fresh, new)
                    || old.name != new.name && same(&old.name, &new.name)
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Keep the dispatch receipt distinct from what the readback actually proved.
/// A lost acknowledgement is never permission to send another input.
pub(super) fn outcome(answer: &mut Value) {
    let evidence = &mut answer["evidence"];
    let sent = evidence["dispatch"] == "sent" || evidence["sent"] == true;
    let unknown = evidence["dispatch"] == "unknown";
    let settled = evidence["next"] == "check_goal";
    let effect = match evidence["result"]["status"].as_str() {
        Some("changed") if settled => "changed",
        Some("unchanged") if settled => "unchanged",
        Some("gone") => "gone",
        _ => "unverified",
    };
    if !sent && !unknown {
        evidence["dispatch"] = "not_sent".into();
        let code = match evidence["code"].as_str() {
            Some("stale" | "wrong_frame" | "look_first" | "no_match" | "incomplete") => "stale_frame",
            Some("ambiguous") => "ambiguous_target",
            Some("disabled") => "disabled",
            Some("protected") => "protected_input",
            Some("view_only" | "unbound" | "no_lease" | "paused" | "revoked" | "expired" | "bot" | "unwired") => "no_access",
            _ => "",
        };
        if !code.is_empty() && evidence.get("next_step").is_none() {
            evidence["next_step"] = super::visual::next_step(code);
        }
    } else if !settled {
        evidence["recovery"] = "observe_only_do_not_repeat".into();
    }
    if unknown { evidence["partial_input_possible"] = true.into(); }
    evidence["dispatched"] = sent.into();
    evidence["completed_steps"] = usize::from(sent).into();
    evidence["effect"] = effect.into();
    let observation = evidence["result"]["observation_id"].clone();
    answer["dispatched"] = sent.into();
    answer["completed_steps"] = usize::from(sent).into();
    answer["effect"] = effect.into();
    answer["retryable"] = false.into();
    if settled && observation.is_string() && !answer["next_observation"]["frame"].is_string() {
        answer["next_observation"] = if let Some(frame) = answer["tree"]["frame"].as_str() {
            json!({"observation_id":observation,"frame":frame})
        } else {
            json!({"observation_id":observation,"tool":"screen_attended","op":"preview"})
        };
    }
}

/// Puts `result` into the evidence of `answer`, in the place of what a core said there.
pub(super) fn attach(answer: &mut Value, result: Value) {
    let Some(map) = answer.as_object_mut() else { return };
    let evidence = map.entry("evidence").or_insert_with(|| Value::Object(Map::new()));
    if let Some(evidence) = evidence.as_object_mut() {
        evidence.insert("result".into(), result);
    }
}

/// What the look after the step showed: the element as it is, and what came and went. Or why it cannot be said.
fn seen(said: &Value, request: &Request, before: Option<&Frame>, node: &Node, alike: Option<usize>, changed: bool) -> Result<(Map<String, Value>, Option<Frame>), String> {
    let raw = said.get("tree").ok_or("what the window showed after the step was not given")?;
    let generation = request.generation.as_deref().unwrap_or_default();
    let (after, shown) = scope(raw, request.window.as_deref(), generation, request.scope)
        .map_err(|refused| format!("what the window showed after the step could not be read: {}", refused.reason))?;
    let mut out = Map::new();
    // The core can already have cut a branch before the adapter applies its own limits.
    // A hidden sibling can change both the ordinal and the apparent list of removals.
    let Some(before) = before.filter(|frame| {
        !frame.partial && !after.partial && frame.scope == after.scope && frame.window == after.window && frame.generation == after.generation
    }) else {
        out.insert("partial".into(), true.into());
        out.insert("why".into(), "The comparison is incomplete. Stop and ask the person to check the window.".into());
        return Ok((out, None));
    };
    fn state(node: &Node) -> (&str, &str, bool, bool) {
        (&node.role, &node.name, node.enabled, node.protected)
    }
    if changed && before.id == after.id || !changed && !before.nodes.iter().map(state).eq(after.nodes.iter().map(state)) {
        return Err(NOT_LOOKED.into());
    }
    let current = target(&after, &shown, before, node, alike);
    // A window-wide delta includes clocks and other unrelated updates. Report only
    // observable control transitions, never infer that the person's goal was met.
    let verified = said["evidence"]["verified"] == true;
    let kind = request.action.as_ref().map(|action| action.kind);
    let effect = if kind == Some(Kind::Wait) && verified {
        "waited"
    } else if kind == Some(Kind::Scroll) && verified {
        "scrolled"
    } else if kind == Some(Kind::PressKey) && verified && node.focused && !node.protected {
        "key_sent"
    } else if kind == Some(Kind::Press) && toggle_role(&node.role) {
        let expected = request.action.as_ref().and_then(|a| a.expected_checked);
        let observed = corresponding(before, &after, node).and_then(checked);
        if let Some(on) = observed { out.insert("checked".into(), on.into()); }
        if changed && checked(node).zip(observed).is_some_and(|(old, new)| old != new && expected.is_none_or(|on| on == new)) {
            "toggled"
        } else {
            out.insert("why".into(), "The requested switch state was not confirmed. Observe without pressing again.".into());
            "unverified"
        }
    } else if let Some(action) = request.action.as_ref().filter(|a| a.kind == Kind::SetValue) {
        // Read back through the same scoped projection used for a preview. A
        // successful dispatch or an unrelated redraw is not an entry receipt.
        let confirmed = action.value.as_deref().is_some_and(|text| {
            entry_matches(before, &after, node, &raw["root"], text, changed, verified)
        });
        if confirmed { "text_entered" } else { "unverified" }
    } else if matches!(kind, Some(Kind::Wait | Kind::PressKey | Kind::Scroll)) {
        "unverified"
    } else if !changed {
        "unchanged"
    } else if request.action.as_ref().is_some_and(|action| action.kind == Kind::Press) {
        let effect = press_effect(before, &after, node, &mut out);
        if effect == "unverified" && selection_changed(before, &after, node) {
            "selection_changed"
        } else if effect == "unverified" && (page_transition(before, &after, node)
            || request.return_observation && revealed_controls(before, &after, node)) {
            "page_changed"
        } else {
            effect
        }
    } else {
        "unverified"
    };
    if effect == "unverified" && (kind != Some(Kind::Press) || toggle_role(&node.role)) {
        out.insert("status".into(), "unverified".into());
    }
    // A receipt identifies evidence but must never grant a selector ticket.
    out.insert("observation_id".into(), after.observation_id(request).into());
    out.insert("effect".into(), effect.into());
    out.insert("target".into(), current);
    if changed {
        let (came, went) = (newer(&after, before), newer(before, &after));
        let omitted = came.len().saturating_sub(MOST_NAMED) + went.len().saturating_sub(MOST_NAMED);
        for (key, nodes) in [("appeared", came), ("gone", went)] {
            if !nodes.is_empty() {
                out.insert(key.into(), nodes.into_iter().take(MOST_NAMED).map(named).collect::<Vec<_>>().into());
            }
        }
        if omitted > 0 {
            out.insert("more".into(), omitted.into());
        }
    }
    out.insert("note".into(), NOTE.into());
    Ok((out, Some(after)))
}

impl Frame {
    pub(super) fn observation_id(&self, request: &Request) -> String {
        super::context::observation_id(&request.thread, request.lease.as_deref().unwrap_or_default(),
            &self.window, &self.generation, &self.id)
    }
}

pub(super) fn checked(node: &Node) -> Option<bool> {
    match node.toggle { Some(0) => Some(false), Some(1) => Some(true), _ => None }
}

/// A fresh id is local to its own frame. Require one exact role and name in
/// both complete views with the same enclosing controls.
pub(super) fn corresponding<'a>(before: &Frame, after: &'a Frame, node: &Node) -> Option<&'a Node> {
    if before.partial || after.partial || after.superseded || before.scope != after.scope || before.window != after.window
        || before.generation != after.generation || node.protected || node.name.trim().is_empty() { return None }
    let matching = |candidate: &&Node| same(&node.role, &candidate.role) && same(&node.name, &candidate.name);
    let mut peers = after.nodes.iter().filter(matching);
    let current = peers.next()?;
    (node.enabled && before.nodes.iter().filter(matching).count() == 1 && peers.next().is_none()
        && !current.protected && current.role == node.role && current.name == node.name
        && context(before, node).eq(context(after, current))).then_some(current)
}

fn entry_matches(before: &Frame, after: &Frame, node: &Node, root: &Value, text: &str, changed: bool, verified: bool) -> bool {
    let matching = |candidate: &&Node| same(&node.role, &candidate.role) && same(&node.name, &candidate.name);
    let mut fields = after.nodes.iter().filter(matching);
    let Some(current) = fields.next() else { return false };
    !text.is_empty() && !node.name.trim().is_empty() && node.enabled && !node.protected
        && matches!(node.role.as_str(), "AXTextField" | "AXTextArea" | "Edit")
        && before.nodes.iter().filter(matching).count() == 1 && fields.next().is_none()
        && current.enabled && !current.protected && current.name == node.name && current.role == node.role
        && context(before, node).eq(context(after, current))
        && node.focused && current.focused && find(root, &current.id).is_some_and(|field| match field.get("value") {
            Some(value) => changed && value == text,
            None => verified && node.role == "Edit",
        })
}

fn button(node: &Node) -> bool {
    same(&node.role, "button") || same(&node.role, "AXButton")
}

fn unique_button(frame: &Frame, candidate: &Node) -> bool {
    frame.nodes.iter().filter(|other| button(other) && same(&other.name, &candidate.name)).count() == 1
}

// A choice can stay enabled while an adjacent status reports the exact
// choice and a previously unavailable action becomes available. Require
// both signals in the same group and a second observation in progress.
fn selection_changed(before: &Frame, after: &Frame, pressed: &Node) -> bool {
    if !pressed.enabled || pressed.protected || !button(pressed) || pressed.name.trim().is_empty()
        || before.partial || after.partial || before.superseded || after.superseded
        || before.window != after.window || before.generation != after.generation
        || before.scope != after.scope || before.id == after.id || !unique_button(before, pressed)
        || before.nodes.len() != after.nodes.len() { return false }
    let mut enabled = false;
    let mut label = false;
    for (old, new) in before.nodes.iter().zip(&after.nodes) {
        if old.parent != new.parent || old.role != new.role || old.protected != new.protected
            || old.toggle != new.toggle { return false }
        if old.enabled != new.enabled {
            if enabled || old.enabled || old.protected || !button(old) || old.name.trim().is_empty()
                || old.parent != pressed.parent || !unique_button(after, new) { return false }
            enabled = true;
        }
        if old.label != new.label {
            if label || old.protected || old.parent != pressed.parent || !new.enabled { return false }
            let (Some(a), Some(b)) = (&old.label, &new.label) else { return false };
            let value = |text: &str| text.rsplit_once([':', '：']).map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()));
            if !same(b, &pressed.name) && !matches!((value(a), value(b)), (Some((k, _)), Some((j, v)))
                if !k.is_empty() && k == j && same(&v, &pressed.name)) { return false }
            if same(a,b) || (old.name != new.name && (old.name != *a || new.name != *b)) { return false }
            label = true;
        } else if old.name != new.name { return false }
    }
    label && enabled
}

// A single navigation button can give way to a page of switches without
// a heading. Require a complete replacement and readable states, then let
// finish_step compare a second look. Only that look can supply the next id.
fn revealed_controls(before: &Frame, after: &Frame, pressed: &Node) -> bool {
    if !button(pressed) || !pressed.enabled || pressed.protected || pressed.name.trim().is_empty()
        || before.partial || after.partial || before.superseded || after.superseded || before.id == after.id
        || before.window != after.window || before.generation != after.generation || before.scope != after.scope {
        return false;
    }
    let control = |n: &&Node| button(n) || toggle_role(&n.role);
    let mut old = before.nodes.iter().filter(control);
    if old.next() != Some(pressed) || old.next().is_some() { return false }
    let mut names = std::collections::HashSet::new();
    let mut found = false;
    for new in after.nodes.iter().filter(control) {
        if new.protected || !new.enabled || new.name.trim().is_empty() || same(&new.name, &pressed.name)
            || !names.insert(new.name.trim().to_lowercase()) || !context(before, pressed).eq(context(after, new)) {
            return false;
        }
        if toggle_role(&new.role) {
            if checked(new).is_none() { return false }
            found = true;
        }
    }
    found
}

// A wizard can replace a whole set of alternatives. No old selector
// survives that change. Never infer it from a lone disappearing control,
// reordering, unrelated text, a partial tree or another window. An
// independent preview must still agree before the caller may continue.
fn page_transition(before: &Frame, after: &Frame, pressed: &Node) -> bool {
    if !button(pressed) || !pressed.enabled || pressed.protected || pressed.name.trim().is_empty()
        || before.partial || after.partial || before.window != after.window || before.generation != after.generation
        || before.scope != after.scope || before.id == after.id || !unique_button(before, pressed) {
        return false;
    }
    let peer = |frame: &Frame, node: &Node| context(frame, node).eq(context(before, pressed));
    // Native windows expose anonymous controls alongside the choices.
    // Require those to remain identical, never count them as choices.
    let choice = |frame: &Frame, n: &Node| peer(frame, n) && !n.name.trim().is_empty();
    let mut removed = 0;
    for (frame, leaving) in [(before, true), (after, false)] {
        let mut group = None;
        for b in frame.nodes.iter().filter(|n| button(n) && choice(frame, n)) {
            // Two groups can have identical names. Do not pool their choices.
            if b.protected || !b.enabled || !unique_button(frame, b)
                || group.replace(b.parent).is_some_and(|parent| parent != b.parent) {
                return false;
            }
            if leaving {
                removed += 1;
                if after.nodes.iter().any(|other| button(other) && same(&b.name, &other.name)) { return false }
            } else if before.nodes.iter().any(|other| button(other) && same(&b.name, &other.name)) { return false }
        }
    }
    let mut rest = after.nodes.iter().filter(|n| button(n) && !choice(after, n));
    for old in before.nodes.iter().filter(|n| button(n) && !choice(before, n)) {
        let Some(new) = rest.next() else { return false };
        if old.name != new.name || old.role != new.role || old.enabled != new.enabled || old.protected || new.protected
            || !context(before, old).eq(context(after, new)) { return false }
    }
    if removed < 2 || rest.next().is_some() { return false }
    // Disappearance alone could be an intermediate loading state.
    after.nodes.iter().any(|n| peer(after, n) && n.label.is_some() && !before.nodes.iter().any(|old| old.label == n.label))
}

// Compare the entire button sequence, ignoring unrelated text. A single
// substitution describes what was observed, never an id for the next press.
fn press_effect(before: &Frame, after: &Frame, node: &Node, out: &mut Map<String, Value>) -> &'static str {
    if !node.enabled || node.protected || node.name.trim().is_empty() || !button(node) {
        return "unverified";
    }
    let matches = |other: &&Node| button(other) && same(&other.name, &node.name);
    if !unique_button(before, node) {
        return "unverified";
    }
    let mut old = before.nodes.iter().filter(|node| button(node));
    let mut new = after.nodes.iter().filter(|node| button(node));
    let mut replacement = None;
    loop {
        match (old.next(), new.next()) {
            (None, None) => break,
            (Some(previous), Some(current)) if same(&previous.role, &current.role)
                && context(before, previous).eq(context(after, current)) => {
                if matches(&previous) {
                    if current.protected || current.name.trim().is_empty() {
                        return "unverified";
                    }
                    // A like control must turn off. A substitute must be available.
                    let original = matches(&current);
                    if (original && current.enabled) || (!original && !current.enabled) {
                        return "unverified";
                    }
                    replacement = Some(current);
                } else if !same(&previous.name, &current.name) || previous.protected != current.protected || previous.enabled != current.enabled {
                    return "unverified";
                }
            }
            _ => return "unverified",
        }
    }
    let Some(candidate) = replacement else { return "unverified" };
    if !unique_button(after, candidate) {
        return "unverified";
    }
    if !candidate.enabled {
        return "disabled";
    }
    out.insert("replacement".into(), named(candidate));
    "replaced"
}

/// What an element is, in a list: its role and its name, cut.
fn named(node: &Node) -> Value {
    json!({ "role": clean(&node.role, 40), "name": clean(&node.name, MOST_NAME) })
}

/// The word of an element in a list of those that came or went: what it is and what it is called, as a person would say two of them were alike. One without a name is not named.
fn key(node: &Node) -> Option<(String, String)> {
    let name = node.name.trim();
    (!name.is_empty()).then(|| (node.role.trim().to_lowercase(), name.to_lowercase()))
}

/// The elements of `of` that `against` has fewer of, each of a kind once, in the order of the tree: what is there now that was not there, or what was there that is not.
fn newer<'a>(of: &'a Frame, against: &Frame) -> Vec<&'a Node> {
    let mut had: HashMap<(String, String), usize> = HashMap::new();
    for node in &against.nodes {
        if let Some(key) = key(node) {
            *had.entry(key).or_default() += 1;
        }
    }
    let mut now: HashMap<(String, String), usize> = HashMap::new();
    let mut listed: Vec<&Node> = Vec::new();
    for node in &of.nodes {
        let Some(key) = key(node) else { continue };
        let count = now.entry(key.clone()).or_default();
        *count += 1;
        // The element that is beyond what the other frame had is the one that is new; it is told once, however many came.
        if *count == had.get(&key).copied().unwrap_or(0) + 1 {
            listed.push(node);
        }
    }
    listed
}

/// The element that was worked, as the window shows it now: found again by what it is (the id of one frame is no handle in another), told where it cannot be told from its likes,
/// and with what the tree gives of it that is not protected.
fn target(after: &Frame, shown: &Value, before: &Frame, node: &Node, alike: Option<usize>) -> Value {
    let matches = |other: &&Node| same(&other.role, &node.role) && same(&other.name, &node.name);
    let likes: Vec<&Node> = after.nodes.iter().filter(matches).collect();
    // A redraw can give the same id to a different control. An ordinal also stops identifying the selected
    // element when another match appears or disappears, even when only one of two remains.
    let count_changed = before.nodes.iter().filter(matches).count() != likes.len();
    let found = if node.name.trim().is_empty() || count_changed {
        None
    } else {
        match likes.len() {
            0 => None,
            1 => Some(likes[0]),
            _ => alike.and_then(|at| likes.get(at).copied()),
        }
    };
    let Some(found) = found else {
        // Said without a guess: a window that was drawn again may hold the element twice or not at all, and the agent that looks again can tell which of them it is.
        let why = if likes.len() > 1 {
            "more than one element is like it now, and none can be told for it: look again and say which"
        } else if !likes.is_empty() || node.name.trim().is_empty() {
            "the original element cannot be identified now: look again before continuing"
        } else {
            "no element is like it now: look again to see what became of it"
        };
        return json!({ "found": false, "role": clean(&node.role, 40), "name": clean(&node.name, MOST_NAME), "why": why });
    };
    let mut facts = Map::new();
    facts.insert("found".into(), true.into());
    facts.insert("role".into(), clean(&found.role, 40).into());
    if !found.name.is_empty() {
        facts.insert("name".into(), clean(&found.name, MOST_NAME).into());
    }
    if !node.protected && !found.protected && let Some(drawn) = find(&shown["root"], &found.id) {
        if drawn.get("enabled").and_then(Value::as_bool) == Some(false) {
            facts.insert("enabled".into(), false.into());
        }
        if drawn.get("focused").and_then(Value::as_bool) == Some(true) {
            facts.insert("focused".into(), true.into());
        }
        // The tree holds a value only where it is not protected: what it holds is what may be told.
        if let Some(value) = drawn.get("value").filter(|value| !value.is_null()) {
            facts.insert("value".into(), value.clone());
        }
    }
    if node.protected || found.protected {
        facts.insert("protected".into(), true.into());
    }
    Value::Object(facts)
}

/// The element of a tree, as the agent is given it, that has this id.
fn find<'a>(drawn: &'a Value, id: &str) -> Option<&'a Value> {
    if drawn.get("id").and_then(Value::as_str) == Some(id) {
        return Some(drawn);
    }
    drawn.get("children").and_then(Value::as_array)?.iter().find_map(|child| find(child, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::request::{Scope, read};

    #[test]
    fn only_a_settled_receipt_can_supply_a_changed_effect() {
        let mut answer = json!({"ok":true,"evidence":{"dispatch":"sent","next":"stop_unverified",
            "result":{"status":"changed","effect":"unverified","observation_id":"receipt"}}});
        outcome(&mut answer);
        assert_eq!(answer["dispatched"], true);
        assert_eq!(answer["completed_steps"], 1);
        assert_eq!(answer["effect"], "unverified");
        assert_eq!(answer["retryable"], false);
        assert!(answer.get("next_observation").is_none());
        let mut settled = json!({"ok":true,"evidence":{"dispatch":"sent","next":"check_goal",
            "result":{"status":"changed","effect":"disabled","observation_id":"after"}}});
        outcome(&mut settled);
        assert_eq!(settled["effect"], "changed");
        assert_eq!(settled["next_observation"]["observation_id"], "after");
        assert!(settled["next_observation"].get("frame").is_none());
    }

    #[test]
    fn sent_timeout_blocks_a_second_semantic_press_even_after_preview() {
        use super::super::{Attended, Origin, mcp};
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
        let adapter = Attended::new();
        adapter.bind("t", "codex", &json!({}), Origin::Person).unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let clicks = count.clone();
        adapter.connect(move |request: &Value| {
            if request["op"] == "act" {
                clicks.fetch_add(1, Ordering::SeqCst);
                return json!({"ok":false,"evidence":{"sent":true,"code":"timeout"}})
            }
            assert!(request.get("image").is_none());
            json!({"ok":true,"tree":{"window":"w","generation":"g","frame":"f",
                "root":{"id":"b","role":"Button","name":"Submit"}}})
        });
        let host = mcp::Host { thread:"t".into(), lease:"l".into(), window:Some("w".into()), generation:"g".into() };
        let press = || mcp::press_named_with(&adapter, &host, "Submit", &|| true);
        let receipt = press();
        assert_eq!(receipt["dispatched"], true);
        assert_eq!(receipt["effect"], "unverified");
        assert_eq!(receipt["completed_steps"], 1);
        assert_eq!(receipt["retryable"], false);
        assert_eq!(press()["dispatched"], false);
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn text_requires_an_exact_read_back_in_the_same_ordinary_field() {
        let page = |id: &str, name: &str, value: &str, focused: bool| {
            let field = json!({"id":format!("field-{id}"),"role":"AXTextField","name":"Title","value":value,"focused":focused});
            let root = json!({"id":"root","role":"window","name":name,"children":[field]});
            let raw = json!({"frame":id,"generation":"visit","window":"desk","root":root});
            scope(&raw, Some("desk"), "visit", Scope::Window).unwrap()
        };
        let (before, _) = page("a", "Notes", "", true);
        let selected = &before.nodes[1];
        for (name, value, focused, valid) in [("Notes", "January", true, true), ("Notes", "Jan", true, false),
            ("Notes", "January", false, false), ("Other", "January", true, false)] {
            let (after, shown) = page("b", name, value, focused);
            assert_eq!(entry_matches(&before, &after, selected, &shown["root"], "January", true, false), valid);
            let mut hidden = after.clone();
            hidden.nodes[1].protected = true;
            assert!(!entry_matches(&before, &hidden, selected, &shown["root"], "January", true, false));
            let mut ambiguous = after.clone();
            ambiguous.nodes.push(ambiguous.nodes[1].clone());
            assert!(!entry_matches(&before, &ambiguous, selected, &shown["root"], "January", true, false));
        }
    }

    #[test]
    fn a_changed_page_requires_the_whole_group_and_a_stable_second_read() {
        let page = |id: &str, names: &[&str]| {
            let mut items = vec![json!({"id":"note","role":"AXStaticText","name":"Options"})];
            for (i, name) in names.iter().enumerate() {
                items.push(json!({"id":format!("choice-{i}"),"role":"AXButton","name":name,"enabled":true}));
            }
            items.push(json!({"id":"aux","role":"AXButton","enabled":false}));
            items.push(json!({"id":"other","role":"AXButton","enabled":true}));
            let raw = json!({"frame":id,"generation":"visit","window":"desk","root":{"id":"r","role":"window","children":items}});
            scope(&raw, Some("desk"), "visit", Scope::Window).unwrap()
        };
        let (before, _) = page("a", &["Weekly", "Monthly", "Quarterly"]);
        let pressed = before.nodes.iter().find(|n| n.name == "Weekly").unwrap();
        let (mut next, _) = page("b", &["North", "South"]);
        assert!(!page_transition(&before, &next, pressed));
        next.nodes[1].label = Some("Direction".into());
        assert!(page_transition(&before, &next, pressed));
        let (mut fresh, _) = page("c", &["North", "South"]);
        let mut changed = next.clone();
        changed.nodes.last_mut().unwrap().enabled = false;
        assert!(!page_transition(&before, &changed, pressed));
        changed.nodes.pop();
        assert!(!page_transition(&before, &changed, pressed));
        let effect = json!({"effect":"page_changed"});
        assert!(!consistent(&next, &fresh, &effect));
        fresh.nodes[1].label = next.nodes[1].label.clone();
        assert!(consistent(&next, &fresh, &effect));
        let (other, _) = page("d", &["North", "West"]);
        assert!(!consistent(&next, &other, &effect));
        for names in [&["Weekly","Daily"][..], &["New","New"], &["Monthly","Quarterly","Daily"]] {
            let (mut different, _) = page("e", names);
            different.nodes[1].label = next.nodes[1].label.clone();
            assert!(!page_transition(&before, &different, pressed));
        }
        let (mut done, _) = page("f", &[]);
        assert!(!page_transition(&before, &done, pressed));
        done.nodes[1].label = Some("Complete".into());
        assert!(page_transition(&next, &done, next.nodes.iter().find(|n| button(n)).unwrap()));
        done.partial = true;
        assert!(!page_transition(&before, &done, pressed));
    }

    #[test]
    fn only_the_pressed_control_may_recover_on_the_same_window() {
        let raw = json!({"frame":"first","generation":"session","window":"surface",
            "root":{"id":"root","children":[
                {"id":"a","role":"AXButton","name":"Archive","enabled":false},
                {"id":"b","role":"AXButton","name":"Duplicate","enabled":false}
            ]}});
        let (receipt, _) = scope(&raw, Some("surface"), "session", Scope::Window).unwrap();
        let result = json!({"effect":"disabled","target":{"name":receipt.nodes[1].name}});
        let mut fresh = receipt.clone();
        fresh.id = "later".into();
        fresh.nodes[1].enabled = true;
        assert!(consistent(&receipt, &fresh, &result));
        fresh.nodes[2].enabled = true;
        assert!(!consistent(&receipt, &fresh, &result));
        fresh.nodes[2].enabled = false;
        fresh.window.push_str("-other");
        assert!(!consistent(&receipt, &fresh, &result));
        fresh.window = receipt.window.clone();
        fresh.generation.push_str("-new");
        assert!(!consistent(&receipt, &fresh, &result));
    }

    #[test]
    fn negative_evidence_overrides_a_positive_status() {
        let request = read(&json!({"v":1,"thread":"owner","op":"act","lease":"share","window":"surface",
            "generation":"session","frame":"first","selector":{"id":"a"},"action":{"kind":"press"}})).unwrap();
        let valid = json!({"ok":true,"evidence":{"sent":true,"result":{"status":"changed"}}});
        assert!(matches_request(&valid, &request));
        for path in ["/verified", "/evidence/verified", "/evidence/result/verified", "/evidence/truncated"] {
            let mut answer = valid.clone();
            let (parent, key) = path.rsplit_once('/').unwrap();
            answer.pointer_mut(parent).unwrap()[key] = json!(key == "truncated");
            assert!(!matches_request(&answer, &request));
        }
    }

    #[test]
    fn choice_needs_its_own_status_and_an_enabled_peer_in_two_observations() {
        let raw = json!({"frame":"first","generation":"session","window":"surface",
            "root":{"id":"root","children":[
                {"id":"a","role":"button","name":"Paperback"},
                {"id":"b","role":"button","name":"Continue","enabled":false},
                {"id":"c","role":"AXStaticText","value":"Edition: unknown"}
            ]}});
        let (before, _) = scope(&raw, Some("surface"), "session", Scope::Window).unwrap();
        let pressed = &before.nodes[1];
        let mut after = before.clone();
        after.id = "second".into();
        after.nodes[2].enabled = true;
        assert!(!selection_changed(&before, &after, pressed));
        after.nodes[3].label = Some("Edition: Paperback".into());
        assert!(selection_changed(&before, &after, pressed));
        let stable = after.clone();
        after.nodes[3].label = Some("Edition: Paperback deluxe".into());
        assert!(!selection_changed(&before, &after, pressed));
        assert!(!consistent(&stable, &after, &json!({"effect":"selection_changed"})));
        let mut stale = stable.clone();
        stale.nodes[2].enabled = false;
        assert!(!selection_changed(&before, &stale, pressed));
        stale = stable.clone();
        stale.nodes[3].protected = true;
        assert!(!selection_changed(&before, &stale, pressed));
    }

    #[test]
    fn reordering_and_a_change_to_a_neighbor_cannot_confirm_a_press() {
        let raw = json!({"frame":"initial","generation":"session","window":"surface",
            "root":{"id":"root","children":[
                {"id":"a","role":"button","name":"Export"},
                {"id":"b","role":"button","name":"Import"}
            ]}});
        let (before, _) = scope(&raw, Some("surface"), "session", Scope::Window).unwrap();
        let pressed = &before.nodes[1];
        let mut after = before.clone();
        after.id = "updated".into();
        after.nodes[2].enabled = false;
        let mut facts = Map::new();
        assert_eq!(press_effect(&before, &after, pressed, &mut facts), "unverified");
        after.nodes[2].enabled = true;
        after.nodes[1].enabled = false;
        after.nodes.swap(1, 2);
        assert_eq!(press_effect(&before, &after, pressed, &mut facts), "unverified");
        assert!(facts.is_empty());
    }

}
