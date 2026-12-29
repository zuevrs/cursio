//! Finding an element of ONE window, and telling the agent what is in it.
//!
//! The tree is read from the handle of the verified window (never from the pointer, never from the element that has the focus: those belong to whatever the person is
//! in), and what is listed is only what the window itself owns. An element that is of another program, or of another window that the first only hosts, is left out
//! with its whole branch, so it cannot be named and nothing can be done to it.
//!
//! The listing and the lookup walk the tree the same way and under the same bounds, so a number in a listing is the same element in a lookup: what the agent was shown
//! is what it can pick, and what is deeper or past the count is not pickable. An element is found again by its runtime id in a tree read anew, and a number is only
//! believed while the element still has the role and the name that it was listed with.

use super::backend::{Ancestor, Element, Expansion, Rect, Snapshot};
use super::geometry::Geometry;
use super::identity::{Identity, Live};
use super::wire::{Action, Refusal, Selector, tidy};
use crate::screen::one_line;
use crate::screen::tree::{MOST_ELEMENT_TEXT, MOST_TREE_DEPTH, MOST_TREE_ELEMENTS};
use serde_json::{Map, Value, json};

/// What a numbered element was when it was listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Listed {
    native: super::backend::Hwnd,
    pub runtime_id: Vec<i32>,
    pub role: String,
    pub name: String,
    pub automation_id: String,
    pub rect: Option<Rect>,
    pub ancestors: Vec<Ancestor>,
    pub depth: usize,
    pub focused: bool,
    vertical: Option<super::backend::Vertical>,
    expansion: Option<Expansion>,
    // Keep the full edit value private. A shortened outline cannot detect a changed suffix.
    value: Option<String>,
    pub actions: Vec<&'static str>,
}

/// A tree that was told to the agent: its token, the numbered elements, and where the window was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Frame {
    pub token: String,
    pub title: String,
    pub listed: Vec<Listed>,
    pub geometry: Geometry,
}

pub(super) use super::backend::Found;

struct Flat<'a> {
    depth: usize,
    ancestors: Vec<&'a Element>,
    element: &'a Element,
}

struct Flattened<'a> {
    items: Vec<Flat<'a>>,
    /// Elements of another program or window, left out with their branches.
    foreign: usize,
    /// Elements that are the window's own but past a bound.
    omitted: usize,
}

/// Whether the element is the window's own: of the same program, and either with no window of its own or in this one.
fn in_target(identity: &Identity, element: &Element) -> bool {
    element.pid == identity.pid && (element.window == 0 || element.window == identity.hwnd)
}

/// How many elements a branch has, itself included. It counts with a list and not with calls, so that a tree that is too deep cannot make it overflow the stack.
fn count(element: &Element) -> usize {
    let (mut total, mut stack) = (0, vec![element]);
    while let Some(next) = stack.pop() {
        total += 1 + next.cut;
        stack.extend(next.children.iter());
    }
    total
}

fn flatten<'a>(identity: &Identity, roots: &'a [Element]) -> Flattened<'a> {
    let mut out = Flattened { items: Vec::new(), foreign: 0, omitted: 0 };
    for root in roots {
        walk(identity, root, &mut Vec::new(), 0, &mut out);
    }
    out
}

/// The depth that this goes to is the bound `MOST_TREE_DEPTH`, so the calls are as few as that.
fn walk<'a>(identity: &Identity, element: &'a Element, ancestors: &mut Vec<&'a Element>, depth: usize, out: &mut Flattened<'a>) {
    if !in_target(identity, element) {
        out.foreign += count(element);
        return;
    }
    if out.items.len() >= MOST_TREE_ELEMENTS {
        out.omitted += count(element);
        return;
    }
    out.items.push(Flat { depth, element, ancestors: ancestors.clone() });
    out.omitted += element.cut;
    if depth + 1 >= MOST_TREE_DEPTH {
        out.omitted += element.children.iter().map(count).sum::<usize>();
        return;
    }
    ancestors.push(element);
    for child in &element.children {
        walk(identity, child, ancestors, depth + 1, out);
    }
    ancestors.pop();
}

/// A text of the target, to say to the agent: safe, on one line, short.
pub(super) fn said(text: &str) -> String {
    one_line(&tidy(text), MOST_ELEMENT_TEXT)
}

/// What can be asked of an element, by the words of an action. An element that is off, hidden or has no place offers nothing, and a password offers only the focus:
/// the person types it.
fn actions_of(element: &Element) -> Vec<&'static str> {
    if !element.enabled || element.offscreen || element.rect.is_none_or(|rect| rect.is_empty()) {
        return Vec::new();
    }
    let mut actions = Vec::new();
    if element.password {
        if element.focusable {
            actions.push("focus");
        }
        return actions;
    }
    let patterns = element.patterns;
    if element.focused && element.role == "Edit" { actions.push("key"); }
    if patterns.vertical.is_some() {
        actions.push("scroll");
    }
    if patterns.invoke {
        actions.push("invoke");
    }
    if patterns.toggle {
        actions.push("toggle");
    }
    if let Some(transition) = Action::transition(patterns.expansion()) {
        actions.push(transition.word());
    }
    if patterns.select {
        actions.push("select");
    }
    if patterns.value && !patterns.read_only {
        actions.push("set_value");
    }
    if element.focusable {
        actions.push("focus");
    }
    actions
}

/// An element as the agent is told of it. Whatever is empty or ordinary is left out, so that a tree is short.
fn describe(number: usize, depth: usize, element: &Element, geometry: &Geometry, actions: &[&str]) -> Value {
    let mut out = Map::new();
    out.insert("ref".into(), json!(number));
    out.insert("depth".into(), json!(depth));
    out.insert("role".into(), json!(said(&element.role)));
    if !element.name.is_empty() {
        out.insert("name".into(), json!(said(&element.name)));
    }
    if !element.automation_id.is_empty() {
        out.insert("id".into(), json!(said(&element.automation_id)));
    }
    if let Some(rect) = element.rect.filter(|r| !r.is_empty()) {
        out.insert("at".into(), json!(geometry.points(rect)));
    }
    out.insert("enabled".into(), json!(element.enabled));
    out.insert("focused".into(), json!(element.focused && !element.password));
    if !element.enabled {
        out.insert("disabled".into(), json!(true));
    }
    if element.offscreen {
        out.insert("offscreen".into(), json!(true));
    }
    if element.password {
        out.insert("secure".into(), json!(true));
    } else if let Some(value) = element.value.as_deref().filter(|value| !value.is_empty()) {
        out.insert("value".into(), json!(said(value)));
    } else if let Some(state) = element.patterns.expansion() {
        // The host relay carries values through the outline, but keeps the
        // offered action list private to the displayed frame.
        let value = match state {
            Expansion::Collapsed => Some("collapsed"),
            Expansion::PartiallyExpanded => Some("partially expanded"),
            Expansion::Expanded => Some("expanded"),
            Expansion::LeafNode => None,
        };
        if let Some(value) = value {
            out.insert("value".into(), json!(value));
        }
    }
    out.insert("actions".into(), json!(actions));
    Value::Object(out)
}

fn observed(item: &Flat<'_>) -> Listed {
    let element = item.element;
    Listed {
        native: element.native,
        ancestors: item.ancestors.iter().copied().map(Ancestor::from).collect(),
        depth: item.depth,
        focused: element.focused,
        vertical: element.patterns.vertical,
        expansion: element.patterns.expansion(),
        value: if (element.patterns.value || element.patterns.toggle || element.patterns.select) && !element.password { element.edit_before.clone().or_else(|| element.value.clone()) } else { None },
        runtime_id: element.runtime_id.clone(),
        role: element.role.clone(),
        name: element.name.clone(),
        automation_id: element.automation_id.clone(),
        rect: element.rect,
        actions: actions_of(element),
    }
}

/// The relay converts even a label with an ordinal to a reference. A different
/// set or order of peers makes that choice stale, even if the target survived.
pub(super) fn current(frame: &Frame, snapshot: &Snapshot, identity: &Identity, target: &Found) -> bool {
    let flat = flatten(identity, &snapshot.roots);
    if flat.items.iter().filter(|item| item.element.runtime_id == target.runtime_id).count() != 1 {
        return false;
    }
    // A provider can move an entire group, preserving the immediate parent and the leaf.
    for ancestor in &target.ancestors {
        if ancestor.runtime_id.is_empty() || flat.items.iter().filter(|item| item.element.runtime_id == ancestor.runtime_id).count() != 1 {
            return false;
        }
    }
    let label = said(&target.name);
    let same_label = |role: &str, name: &str| role.eq_ignore_ascii_case(&target.role) && said(name) == label;
    let before = frame.listed.iter().filter(|item| item.focused || item.runtime_id == target.runtime_id || same_label(&item.role, &item.name));
    let now = flat.items.iter().filter(|item| {
        let element = item.element;
        element.focused || element.runtime_id == target.runtime_id || same_label(&element.role, &element.name)
    });
    before.cloned().eq(now.map(observed))
}

/// The numbered elements of the window, for the agent, and what each number stands for, for the frame.
pub(super) fn list(live: &Live, geometry: &Geometry, snapshot: &Snapshot, identity: &Identity) -> (Value, Vec<Listed>) {
    let flat = flatten(identity, &snapshot.roots);
    let (mut elements, mut listed) = (Vec::new(), Vec::new());
    for (at, item) in flat.items.iter().enumerate() {
        let element = item.element;
        let entry = observed(item);
        elements.push(describe(at + 1, item.depth, element, geometry, &entry.actions));
        listed.push(entry);
    }
    let window = identity.token();
    let targets = flat.items.iter().map(|row| {
        let item = row.element;
        let rect = item.rect.filter(|r| !item.password && !item.offscreen && geometry.visible(*r).is_some())
            .map(|r| crate::screen::attended_ui::Rect::new(r.x.into(), r.y.into(), r.w.into(), r.h.into()));
        (said(&item.role), said(&item.name), rect)
    }).collect();
    crate::screen::attended_guard::controls::remember_targets(&window, targets);
    let size = geometry.points(geometry.window);
    let mut tree = json!({
        "window": {
            "app": said(&live.process.image),
            "title": said(&live.window.title),
            "size": [size[2], size[3]],
            "dpi": geometry.dpi,
            "scale": geometry.scale(),
            "monitor": geometry.monitor().map(|monitor| monitor.id),
            // Windows scales a window that does not count in the pixels of its monitor, so the points that are told of it are not its own.
            "virtualized": geometry.monitor().is_some_and(|monitor| monitor.dpi != geometry.dpi),
        },
        "elements": elements,
        "omitted": flat.omitted,
        "foreign": flat.foreign,
    });
    let r = geometry.window;
    let bounds = crate::screen::attended_ui::Rect::new(r.x.into(), r.y.into(), r.w.into(), r.h.into());
    if let Some((x, y)) = crate::screen::attended_guard::controls::point(&identity.token(), bounds) {
        let (x, y) = (x / geometry.scale(), y / geometry.scale());
        tree["point_hint"] = json!([x, y]);
        // The relay projects only element rows. This disabled annotation
        // has no UIA receiver and never enters the actionable list.
        if listed.len() < MOST_TREE_ELEMENTS && let Some(rows) = tree["elements"].as_array_mut() {
            rows.push(json!({"ref": MOST_TREE_ELEMENTS, "depth": 0, "role": "PointHint",
                "name": format!("({x:.0}, {y:.0})"), "disabled": true, "actions": []}));
        }
    }
    (tree, listed)
}

/// Finds the element that the selector means in a tree that was just read.
pub(super) fn resolve<'a>(selector: &Selector, frame: &'a Frame, snapshot: &Snapshot, identity: &Identity) -> Result<(Found, &'a Listed), Refusal> {
    let flat = flatten(identity, &snapshot.roots);
    let element = match selector {
        Selector::Ref(number) => {
            let Some(listed) = number.checked_sub(1).and_then(|at| frame.listed.get(at)) else {
                return Err(Refusal::new("not_found", format!("there is no element {number} in that tree")));
            };
            let Some(item) = flat.items.iter().find(|item| item.element.runtime_id == listed.runtime_id) else {
                return Err(Refusal::new("element_gone", format!("element {number} is no longer in the window")));
            };
            if item.element.role != listed.role || item.element.name != listed.name || item.element.automation_id != listed.automation_id {
                return Err(Refusal::new("element_changed", format!("element {number} is not what it was when the tree was read")));
            }
            item.element
        }
        Selector::Match { id, name, role } => {
            let matches = |automation_id: &str, label: &str, kind: &str| {
                id.as_deref().is_none_or(|id| id == automation_id)
                    && name.as_deref().is_none_or(|name| name == label)
                    && role.as_deref().is_none_or(|role| role.eq_ignore_ascii_case(kind))
            };
            let found: Vec<&Flat> = flat.items.iter().filter(|item| {
                let element = item.element;
                matches(&element.automation_id, &element.name, &element.role)
            }).collect();
            // A broad selector must also have been unique in the approved observation.
            let prior = frame.listed.iter().filter(|entry| matches(&entry.automation_id, &entry.name, &entry.role)).count();
            if prior > 1 {
                return Err(Refusal::new("ambiguous", "look again before choosing between matching elements").with(json!({ "matches": prior })));
            }
            match found.as_slice() {
                [] => return Err(Refusal::new("not_found", "no element of the window is like that")),
                [one] => one.element,
                many => {
                    return Err(Refusal::new("ambiguous", format!("{} elements of the window are like that", many.len()))
                        .with(json!({ "matches": many.len() })));
                }
            }
        }
    };
    let mut entries = frame.listed.iter().filter(|listed| listed.runtime_id == element.runtime_id);
    let Some(entry) = entries.next() else {
        return Err(Refusal::new("element_changed", "look again before using this element"));
    };
    if entry.automation_id != element.automation_id || entry.role != element.role || entry.name != element.name {
        return Err(Refusal::new("element_changed", "look again before using this element"));
    }
    if element.runtime_id.is_empty() || entries.next().is_some() || flat.items.iter().filter(|item| item.element.runtime_id == element.runtime_id).count() != 1 {
        return Err(Refusal::new("ambiguous", "Windows did not identify a unique element"));
    }
    let Some(rect) = element.rect.filter(|rect| !rect.is_empty()) else {
        return Err(Refusal::new("offscreen_element", "that element has no place on the screen"));
    };
    if !element.password && entry.rect == Some(rect) && frame.geometry.visible(rect).is_some() {
        crate::screen::attended_guard::controls::target(&identity.token(),
            crate::screen::attended_ui::Rect::new(rect.x.into(), rect.y.into(), rect.w.into(), rect.h.into()));
    }
    let found = Found {
        native: entry.native,
        ancestors: entry.ancestors.clone(),
        focused: element.focused,
        edit_before: entry.value.clone(),
        vertical: entry.vertical,
        expansion: entry.expansion,
        owner_pid: identity.pid,
        runtime_id: element.runtime_id.clone(),
        role: element.role.clone(),
        name: element.name.clone(),
        id: element.automation_id.clone(),
        rect,
    };
    Ok((found, entry))
}

/// Whether the element can be asked to do the action, here and now.
pub(super) fn ready(snapshot: &Snapshot, identity: &Identity, found: &Found, action: &Action) -> Result<(), Refusal> {
    let flat = flatten(identity, &snapshot.roots);
    let Some(item) = flat.items.iter().find(|item| item.element.runtime_id == found.runtime_id) else {
        return Err(Refusal::new("element_gone", "that element is no longer in the window"));
    };
    let element = item.element;
    if !element.enabled {
        return Err(Refusal::new("disabled_element", "that element is switched off"));
    }
    if element.offscreen {
        return Err(Refusal::new("offscreen_element", "that element is not on the screen"));
    }
    if element.password && !matches!(action, Action::Focus) {
        return Err(Refusal::new("password", "a password is typed by the person, never by an agent"));
    }
    let window = identity.token();
    let options = crate::screen::attended_guard::controls::for_window(&window);
    if options.preview() { return Err(Refusal::new("preview_only", "Only showing the target")) }
    #[cfg(all(windows, not(any(test, test_support))))]
    std::thread::sleep(options.delay());
    let patterns = element.patterns;
    let can = match action {
        Action::Invoke => patterns.invoke,
        Action::Toggle => patterns.toggle,
        Action::Expand | Action::Collapse => {
            if patterns.expansion() != found.expansion {
                return Err(Refusal::new("element_changed", "look again before using this element"));
            }
            Action::transition(found.expansion).as_ref() == Some(action)
        }
        Action::Select => patterns.select,
        Action::Scroll(lines) => patterns.vertical.is_some_and(|position| position.allows(*lines)),
        Action::Key(_) => element.focused && element.role == "Edit",
        Action::Focus => element.focusable,
        Action::SetValue(_) => patterns.value && !patterns.read_only,
    };
    if !can {
        return Err(Refusal::new("no_pattern", format!("that element cannot be asked to {}", action.word().replace('_', " "))));
    }
    Ok(())
}

/// An element as the host is told of it.
pub(super) fn evidence_of(found: &Found, geometry: &Geometry) -> Value {
    json!({
        "role": said(&found.role),
        "name": said(&found.name),
        "id": said(&found.id),
        "at": geometry.points(found.rect),
    })
}

#[cfg(test)]
mod expansion_tests {
    use super::*;
    use super::super::backend::{Do, DoError, Patterns};
    use super::super::fake_tests::{LEASE, Rig, WINDOW, code, is_ok, preview_of};

    fn branch(rig: &mut Rig, state: Option<Expansion>) {
        let item = rig.fake().element_mut(2);
        item.role = "TreeItem".into();
        item.focusable = false;
        item.patterns = Patterns { expand: true, expansion: state, ..Default::default() };
    }

    #[test]
    fn preview_and_approval_offer_only_the_current_transition() {
        let mut rig = Rig::new();
        for (state, offered, refused) in [
            (None, None, "expand"),
            (Some(Expansion::LeafNode), None, "collapse"),
            (Some(Expansion::Collapsed), Some("expand"), "collapse"),
            (Some(Expansion::Expanded), Some("collapse"), "expand"),
            (Some(Expansion::PartiallyExpanded), Some("expand"), "collapse"),
        ] {
            branch(&mut rig, state);
            let preview = rig.call(&preview_of(LEASE));
            let (generation, frame) = Rig::tokens(&preview);
            let actions = &preview["tree"]["elements"][1]["actions"];
            assert_eq!(*actions, json!(offered.into_iter().collect::<Vec<_>>()));
            assert_eq!(code(&rig.show(&generation, &frame, 2, refused)), "no_pattern");
            if let Some(action) = offered {
                assert!(is_ok(&rig.show(&generation, &frame, 2, action)));
                let done = rig.act(&generation, &frame, 2, action);
                assert!(is_ok(&done), "{done}");
                assert_eq!(done["evidence"]["element"]["ref"], 2);
                assert!(!is_ok(&rig.act(&generation, &frame, 2, action)));
            }
        }
        assert_eq!(rig.fake().done, [
            (WINDOW, vec![42, 2], Do::Expand), (WINDOW, vec![42, 2], Do::Collapse), (WINDOW, vec![42, 2], Do::Expand),
        ]);
    }

    #[test]
    fn changed_expansion_even_with_the_same_offer_or_an_expired_call_spends_approval() {
        for timeout in [false, true] {
            let mut rig = Rig::new();
            branch(&mut rig, Some(Expansion::Collapsed));
            let (generation, frame) = rig.open();
            assert!(is_ok(&rig.show(&generation, &frame, 2, "expand")));
            if timeout {
                rig.fake().failing = Some(DoError::Timeout);
            } else {
                rig.fake().before_perform = Some(Box::new(|world| {
                    world.element_mut(2).patterns.expansion = Some(Expansion::PartiallyExpanded);
                }));
            }
            let result = rig.act(&generation, &frame, 2, "expand");
            assert_eq!(code(&result), if timeout { "window_timeout" } else { "element_changed" });
            assert!(!is_ok(&rig.act(&generation, &frame, 2, "expand")));
            assert!(rig.fake().done.is_empty());
        }
    }
}
