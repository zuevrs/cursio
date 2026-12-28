//! The inspector can use AX directly. The attended path has its own,
//! stricter, foreground-only contract and never borrows a user's focus.
use super::*;
use crate::screen::attended_host::bridge::focus::{Delivery, delivery, restore};
use std::time::{Duration, Instant};

fn front() -> Option<i32> {
    crate::screen::app_in_front()?.pid
}

fn prior_window(pid: i32) -> Option<Window> {
    crate::screen::windows_on_screen().ok()?.into_iter()
        .find(|row| row.pid == pid && row.layer == 0 && row.visible() && window_focused(row))
}

pub(super) fn press(window: &Window, shared: &CFType, element: AXUIElementRef) -> Result<(), String> {
    let before = scene::hands();
    let original = scene::Scene::observe(window.id).filter(|s| s.matches(window)).ok_or("The window changed")?;
    let identity = read_identity(element);
    if identity.is_secure() { return Err("The control is protected".into()) }
    let role = attr_string(element, "AXRole").ok_or("The control changed")?;
    let prior = front().ok_or("Cannot verify the active application")?;
    let previous = (prior != window.pid).then(|| prior_window(prior)).flatten();
    let mode = delivery(&role, prior == window.pid && window_focused(window));
    let quiet = || scene::hands() == before;
    let active = || front() == Some(window.pid) && window_focused(window);
    let send = || -> Result<(), String> {
        if mode == Delivery::Borrow {
            if previous.is_none() || front() != Some(prior) { return Err("Cannot preserve the active window".into()) }
            let settled = bring_forward(window, &quiet)?;
            let deadline = Instant::now() + Duration::from_millis(300);
            loop {
                if !quiet() || Instant::now() >= deadline { return Err("The target did not settle".into()) }
                if settled() && active() { break }
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        let (_, actual) = target_pair(window)?;
        if actual != *shared || copy_attr(element, "AXWindow").as_ref() != Some(shared)
            || attr_bool(element, "AXEnabled") == Some(false) || !supports_press(element)
            || read_identity(element) != identity || scene::Scene::observe(window.id).as_ref() != Some(&original)
            || (mode == Delivery::Borrow && !active()) || !quiet()
        {
            return Err("The control changed before the press".into());
        }
        let action = CFString::from_static_string("AXPress");
        let err = unsafe { AXUIElementPerformAction(element, action.as_concrete_TypeRef()) };
        if err == K_AX_ERROR_SUCCESS { Ok(()) } else { Err(format!("AXPress failed on window {} (AXError {err})", window.id)) }
    };
    let result = send();
    if let Some(previous) = previous
        && restore(prior, window.pid, front(), quiet()) && window_focused(window)
        && window_focused(&previous) && quiet()
        && let Ok((app, _)) = target_pair(&previous)
    {
        // Retain the old app's own selected window. Never raise a sibling,
        // retry a press or undo a person's intervening switch.
        let key = CFString::from_static_string("AXFrontmost");
        if restore(prior, window.pid, front(), quiet()) {
            unsafe {
                AXUIElementSetAttributeValue(app.as_CFTypeRef() as AXUIElementRef, key.as_concrete_TypeRef(),
                    CFBoolean::true_value().as_CFTypeRef());
            }
        }
    }
    result
}
