//! `Copy pane number`: the number of a pane on the clipboard, as `cursio ps` and `cursio whoami` print it (`build105`, t5).
//!
//! A person who wants to point an agent at a pane (`cursio read 7`, `cursio send 7 ...`, or a line to an agent that says which pane) had to open a
//! terminal and read the table of `cursio ps`. A pane's `PaneId` is the number the session server knows it by and the `CURSIO_PANE` of what runs in
//! it, and it is written by the ONE function that the command line writes it with (`control::pane_number`), so the two can never say different things.
//! The palette's command and the line of the pane's menu both come here.

use super::*;

impl Workspace {
    /// Puts the number of the pane `id` on the clipboard and says so on the pane and on the line at the window's foot, as `Copy session ID` does.
    /// A pane that is gone is not copied: a line of a menu that was open when its pane closed must not put a number on the clipboard that no pane has.
    pub(super) fn copy_pane_number(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if !self.panes.contains_key(&id) {
            return;
        }
        let number = crate::control::pane_number(u64::from(id));
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(number.clone()));
        let words = tr_f!("Pane number {number} copied", number = number);
        self.say(id, words.clone(), false, cx);
        cx.emit(WorkspaceEvent::Tell(words));
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_number/tests.rs"]
mod tests;
