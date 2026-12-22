//! The Terminal tab that sets a Computer up (`Set up in a Terminal tab` of the Computers page, `Set up` in the menu of a Computer of the list): the ssh line is typed and
//! left there, and when the command that the person runs ends, the Computer is asked again.
//!
//! The line is for a login that Cursio's own ssh cannot make (it never asks: `BatchMode`), so what is done in the tab is the person's. Nothing looked at the tab afterwards: the
//! row of the Computer went on saying `Needs a login` after the login was made, until the person found `Check`. The window now keeps the pane of the tab with the Computer's
//! name, and the first command that ends in it (`TerminalEvent::CommandEnded`, the shell's own `OSC 133;D`) is told once, as `WorkspaceEvent::SetUpEnded`; the shell hands it to
//! the Computers page of Settings, which asks the Computer as `Check` does and shows what it finds. A shell that says nothing of its commands tells nothing, and the row waits for
//! `Check` as it did; a tab that is closed first is forgotten with its pane (`drop_pane_as`).
//!
//! The line is typed for the host and port that the file gives the Computer's name at that moment, and the end is told only while the file still gives the name to that host and port: a host that
//! was written over while the person signed in is not the one that they signed in to, so nothing is asked of it (the Computers page does not check it, and the files of its window are not tried).

use super::*;

impl Workspace {
    /// A tab in the folder of the one that is open with the ssh `line` that sets the Computer called `computer` up, typed and not run (the Return is the person's, as an install's
    /// is), and followed to the end of its command.
    pub fn open_set_up_tab(&mut self, computer: String, line: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tab_with(line, false, window, cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.follow_set_up(pane, computer);
        }
    }

    /// The pane `pane` is where `computer` is set up: the end of the next command in it is told (`set_up_ended`). The entry that the file has for the name now is kept with it, as the one that
    /// the line in the pane was typed for.
    pub(super) fn follow_set_up(&mut self, pane: PaneId, computer: String) {
        let typed = self.config.machines.iter().find(|spec| spec.name == computer).cloned();
        self.set_up_panes.insert(pane, (computer, typed));
    }

    /// A command ended in `pane`. Where the pane is one that sets a Computer up, the window says so, once: the pane is let go of, and a second command in it asks nothing more. It says so only while the
    /// file still has the name at the host and port that the line was typed for; with another host there, or with no such Computer, the end is not told to anyone. A pane that was followed with no entry
    /// to go by (the file had none for the name) is told as it always was.
    pub(super) fn set_up_ended(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some((computer, typed)) = self.set_up_panes.remove(&pane) else { return };
        let now = self.config.machines.iter().find(|spec| spec.name == computer);
        let same = match (&typed, now) {
            (Some(typed), Some(now)) => crate::forward::same_destination(typed, now),
            (Some(_), None) => false,
            (None, _) => true,
        };
        if same {
            cx.emit(WorkspaceEvent::SetUpEnded(computer));
        }
    }

    /// The pane is gone with its tab: no end of it is waited for.
    pub(super) fn set_up_pane_gone(&mut self, pane: PaneId) {
        self.set_up_panes.remove(&pane);
    }

    /// The line that signs in to `computer` is typed in the pane `pane` of this window, and the end of its command is waited for: what the tests of the shell use, where no terminal is there to end a command.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn follow_sign_in_for_test(&mut self, pane: PaneId, computer: &str) {
        self.follow_set_up(pane, computer.to_string());
    }

    /// The command in the pane `pane` ends, as the pane's terminal says it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn end_sign_in_for_test(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.set_up_ended(pane, cx);
    }
}
