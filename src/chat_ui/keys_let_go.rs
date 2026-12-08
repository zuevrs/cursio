//! What a Thread does with the keyboard when it is let go: the window is made to forget its fields.

use super::*;
use gpui_kit::component::WindowExt as _;

impl ChatView {
    /// Has the window forget this Thread's fields once the Thread is let go. The window keeps the field that last had the keyboard (`WindowExt::focused_input`: it holds that field until
    /// another field takes the keyboard, or until it is asked who has it, and then it finds that the one it kept has not), and a field that goes while it has the keyboard is never drawn
    /// again to hand it back. So the field of a Thread that was closed, with its words, its history and everything it started, stayed in the window for as long as no other field was
    /// written in (`closed_pane_lets_go_tests`). The keyboard is taken off it when it is in one of this Thread's fields, and the window is asked who has it.
    pub(super) fn forget_fields_when_let_go(&self, window: &Window, cx: &mut Context<Self>) {
        cx.on_release_in(window, |this, window, cx| {
            // A window that has no root of its own (a bare one that a test makes) keeps no such field and has nobody to ask.
            if window.root::<gpui_kit::base::Root>().flatten().is_none() {
                return;
            }
            if this.focus.is_focused(window) || this.keyboard_in_a_field(window, cx) {
                window.blur(cx);
            }
            window.focused_input(cx);
        })
        .detach();
    }
}
