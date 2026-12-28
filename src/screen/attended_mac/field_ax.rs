// Included inside tree::mac to use the same window resolver, attribute
// ownership rules and child ordering as read_shared_tree and press_element_if.
use super::*;
use crate::screen::attended_mac::field::{self, Delivery};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementIsAttributeSettable(element: AXUIElementRef, key: CFStringRef, answer: *mut u8) -> AXError;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementGetPid(element: AXUIElementRef, pid: *mut i32) -> AXError;
}

fn ax(object: &CFType) -> AXUIElementRef {
    object.as_CFTypeRef() as AXUIElementRef
}

// AXSubrole is optional. A failed read, a wrong type or a timeout is not
// evidence of a missing subrole.
fn subrole(element: AXUIElementRef) -> Option<Option<String>> {
    let key = CFString::from_static_string("AXSubrole");
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(element, key.as_concrete_TypeRef(), &mut out) };
    const UNSUPPORTED: AXError = -25205;
    const NO_VALUE: AXError = -25212;
    if matches!(err, UNSUPPORTED | NO_VALUE) { return Some(None) }
    if err != K_AX_ERROR_SUCCESS || out.is_null() { return None }
    let object = unsafe { CFType::wrap_under_create_rule(out) };
    let name = object.downcast::<CFString>()?.to_string();
    (!name.trim().is_empty()).then_some(Some(name))
}

fn plain(element: AXUIElementRef) -> Option<AxNode> {
    let mut node = read_identity(element);
    node.subrole = subrole(element)?;
    if node.role == "AXUnknown" || node.is_secure() { return None }
    Some(node)
}

pub(crate) fn replace_field(
    window: &Window,
    path: &[usize],
    original: &AxNode,
    text: &str,
    authorized: &dyn Fn(bool) -> bool,
    current_grant: &dyn Fn() -> bool,
) -> Delivery {
    let Ok((application, shared)) = target_pair(window) else { return Delivery::Blocked };
    let key = CFString::from_static_string("AXValue");
    let replacement = CFString::new(text);
    let sample = |expected: &str| {
        let mut current = shared.clone();
        for &index in path {
            plain(ax(&current))?;
            current = attr_children(ax(&current)).into_iter().nth(index)?;
            if current.type_of() != unsafe { AXUIElementGetTypeID() } { return None }
        }
        let (app, actual) = target_pair(window).ok()?;
        let keyboard = copy_attr(ax(&app), "AXFocusedUIElement")?;
        if app != application || !press_has_focus(&shared, &actual, copy_attr(ax(&app), "AXFocusedWindow").as_ref(), attr_bool(ax(&app), "AXFrontmost"))
            || keyboard.type_of() != unsafe { AXUIElementGetTypeID() }
            || copy_attr(ax(&keyboard), "AXWindow").as_ref() != Some(&shared)
            || (current == keyboard) != original.focused
        {
            return None;
        }
        plain(ax(&keyboard))?;
        let element = ax(&current);
        let mut live = plain(element)?;
        live.focused = attr_bool(element, "AXFocused")?;
        live.enabled = attr_bool(element, "AXEnabled");
        if !field::ordinary(&live) || copy_attr(element, "AXWindow").as_ref() != Some(&shared) {
            return None;
        }
        let mut writable = 0u8;
        if unsafe { AXUIElementIsAttributeSettable(element, key.as_concrete_TypeRef(), &mut writable) } != K_AX_ERROR_SUCCESS || writable != 1 {
            return None;
        }
        let value = copy_attr(element, "AXValue")?.downcast::<CFString>()?;
        // Compare native strings too. A conversion through a C string
        // must not make an embedded zero or a malformed suffix disappear.
        if value != CFString::new(expected) { return None }
        live.value = Some(value.to_string());
        if !field::matches(original, &live, expected)
            || subrole(element)? != live.subrole
            || attr_string(element, "AXRole").as_deref() != Some(live.role.as_str())
            || attr_bool(element, "AXEnabled") != Some(true)
            || copy_attr(element, "AXWindow").as_ref() != Some(&shared)
            || copy_attr(ax(&app), "AXFocusedWindow").as_ref() != Some(&shared)
            || attr_bool(ax(&app), "AXFrontmost") != Some(true)
            || copy_attr(ax(&app), "AXFocusedUIElement").as_ref() != Some(&keyboard)
        {
            return None;
        }
        Some((current, keyboard))
    };
    let Some(old) = original.value.as_deref() else { return Delivery::Blocked };
    field::replace(old, text, |expected, after| {
        if !authorized(after) { return None }
        let target = sample(expected)?;
        current_grant().then_some(target)
    }, |(element, _), _| unsafe {
        AXUIElementSetAttributeValue(ax(element), key.as_concrete_TypeRef(), replacement.as_CFTypeRef()) == K_AX_ERROR_SUCCESS
    })
}

// A scroll area can contain several scroll bars, including nested areas.
// Follow only its explicit vertical relationship, never a nearby bar.
use crate::screen::attended_mac::scroll::{self, Position};

fn has_step(bar: AXUIElementRef, action: &CFString) -> bool {
    let mut out: CFArrayRef = std::ptr::null();
    if unsafe { AXUIElementCopyActionNames(bar, &mut out) } != K_AX_ERROR_SUCCESS || out.is_null() {
        return false;
    }
    let names: CFArray = unsafe { CFArray::wrap_under_create_rule(out) };
    names.iter().any(|name| {
        if (*name).is_null() { return false }
        let value = unsafe { CFType::wrap_under_get_rule(*name as CFTypeRef) };
        value.downcast::<CFString>().as_ref() == Some(action)
    })
}

fn owned_by(element: &CFType, pid: i32) -> bool {
    if element.type_of() != unsafe { AXUIElementGetTypeID() } || pid <= 0 { return false }
    let mut actual = 0;
    let error = unsafe { AXUIElementGetPid(ax(element), &mut actual) };
    error == K_AX_ERROR_SUCCESS && actual == pid
}

pub(crate) fn scroll_area(
    window: &Window,
    path: &[usize],
    original: &AxNode,
    lines: i64,
    authorized: &dyn Fn(bool) -> bool,
    current_grant: &dyn Fn() -> bool,
) -> Delivery {
    let Ok((application, shared)) = target_pair(window) else { return Delivery::Blocked };
    // The controller counts lines downward, while the bar grows toward its maximum.
    let action = CFString::from_static_string(if lines > 0 { "AXIncrement" } else { "AXDecrement" });
    let Some(owner) = copy_attr(ax(&application), "AXFocusedUIElement") else { return Delivery::Blocked };
    if !owned_by(&owner, window.pid)
        || copy_attr(ax(&owner), "AXWindow").as_ref() != Some(&shared)
        || plain(ax(&owner)).is_none()
        || copy_attr(ax(&application), "AXFocusedWindow").as_ref() != Some(&shared)
        || attr_bool(ax(&application), "AXFrontmost") != Some(true)
    {
        return Delivery::Blocked;
    }
    let resolve = || {
        let mut area = shared.clone();
        for &index in path {
            plain(ax(&area))?;
            if attr_bool(ax(&area), "AXEnabled") == Some(false) { return None }
            area = attr_children(ax(&area)).into_iter().nth(index)?;
            if !owned_by(&area, window.pid) { return None }
        }
        Some(area)
    };
    let Some(area) = resolve() else { return Delivery::Blocked };
    if copy_attr(ax(&area), "AXWindow").as_ref() != Some(&shared) || plain(ax(&area)).is_none() {
        return Delivery::Blocked;
    }
    let Some(vertical) = copy_attr(ax(&area), "AXVerticalScrollBar") else { return Delivery::Blocked };
    let sample = |after| {
        if !authorized(after) || resolve()? != area { return None }
        let mut live = plain(ax(&area))?;
        live.enabled = attr_bool(ax(&area), "AXEnabled");
        live.focused = attr_bool(ax(&area), "AXFocused").unwrap_or(false);
        if !scroll::same_area(original, &live) { return None }
        if copy_attr(ax(&area), "AXWindow").as_ref() != Some(&shared) { return None }
        let bar = copy_attr(ax(&area), "AXVerticalScrollBar")?;
        if bar != vertical || !owned_by(&bar, window.pid) || copy_attr(ax(&bar), "AXWindow").as_ref() != Some(&shared)
            || copy_attr(ax(&bar), "AXParent").as_ref() != Some(&area) || plain(ax(&bar))?.role != "AXScrollBar"
            || attr_string(ax(&bar), "AXOrientation").as_deref() != Some("AXVerticalOrientation")
            || attr_bool(ax(&bar), "AXEnabled") != Some(true) || !has_step(ax(&bar), &action)
        {
            return None;
        }
        let (app, actual) = target_pair(window).ok()?;
        let keyboard = copy_attr(ax(&app), "AXFocusedUIElement")?;
        if app != application || actual != shared || !owned_by(&keyboard, window.pid)
            || keyboard != owner || (keyboard == area) != original.focused || copy_attr(ax(&keyboard), "AXWindow").as_ref() != Some(&shared)
        {
            return None;
        }
        if plain(ax(&keyboard)).is_none() { return None }
        let number = |key: &'static str| copy_attr(ax(&bar), key)?.downcast::<CFNumber>()?.to_f64();
        let position = Position { min: number("AXMinValue")?, max: number("AXMaxValue")?, value: number("AXValue")? };
        if copy_attr(ax(&area), "AXWindow").as_ref() != Some(&shared)
            || copy_attr(ax(&bar), "AXWindow").as_ref() != Some(&shared)
            || copy_attr(ax(&bar), "AXParent").as_ref() != Some(&area)
            || copy_attr(ax(&area), "AXVerticalScrollBar").as_ref() != Some(&bar)
            || !press_has_focus(&shared, &actual, copy_attr(ax(&app), "AXFocusedWindow").as_ref(), attr_bool(ax(&app), "AXFrontmost"))
            || copy_attr(ax(&app), "AXFocusedUIElement").as_ref() != Some(&keyboard)
            || !current_grant()
        {
            return None;
        }
        Some(((area.clone(), bar, keyboard), position))
    };
    scroll::run(lines, sample, |(_, bar, _), _| unsafe {
        AXUIElementPerformAction(ax(bar), action.as_concrete_TypeRef()) == K_AX_ERROR_SUCCESS
    })
}

/// Resolve the exact AX keyboard owner immediately before process-local delivery.
pub(crate) fn key(window: &Window, path: &[usize], original: &AxNode, chord: &str,
    authorized: &dyn Fn() -> bool, current: &dyn Fn() -> bool) -> Delivery {
    use crate::screen;
    let Ok(key) = screen::parse_key(chord) else { return Delivery::Blocked };
    let receiver = || {
        let (app, shared) = target_pair(window).ok()?;
        let mut node = shared.clone();
        for &index in path {
            plain(ax(&node))?;
            node = attr_children(ax(&node)).into_iter().nth(index)?;
            if !owned_by(&node, window.pid) { return None }
        }
        let live = plain(ax(&node))?;
        (live.role == original.role && live.subrole == original.subrole
            && attr_bool(ax(&node), "AXEnabled") == Some(true)
            && attr_bool(ax(&node), "AXFocused") == Some(true)
            && copy_attr(ax(&node), "AXWindow").as_ref() == Some(&shared)
            && copy_attr(ax(&app), "AXFocusedWindow").as_ref() == Some(&shared)
            && attr_bool(ax(&app), "AXFrontmost") == Some(true)
            && copy_attr(ax(&app), "AXFocusedUIElement").as_ref() == Some(&node)).then_some(node)
    };
    let Some(owner) = receiver() else { return Delivery::Blocked };
    if !authorized() || receiver().as_ref() != Some(&owner) || !current() { return Delivery::Blocked }
    if screen::platform::press(&[key], screen::Delivery::Process(window.pid)).is_ok() && current() {
        Delivery::Verified
    } else {
        Delivery::Unconfirmed
    }
}
