//! What a scripted run reaches of the screen share's windows (an offscreen build only). The controller of the run and the words of its steps are `harness/share_stand_in.rs`; this is the one
//! place where it meets what the Thread draws: the strip's own press, the windows asked to draw again, and the two panels over the screen.

use super::{screen_share, screen_strip};
use crate::screen::attended_ui as share;
use gpui_kit::{AnyWindowHandle, App};

/// One of the two panels over the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Panel {
    Strip,
    Marks,
}

/// The windows are asked to draw again, and the panels follow what the share says now.
pub(crate) fn changed(cx: &mut App) {
    screen_share::changed(cx);
}

/// A press of the person, the very one that a button of the Thread or of the strip makes.
pub(crate) fn press(intent: share::Intent, cx: &mut App) {
    screen_share::press(intent, cx);
}

/// The window of a panel, while it is open.
pub(crate) fn panel(which: Panel, cx: &App) -> Option<AnyWindowHandle> {
    let (strip, marks) = screen_strip::open_panels(cx);
    match which {
        Panel::Strip => strip,
        Panel::Marks => marks,
    }
}
