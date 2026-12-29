//! An unrelated redraw is never evidence that a specific control changed.
use super::{Action, Target};
use serde_json::Value;

pub(in crate::screen) fn toggle_role(role: &str) -> bool {
    matches!(role, "AXCheckBox" | "AXRadioButton" | "AXDisclosureTriangle" | "AXSwitch" | "CheckBox" | "RadioButton" | "Switch")
}

pub(in crate::screen) fn toggle(node: &Value) -> Option<u8> {
    if !toggle_role(node["role"].as_str()?) { return None }
    let mut reading = None;
    for key in ["checked", "selected", "value"] {
        let Some(value) = node.get(key) else { continue };
        let state = match value {
            Value::Bool(on) => u8::from(*on),
            Value::Number(n) => u8::try_from(n.as_u64()?).ok().filter(|n| *n <= 2)?,
            Value::String(s) => match s.as_str() {
                "0" | "false" | "off" => 0,
                "1" | "true" | "on" => 1,
                "2" | "mixed" => 2,
                _ => return None,
            },
            _ => return None,
        };
        if reading.replace(state).is_some_and(|old| old != state) { return None }
    }
    reading
}

fn find<'a>(tree: &'a Value, target: &Target) -> Option<&'a Value> {
    let mut stack = vec![(tree, true)];
    let mut found = None;
    while let Some((node, visible)) = stack.pop() {
        let map = node.as_object()?;
        if map.get("omitted").is_some_and(|v| v != 0)
            || ["partial", "truncated"].iter().any(|k| map.get(*k).is_some_and(|v| v != false)) { return None }
        let visible = visible && ["secure", "protected"].iter().all(|k| map.get(*k).is_none_or(|v| v == false))
            && !node["role"].as_str().is_some_and(crate::screen::attended_agent::scoped::is_secure_role);
        if node["role"] == target.role && node["name"] == target.name {
            if !visible || found.replace(node).is_some() { return None }
        }
        if let Some(children) = map.get("children") {
            stack.extend(children.as_array()?.iter().map(|child| (child, visible)));
        }
    }
    found
}

pub(super) fn confirmed(action: Option<&Action>, target: &Target, before: Option<&Value>, after: &Value, native: bool) -> Option<bool> {
    match action? {
        Action::Type(text) => Some(!target.secure && !crate::screen::attended_agent::scoped::says_secret(&target.name)
            && before.and_then(|tree| find(tree, target)).is_some_and(|old| old["value"] != text.as_str())
            && find(after, target).is_some_and(|field| {
            // UIA checks the private ValuePattern in its own apartment and omits the edit value from the outline.
            field.get("value").map_or(native && target.role == "Edit", |value| value == text)
        })),
        Action::Click if toggle_role(&target.role) => Some(!target.secure && before.and_then(|tree| find(tree, target))
            .and_then(toggle).zip(find(after, target).and_then(toggle)).is_some_and(|(old, new)| old != new)),
        _ => None,
    }
}
