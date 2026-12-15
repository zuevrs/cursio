//! A window that is shown and draws nothing (b945, `research36` Study 1).
//!
//! On macOS the only thing that asks a window for frames is its display link, which GPUI starts when AppKit says that the window can be seen and stops
//! when it cannot. A start that finds no screen number, or a window that AppKit does not yet call visible, ends without a word; a link that fails to start
//! is only logged; and the link of a display is kept for good, so a display that comes back with the same id gets the old one (`gpui-pre-macos`
//! `window.rs` 836-856 and `display_link.rs`). Nothing then asks for a frame: the window stays as it was drawn last, and typing, resizing or `refresh`
//! cannot help, since they only mark it dirty. A person gets it back by clicking another window and back.
//!
//! So after each thing that may have left the link stopped (the Mac woke, a display came, went or changed, the window became visible) the window looks
//! twice, at half a second and at two seconds, whether a frame was drawn: it asks for one (`on_next_frame`, which the link runs at its first tick) and sees
//! whether that ran. A window that can be seen and drew none says so in its log (`window_log`) and is nudged: AppKit is asked to draw its view again
//! (`NSView::setNeedsDisplay`, which GPUI's own `activate` does for a window that is not visible), and its `displayLayer:` stops the link, draws one
//! frame and starts the link again. That is once for each look, so at most twice for one cause, and each is told. After a nudge the probe is armed again
//! a moment later, so that the second look sees the link and not the one frame that the nudge drew. A window that cannot be seen (covered, minimised, on a
//! display that is asleep) is not drawn on purpose, and is never nudged.
//!
//! A file dropped on the window is the last cause (`after_a_drop`): the drop comes out of the system's own loop for a drag, and the window looks, as it does after a wake, whether
//! the link kept drawing after it. The drop is told to the watch of its window by the pane that took it, which finds the watch by the window (`Watches`).
//!
//! One probe for each cause, no loop, and nothing asks for a frame while the window draws. A scripted run has no watch (`app.rs`). This is a defence and
//! not a look: a window that draws has nothing told and nothing changed.

use gpui_kit::{AnyWindowHandle, App, Global, Window, WindowId};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

/// What may have left the display link stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cause {
    /// The Mac woke from sleep.
    Woke,
    /// A display came, went or changed, or the window moved to another display.
    Display,
    /// The window became visible: it was covered, minimised, on another Space or on a display that was asleep.
    Shown,
    /// A file was dropped on the window: the drop comes out of the system's own loop for a drag.
    Dropped,
}

impl Cause {
    /// What the log says it was.
    fn words(self) -> &'static str {
        match self {
            Cause::Woke => "the Mac woke",
            Cause::Display => "a display changed",
            Cause::Shown => "the window became visible",
            Cause::Dropped => "a file was dropped on the window",
        }
    }
}

/// When the window looks after a cause, counted from it: early enough that nobody waits long for a window that stopped, late enough that a slow wake is
/// not taken for a stopped link. The second look is for a nudge that did not hold.
const LOOKS: [Duration; 2] = [Duration::from_millis(500), Duration::from_millis(2000)];

/// How long after a nudge the probe is armed again: the nudge draws one frame of its own first, and a probe that asked before it would see that frame.
const AFTER_NUDGE: Duration = Duration::from_millis(250);

/// What a look at the window finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Nothing to say: the window cannot be seen (it is not drawn on purpose), or it drew and no nudge was needed.
    Quiet,
    /// The window can be seen and drew no frame since the probe was armed: it is nudged.
    Stalled,
    /// The window drew a frame after a nudge.
    Drew,
}

/// What a look finds: whether the window can be seen, how many frames it drew since the probe was armed, and how many nudges came before this look.
pub(crate) fn found(visible: bool, frames: u32, nudged: usize) -> Look {
    match (visible, frames, nudged) {
        (false, _, _) | (true, 1.., 0) => Look::Quiet,
        (true, 0, _) => Look::Stalled,
        (true, 1.., _) => Look::Drew,
    }
}

/// The line for the window's log, when the look has one: what was found, how long after what, and what was done.
pub(crate) fn told(look: Look, cause: Cause, after: Duration, nudged: usize) -> Option<String> {
    let (ms, cause) = (after.as_millis(), cause.words());
    match (look, nudged) {
        (Look::Quiet, _) => None,
        (Look::Stalled, 0) => Some(format!("no frame was drawn in the {ms} ms after {cause}, and the window is visible: nudged it to draw (1 of {})", LOOKS.len())),
        (Look::Stalled, _) => Some(format!("still no frame in the {ms} ms after {cause}: nudged it again ({} of {})", nudged + 1, LOOKS.len())),
        (Look::Drew, _) => Some(format!("a frame was drawn again after the nudge, {ms} ms after {cause}")),
    }
}

/// Asks for a frame and counts it when it comes: the display link runs what was asked for at its first tick, and a stopped link never does. The one
/// `on_next_frame` of this file.
fn arm(window: &Window) -> Rc<Cell<u32>> {
    let frames = Rc::new(Cell::new(0));
    window.on_next_frame({
        let frames = frames.clone();
        move |_, _| frames.set(frames.get() + 1)
    });
    frames
}

/// The watch of one window: what it says to the log, how it nudges, and which cause is the newest.
pub(crate) struct Watch {
    /// The number of the newest cause: the looks of an older one that find a newer end without a word (a plugged display tells several causes in a row).
    newest: Cell<u64>,
    say: Box<dyn Fn(&str)>,
    nudge: Box<dyn Fn(&Window)>,
}

impl Watch {
    /// A watch that says its lines with `say` and nudges a window with `nudge`.
    pub(crate) fn new(say: impl Fn(&str) + 'static, nudge: impl Fn(&Window) + 'static) -> Rc<Self> {
        Rc::new(Self { newest: Cell::new(0), say: Box::new(say), nudge: Box::new(nudge) })
    }

    /// A cause that may have left the link stopped: a probe is armed now and the window looks at it twice.
    pub(crate) fn start(self: &Rc<Self>, window: &mut Window, cause: Cause, cx: &mut App) {
        let mine = self.newest.get() + 1;
        self.newest.set(mine);
        let mut frames = arm(window);
        let (watch, handle) = (self.clone(), window.window_handle());
        cx.spawn(async move |cx| {
            let mut waited = Duration::ZERO;
            for (nudged, after) in LOOKS.into_iter().enumerate() {
                cx.background_executor().timer(after.saturating_sub(waited)).await;
                waited = after;
                if watch.newest.get() != mine {
                    return;
                }
                let Ok(look) = handle.update(cx, |_, window, _| watch.look(window, frames.get(), cause, after, nudged)) else {
                    return;
                };
                // A window that cannot be seen or that drew has nothing more to be looked at for this cause, and the last look is the last.
                if look != Look::Stalled || nudged + 1 == LOOKS.len() {
                    return;
                }
                cx.background_executor().timer(AFTER_NUDGE).await;
                waited += AFTER_NUDGE;
                if watch.newest.get() != mine {
                    return;
                }
                let Ok(armed) = handle.update(cx, |_, window, _| arm(window)) else {
                    return;
                };
                frames = armed;
            }
        })
        .detach();
    }

    /// One look at a window: what it finds is told, and a window that can be seen and drew nothing is nudged.
    fn look(&self, window: &Window, frames: u32, cause: Cause, after: Duration, nudged: usize) -> Look {
        let look = found(window.is_visible(), frames, nudged);
        if let Some(words) = told(look, cause, after, nudged) {
            (self.say)(&words);
        }
        if look == Look::Stalled {
            (self.nudge)(window);
        }
        look
    }
}

/// What starts a watch of `window`: the Mac waking, a display coming, going or changing (for any window and for this one), and this window becoming
/// visible. The subscriptions are kept for the life of the app.
pub(crate) fn watch_over(window: AnyWindowHandle, watch: &Rc<Watch>, cx: &mut App) {
    // The windows that are gone are forgotten as a new one is put in.
    let open: Vec<WindowId> = cx.windows().iter().map(|open| open.window_id()).collect();
    let watches = cx.default_global::<Watches>();
    watches.0.retain(|id, _| open.contains(id));
    watches.0.insert(window.window_id(), watch.clone());
    cx.on_system_wake({
        let watch = watch.clone();
        move |cx| {
            window.update(cx, |_, window, cx| watch.start(window, Cause::Woke, cx)).ok();
        }
    })
    .detach();
    cx.observe_displays({
        let watch = watch.clone();
        move |_, cx| {
            window.update(cx, |_, window, cx| watch.start(window, Cause::Display, cx)).ok();
        }
    })
    .detach();
    window
        .update(cx, |_, window, _| {
            window
                .observe_window_display({
                    let watch = watch.clone();
                    move |window, cx| watch.start(window, Cause::Display, cx)
                })
                .detach();
            window
                .observe_window_visibility({
                    let watch = watch.clone();
                    move |visibility, window, cx| {
                        if visibility.is_visible() {
                            watch.start(window, Cause::Shown, cx);
                        }
                    }
                })
                .detach();
        })
        .ok();
}

/// The watch of each window that has one, so that a pane that knows only its window can tell it of a drop.
#[derive(Default)]
struct Watches(HashMap<WindowId, Rc<Watch>>);

impl Global for Watches {}

/// Whether a drop is a cause to look at the window: it carried files. A drop of nothing changes nothing on the screen, so a window that stands as it was after it is no window that stopped.
pub(crate) fn drop_is_cause(files: usize) -> bool {
    files > 0
}

/// `files` were dropped on `window`: it looks, as it does after a wake, whether the display link kept drawing, and is nudged if it did not. A window that has no watch (a scripted run has none)
/// is left alone.
pub(crate) fn after_a_drop(window: &mut Window, files: usize, cx: &mut App) {
    if !drop_is_cause(files) {
        return;
    }
    let Some(watch) = cx.try_global::<Watches>().and_then(|watches| watches.0.get(&window.window_handle().window_id()).cloned()) else {
        return;
    };
    watch.start(window, Cause::Dropped, cx);
}

/// The watch of the window as the app has it: what it says goes to the window's own log, and a nudge is the system's.
pub(crate) fn install(window: AnyWindowHandle, cx: &mut App) {
    watch_over(window, &Watch::new(crate::window_log::note, nudge), cx);
}

/// Asks for the window to be drawn again.
fn nudge(window: &Window) {
    #[cfg(target_os = "macos")]
    crate::macos::nudge_frames(window);
    // No other system has a display link of GPUI's own to be left stopped.
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

#[cfg(test)]
mod tests;
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
