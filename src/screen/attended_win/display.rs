//! A display, looked at and nothing more.
//!
//! The person may approve the sight of one whole display instead of one window. What that approves is a list of what is on it: which windows, in which order, of which
//! program, with what title, and where. The list is made without reading inside any window, so nothing that a window holds is told, and it approves no input: there is
//! no element, frame or call in it. To work in one of those windows the host makes a lease for that window, which is approved on its own; the name of the window in the
//! list is what it asks that lease with.
//!
//! A window that is never a target (Cursio's own, an elevated or protected program, another user's, a prompt of the system, a window that asked not to be captured) is
//! counted and not described: what it is called and what its title says are not told, in a list any more than in a lease.

use super::backend::{Backend, Monitor, Process};
use super::geometry::Geometry;
use super::identity::{Identity, Live};
use super::lookup::said;
use super::protect;
use super::wire::Refusal;
use serde_json::{Value, json};

/// The spelling of a token begins with this, so that it is told from the name of a window (`w1`) and from a later spelling.
const PREFIX: &str = "d1";

/// The most windows that a listing describes, and the most that are asked about: a list of more than that is cut, and the cut is counted.
pub(super) const MOST_LISTED: usize = 100;
const MOST_ASKED: usize = 2000;

pub(super) fn token(id: u32) -> String {
    format!("{PREFIX}:{id:x}")
}

/// Reads the name of a display. Only the spelling that [`token`] writes is taken: lower case, no leading zeros, nothing before or after.
pub(super) fn parse(text: &str) -> Result<u32, Refusal> {
    let bad = || Refusal::new("bad_token", "that is not the name of a display that this adapter made");
    let Some((PREFIX, number)) = text.split_once(':') else { return Err(bad()) };
    if number.is_empty() || number.len() > 8 || !number.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(bad());
    }
    let id = u32::from_str_radix(number, 16).map_err(|_| bad())?;
    if token(id) != text {
        return Err(bad());
    }
    Ok(id)
}

/// What is on the display: its size, and its windows from the front to the back, as the person sees them. A window is on the display when it is shown and some of it
/// is over the display; its place is the part that is.
pub(super) fn list(backend: &impl Backend, monitor: &Monitor) -> Value {
    let snapshot = || {
        let mut layout = backend.monitors();
        layout.sort_by_key(|screen| screen.id);
        (super::geometry::sane(&layout) && layout.contains(monitor)
            && backend.dpi_aware() && backend.input_desktop_is_default()).then_some(layout)
    };
    // A display listing carries no input authority. Withhold the entire list
    // if enumeration straddles a layout change, including another monitor.
    let changed = || json!({
        "code": "display_changed",
        "reason": "The desktop or display scale changed. Choose the display again",
        "windows": [],
    });
    let Some(before) = snapshot() else { return changed() };
    // The places are in the points of the display, from its top left corner.
    let points = Geometry { window: monitor.rect, dpi: monitor.dpi, layout: Vec::new() };
    let all = backend.top_levels();
    let (mut listed, mut withheld, mut omitted) = (Vec::new(), 0_usize, all.len().saturating_sub(MOST_ASKED));
    let front = backend.foreground();
    for hwnd in all.into_iter().take(MOST_ASKED) {
        let Some(window) = backend.window(hwnd) else { continue };
        if window.root != window.hwnd || !window.visible || window.minimized || window.cloaked {
            continue;
        }
        let Some(part) = window.rect.intersect(&monitor.rect) else { continue };
        let process = match backend.process(window.pid) {
            Process::Alive(process) => process,
            Process::Gone | Process::Denied => {
                withheld += 1;
                continue;
            }
        };
        let live = Live { window, process };
        if protect::classify(backend, &live).is_err() {
            withheld += 1;
            continue;
        }
        if listed.len() >= MOST_LISTED {
            omitted += 1;
            continue;
        }
        let at = points.points(part);
        listed.push(json!({
            "window": Identity::of(&live.window, &live.process).token(),
            "app": said(&live.process.image),
            "title": said(&live.window.title),
            "at": at,
            "front": front == Some(live.window.hwnd),
        }));
    }
    if snapshot().as_ref() != Some(&before) { return changed() }
    let size = points.points(monitor.rect);
    json!({
        "display": { "size": [size[2], size[3]], "dpi": monitor.dpi, "scale": points.scale() },
        "windows": listed,
        "withheld": withheld,
        "omitted": omitted,
    })
}
