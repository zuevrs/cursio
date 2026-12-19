//! Whether the keyboard is in a field that the Thread draws besides its line to write in: what the window asks to note which pane the keyboard is
//! in (`Workspace::sync_focus`).

use super::*;

impl ChatView {
    /// Whether the keyboard is in one of the fields that this Thread draws besides the line to write in, whose handle (`focus`) is what the pane answers with
    /// itself: the card that asks (its words and its offers), the bar of the find, the box that edits his message, or the place that answers a pane of the
    /// roster. Each has a handle of its own and is drawn beside the line and not inside it, so `focus.contains_focused` does not see them, and a press into one
    /// of them left the window thinking that the keyboard was in the pane beside: it starred that pane, and Command-W asked to close its agent. The lines that wait for their turn are
    /// another: the handle of their card has the keyboard while the arrows walk them. The complete list of a row's files is the last: it hangs over the pane from the chip `More`, and
    /// the keyboard walks its lines and takes files off there, so a pane in a tab of two is the one that has it while it is open (and the list is not left with the keyboard when its
    /// pane has no room to draw it, `give_up`).
    pub(crate) fn keyboard_in_a_field(&self, window: &Window, cx: &App) -> bool {
        self.find_has_keyboard(window, cx)
            || self.ask.focus.contains_focused(window, cx)
            || self.editing.as_ref().is_some_and(|edit| gpui_kit::Focusable::focus_handle(&edit.field, cx).is_focused(window))
            || self.family_field_in_use(window, cx).is_some()
            || self.queue_focus.is_focused(window)
            || self.keyboard_in_attach_list(window, cx)
    }
}
