// Included inside tree::mac to use the same window resolver, attribute
// ownership rules and child ordering as read_shared_tree and press_element_if.
use super::*;
use crate::screen::attended_mac::field::{self, Delivery};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementIsAttributeSettable(element: AXUIElementRef, key: CFStringRef, answer: *mut u8) -> AXError;
    fn AXUIElementGetTypeID() -> usize;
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
