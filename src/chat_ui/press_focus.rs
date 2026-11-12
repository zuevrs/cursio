//! A press anywhere on a Thread's own area makes its pane the one that has the keyboard.
//!
//! A Terminal pane takes the keyboard when it is pressed, wherever the press is. A Thread said that it had the keyboard in one place only, the field to
//! write in (`InputEvent::Focus`), so in a tab with two Threads a press on the transcript, on the blank room or on the head's row of the one that did not
//! have it left the window's idea of the pane in front where it was: only a press on the field switched to it.

use super::*;

impl ChatView {
    /// A press of the left button that reached the root of the Thread. The root listens in the bubble phase, where the deepest element is asked first, so
    /// whatever is inside has had the press already, and what it did with the keyboard is what is read here:
    /// - nothing took it (the blank room, the gaps between rows, the margins, a row that is no control): the field gets the keyboard and the window is told
    ///   (`ChatEvent::Focused`, which a press on the field says too);
    /// - a control took it and kept the keyboard for itself (another field, a button of the library, a control of a card: it focused its own handle, or said
    ///   `prevent_default` as GPUI's focusable elements do): that control keeps the keyboard and nothing is moved or told from here, its own event says what
    ///   the window needs to hear;
    /// - the words of the transcript took it (the kit's text view takes the keyboard to begin a selection, and the bar's keys and Copy look for the words
    ///   there): the selection and the keyboard stay as the words made them, and the window is told that this is the pane that was pressed.
    pub(super) fn press_in_the_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.default_prevented() {
            if keyboard_is_on_words(window) {
                cx.emit(ChatEvent::Focused);
            }
            return;
        }
        window.focus(&self.focus, cx);
        cx.emit(ChatEvent::Focused);
    }
}

/// Whether the keyboard is on the words of a Thread (the kit's text view, the key context `TextView`): the place a press that begins a selection leaves it.
fn keyboard_is_on_words(window: &Window) -> bool {
    window.context_stack().iter().any(|context| context.contains("TextView"))
}
