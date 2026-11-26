//! A key set on a command in the palette (`Palette::record_key`, b2510): the file is told to keep it, as the Keyboard page tells it, and the line at the foot of the window says what was
//! done with a button that puts the keys back as they were.

use super::*;
use crate::keymap::remap::Lines;

impl Workspace {
    /// The palette set a key on a command: the list goes (its scrim would cover the line that says so, and Undo could not be pressed under it), the key is written, and the line at the foot
    /// says so (`Remapped New tab to ⌘T`) with Undo.
    pub(super) fn key_remapped(&mut self, now: Lines, before: Lines, words: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
        cx.emit(WorkspaceEvent::Setting(Pick::Keys(now)));
        self.notice_offering(words, notice::Action::UndoKeys { before }, cx);
    }

    /// The Undo of that line: the commands have the keys that the file had for them before. It says nothing more: the keys coming back is the answer.
    pub(super) fn undo_key_remap(&mut self, before: Lines, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Setting(Pick::Keys(before)));
    }
}
