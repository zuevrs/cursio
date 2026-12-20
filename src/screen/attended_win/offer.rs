//! The windows that a person may choose from, and no others.
//!
//! On a Mac the list that the screen button opens is every window that the system lets this program see. On a PC nothing is listed that a look would not be made of: each window of
//! the system's list (front to back) is asked the same of Windows that the first look of a lease asks before it makes one (`ops::vouched`), and a window that a look would refuse, end
//! or hold is left out. So a person is not offered Cursio's own windows, a program that has more rights than this one, another person's or another session's, the prompts of the system,
//! a window that has asked not to be captured, a window that is minimized, hidden or on another desktop, the desktop and the taskbar, or a window with no title to tell it by. What is
//! left is the list, and it is the only thing that the person can choose from (`platform::Looks`).
//!
//! Making the list reads nothing inside a window: it asks the facts that the adapter stands on (`Backend::window`, `process`, `monitors`, `top_levels`), and a `&impl Backend` has no
//! way to ask for a tree, to act, or to draw a frame (those take `&mut self`).

use super::backend::{Backend, Hwnd, Process};
use super::door::app_of;
use super::identity::Identity;
use super::ops::{UNWIRED, vouched};
use super::wire::tidy;
use super::{geometry, presence};
use crate::screen::Window;

/// The most windows of the system's list that are looked at, front to back. A screen has some dozens of top-level windows, most of them never shown; a list that has to be longer than this
/// to find what a person wants is one that they would not read.
pub(super) const MOST_LOOKED_AT: usize = 256;

/// The most characters of a title that are told: a window may give any length, and the person reads it on a card and in a line.
const MOST_TITLE: usize = 120;

/// The least a window is, in points, to be offered. It is what a window of a screen of a Mac has to be to be picked (`window_capture::takeable`): a smaller one is a tool tip or a part
/// of the desktop and not a window that a person means.
const LEAST_WIDTH: f64 = 100.0;
const LEAST_HEIGHT: f64 = 60.0;

/// The windows that make up the desktop itself: the desktop, its second layer, the taskbar of the first monitor and of the others, and the overflow of its notification area. They are
/// visible, and they are the shell's and nobody's window to lend.
const SHELL_CLASSES: [&str; 5] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "NotifyIconOverflowWindow"];

/// A window that may be chosen: what the person is told of it, and what a lease for it would call it, which is how the same window is known again.
#[derive(Debug)]
pub(super) struct Choice {
    /// The number that Windows gives the window.
    pub hwnd: u32,
    /// `Identity::token` of the window as it was when the list was made.
    pub token: String,
    /// What the person is told: the program's name, the title, and the window's size and place in points. Its `id` is the system's number, which the list replaces with a ticket.
    pub window: Window,
}

/// The windows that may be chosen, front to back and no more than `most`, or the words of why there is no list: no backend stands behind the adapter, the screen is not the person's
/// ordinary desktop, or Cursio does not count in the real pixels of every monitor, which makes every place that Windows tells untrue.
pub(super) fn choices(backend: &impl Backend, most: usize) -> Result<Vec<Choice>, String> {
    if !backend.wired() {
        return Err(UNWIRED.to_string());
    }
    presence::calm(backend).map_err(|refusal| refusal.reason)?;
    geometry::counted(backend).map_err(|refusal| refusal.reason)?;
    if !geometry::sane(&backend.monitors()) {
        return Err("Windows described the monitors in a way that cannot be, so no window can be placed on the screen".to_string());
    }
    let mut found = Vec::new();
    for hwnd in backend.top_levels().into_iter().take(MOST_LOOKED_AT) {
        if found.len() >= most {
            break;
        }
        found.extend(choice_of(backend, hwnd));
    }
    Ok(found)
}

/// The window if a person may choose it. The cheap facts are asked first, so that a window that is not shown is not asked of its program.
fn choice_of(backend: &impl Backend, hwnd: Hwnd) -> Option<Choice> {
    let number = u32::try_from(hwnd).ok().filter(|number| *number != 0)?;
    let facts = backend.window(hwnd)?;
    if facts.root != hwnd || !facts.visible || facts.minimized || facts.cloaked || SHELL_CLASSES.iter().any(|class| facts.class.eq_ignore_ascii_case(class)) {
        return None;
    }
    let title: String = tidy(&facts.title).trim().chars().take(MOST_TITLE).collect();
    if title.is_empty() {
        return None;
    }
    let Process::Alive(process) = backend.process(facts.pid) else { return None };
    let identity = Identity::of(&facts, &process);
    // The same facts that a first look asks, and the window must be one that a look would take: with the real pixels counted, on a monitor, and of a program that a look would not refuse.
    let (live, geometry) = vouched(backend, &identity, None, false).ok()?;
    let scale = geometry.scale();
    let (width, height) = (f64::from(live.window.rect.w) / scale, f64::from(live.window.rect.h) / scale);
    if width < LEAST_WIDTH || height < LEAST_HEIGHT {
        return None;
    }
    let window = Window {
        id: number,
        pid: i32::try_from(live.process.pid).ok()?,
        app: app_of(&live.process.image),
        title,
        layer: 0,
        alpha: 1.0,
        x: f64::from(live.window.rect.x) / scale,
        y: f64::from(live.window.rect.y) / scale,
        width,
        height,
    };
    Some(Choice { hwnd: number, token: identity.token(), window })
}
