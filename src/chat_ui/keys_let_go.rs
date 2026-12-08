//! What a Thread does with the keyboard when it is let go: the window is made to forget its fields.

use super::*;

impl ChatView {
    /// Has the window forget this Thread's fields once the Thread is let go. The window keeps the field that last had the keyboard (`WindowExt::focused_input`: it holds that field until
    /// another field takes the keyboard, or until it is asked who has it, and then it finds that the one it kept has not), and a field that goes while it has the keyboard is never drawn
    /// again to hand it back. So the field of a Thread that was closed, with its words, its history and everything it started, stayed in the window for as long as no other field was
    /// written in (`closed_pane_lets_go_tests`). The keyboard is taken off it when it is in one of this Thread's fields, and the window is asked who has it (`keyboard_let_go`, which also
    /// leaves a window alone that cannot be asked).
    pub(super) fn forget_fields_when_let_go(&self, window: &Window, cx: &mut Context<Self>) {
        crate::keyboard_let_go::forget_when_let_go(window, cx, |this: &ChatView, window, cx| this.focus.is_focused(window) || this.keyboard_in_a_field(window, cx));
    }
}
