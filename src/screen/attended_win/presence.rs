//! Whether the window is where the person is looking.
//!
//! An agent works in a window that the person can see, with the keyboard of that window and nobody else's. So before anything is done: the screen is the ordinary
//! desktop (not locked, not showing a prompt of the system), the window is shown (not minimized, not hidden, not cloaked on another virtual desktop), nothing of its own
//! program is blocking it (an open dialog has to be answered by the person), it is the window in front, and the place of the element is not under another window.

use super::backend::{Backend, Rect, WindowFacts};
use super::identity::Identity;
use super::wire::Refusal;

/// The screen is the person's ordinary desktop: not locked, not showing a prompt of the system.
pub(super) fn calm(backend: &impl Backend) -> Result<(), Refusal> {
    if backend.input_desktop_is_default() {
        return Ok(());
    }
    Err(Refusal::new("locked", "the screen is locked or is showing a prompt of the system"))
}

/// The window is on the screen of the person, and the screen is theirs.
pub(super) fn shown(backend: &impl Backend, window: &WindowFacts) -> Result<(), Refusal> {
    calm(backend)?;
    if window.minimized {
        return Err(Refusal::new("minimized", "Restore the minimized window and resume"));
    }
    if !window.visible {
        return Err(Refusal::new("hidden", "Show the hidden window and resume"));
    }
    if window.cloaked {
        return Err(Refusal::new("cloaked", "Switch to the desktop showing the window and resume"));
    }
    Ok(())
}

/// The window has the keyboard and nothing of its own program blocks it.
pub(super) fn in_front(backend: &impl Backend, identity: &Identity, window: &WindowFacts) -> Result<(), Refusal> {
    if !window.enabled {
        return Err(Refusal::new("blocked", "a dialog of that program has to be answered first"));
    }
    if backend.foreground() != Some(identity.hwnd) {
        return Err(Refusal::new("not_foreground", "Bring the shared window to the front and resume"));
    }
    Ok(())
}

/// Additional child hit tests at five points: the middle, and one inside each corner. A window that lies over the corner of an element and not over its middle still hides what the person
/// is asked to approve.
fn samples(place: Rect) -> [(i32, i32); 5] {
    let (across, down) = (place.w / 4, place.h / 4);
    let (left, top) = (place.x.saturating_add(across), place.y.saturating_add(down));
    let right = place.x.saturating_add(place.w).saturating_sub(1).saturating_sub(across);
    let bottom = place.y.saturating_add(place.h).saturating_sub(1).saturating_sub(down);
    [place.center(), (left, top), (right, top), (left, bottom), (right, bottom)]
}

/// The window is what a person sees over the whole of what they see of an element, and not another window that lies over any of it.
pub(super) fn uncovered(backend: &impl Backend, identity: &Identity, parts: &[Rect]) -> Result<(), Refusal> {
    // WindowFromPoint can cross a desktop switch or display change. Keep
    // the same owner, scale and desktop on both sides of those calls.
    let owner = || {
        let window = backend.window(identity.hwnd)
            .filter(|w| w.hwnd == identity.hwnd && w.root == identity.hwnd
                && w.pid == identity.pid && w.thread == identity.thread)
            .ok_or_else(|| Refusal::new("window_gone", "Choose the shared window again"))?;
        shown(backend, &window)?;
        in_front(backend, identity, &window)?;
        super::geometry::counted(backend)?;
        let geometry = super::geometry::Geometry::of(&window, backend.monitors())?;
        Ok::<_, Refusal>((geometry, window.title))
    };
    let before = owner()?;
    if parts.iter().any(|part| before.0.window.intersect(part) != Some(*part)
        || !before.0.layout.iter().any(|screen| screen.rect.intersect(part) == Some(*part))) {
        return Err(Refusal::new("stale_frame", "The control moved across displays. Look again"));
    }
    if !super::backend::clear_to(identity.hwnd, parts, backend.top_levels(), |hwnd| backend.window(hwnd))
        || parts.iter().flat_map(|part| samples(*part)).any(|(x, y)| backend.window_at(x, y) != Some(identity.hwnd)) {
        return Err(Refusal::new("covered", "Uncover the control and resume"));
    }
    if owner()? != before {
        return Err(Refusal::new("stale_frame", "The window or display scale changed. Look again"));
    }
    Ok(())
}
