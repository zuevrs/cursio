//! The system's Quit pressed where no window of the app takes it. An action goes to the window that has the keyboard first and to the app after it: the first window has its own `Quit`
//! (`Shell::quit`, which asks before it ends what would be lost), but the settings window, the window of an agent taken out of the first, the Quick Terminal's panel and a moment with
//! no window in front have none, so the app's own answer was to quit at once, with none of the questions that the first window asks (the review comments that no prompt has taken, the
//! panes that no server holds, the program of the Quick Terminal's shell). The app's answer is now the first window's Quit. The line of the menu bar's list and the tray's (`Command::Quit`) is
//! pressed with the window out of sight as well, and goes the same way: a question that it puts brings the window to the person.

use super::*;
use gpui_kit::{AnyWindowHandle, Global};

/// The first window, which every other window of the app leaves the questions of a quit to.
struct FirstWindow(AnyWindowHandle);

impl Global for FirstWindow {}

/// Told by the shell as it is made, from its own window.
pub(super) fn first_window_is(window: &Window, cx: &mut App) {
    cx.set_global(FirstWindow(window.window_handle()));
}

/// The app's answer to `Quit` for a window that has none of its own. Called once, by `app::run`.
pub(crate) fn route_quit(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| quit_elsewhere(cx));
}

fn quit_elsewhere(cx: &mut App) {
    let first = cx.try_global::<FirstWindow>().and_then(|first| first.0.downcast::<Shell>());
    // A first window that cannot be reached (it is gone, or this is in the middle of its own update) leaves nobody to ask: the app ends as it did.
    let Some(first) = first else { return cx.quit() };
    if first.update(cx, |shell, window, cx| shell.quit_from_elsewhere(window, cx)).is_err() {
        cx.quit();
    }
}

impl Shell {
    /// What the first window does for a Quit that was pressed in another: the questions it asks for its own, and the end where none is put.
    pub(super) fn quit_from_elsewhere(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asks_for_a_quit_from_elsewhere(window, cx) {
            return;
        }
        self.quit_now(window, cx);
    }

    /// Whether a question was put and the end waits. Where one is, the window comes forward with the keyboard in it, so that the line is read where it stands and the same press again, after the
    /// time to read it, answers it; where none is, the window is not brought forward for an end that asks nothing.
    pub(super) fn asks_for_a_quit_from_elsewhere(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let asks = self.quit_asks(cx);
        if asks {
            self.show(window, cx);
        }
        asks
    }
}
