//! `Change keybinding...` (build104, t2): a list of the commands whose keys the Keyboard page can change, and what a pick does. The page already
//! had the way in that this needs (`SettingsView::keys_record`: a press on the `+` of a row, or on one of its keys, begins recording a key for
//! that command), so nothing is built there but the door: a pick asks the shell to open Settings, and the page is shown with the command's row
//! recording (`SettingsView::show_key_recording`).
use super::*;
use crate::palette::{Command, Entry, Palette};
use std::collections::HashSet;

impl Workspace {
    /// The commands the list holds: those of the palette that have a row on the Keyboard page whose keys can be changed (every command the palette lists on this
    /// system does: `keymap/commands.rs`), in the palette's order. Commands that share one row (`Pin tab` and `Unpin tab` are one) are listed once, for the first of them.
    pub(super) fn rebindable_commands() -> Vec<Command> {
        let mut rows = HashSet::new();
        Command::ALL
            .iter()
            .copied()
            .filter(|command| command.has_rebindable_key() && rows.insert(command.bind_id()))
            .collect()
    }

    /// The list of those commands, to pick the one to record a key for.
    pub(super) fn open_keybinding_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = Self::rebindable_commands().into_iter().map(Entry::rebind).collect();
        let nothing = tr!("No command has keys that can be changed here.").to_string();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::rebinding(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// A command was picked in that list: the shell is asked to show its row of the Keyboard page, recording. A command that has no row that
    /// can be changed asks for nothing (the list never holds one).
    pub(super) fn rebind_picked(&mut self, command: Command, cx: &mut Context<Self>) {
        if let Some(id) = command.bind_id().filter(|_| command.has_rebindable_key()) {
            cx.emit(WorkspaceEvent::ChangeKeybinding(id));
        }
    }
}
