//! The window's side of a key that runs several commands (b3659; `keymap/run_commands.rs` is what the file says and the run itself). A key of `[[key_commands]]` reaches
//! the window as the action `RunKeyCommands`, with the entry's place in the list that the keymap was made from, and the commands go out one after another
//! to what has the keyboard when each one's turn comes.

use super::*;
use crate::keymap::{live, run_commands};

impl Workspace {
    /// A key of an entry was pressed: its commands run in the order of the file. A key whose entry the file no longer has (the keymap is made again when
    /// the file changes, so this is a press in that moment) runs nothing.
    pub(super) fn run_key_commands(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let entries = live::key_commands();
        let Some(entry) = entries.get(at) else { return };
        run_commands::run(entry, window, cx);
    }
}
