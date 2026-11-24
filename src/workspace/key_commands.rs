//! The window's side of a key that runs several commands (b3659; `keymap/run_commands.rs` is what the file says and the run itself). A key of `[[key_commands]]` reaches
//! the window as the action `RunKeyCommands`, with the entry's place in the list that the keymap was made from, and the commands go out one after another
//! to what has the keyboard when each one's turn comes, which is when the pane that has it is up (`keyboard_pane_is_up`).

use super::*;
use crate::keymap::{live, run_commands};

impl Workspace {
    /// A key of an entry was pressed: its commands run in the order of the file. A key whose entry the file no longer has (the keymap is made again when
    /// the file changes, so this is a press in that moment) runs nothing.
    pub(super) fn run_key_commands(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let entries = live::key_commands();
        let Some(entry) = entries.get(at) else { return };
        // A window that is gone has nothing to wait for.
        let this = cx.weak_entity();
        let ready: run_commands::Ready = Rc::new(move |window, cx| this.update(cx, |ws, cx| ws.keyboard_pane_is_up(window, cx)).unwrap_or(true));
        run_commands::run(entry, ready, window, cx);
    }

    /// Whether the pane that has the keyboard is up: its program has been asked for, and it is not held back for its turn or being brought back (`Terminal::is_up`). A pane that a command has just made (a split,
    /// a new tab) is not, until it has been laid out and told its size; the next command goes to it only when it is. Where no pane has the keyboard (a field of the window has it) there is nothing to wait for.
    fn keyboard_pane_is_up(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.panes.values().find(|pane| pane.holds_keyboard(window, cx)).is_none_or(|pane| pane.terminal.read(cx).is_up())
    }
}
