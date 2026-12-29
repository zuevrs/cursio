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
//!
//! A tab that was opened beside ONE forward that was refused a login (the sign-in of the Browser's page that did not load, and of the forward's row on the Computers page) keeps that forward with its pane,
//! and the end of its command asks that forward to try now and nothing else (`forward::retry_after_sign_in`): it is told to no page, nobody's files and no other forward, and a forward that is not what
//! the sign-in was for when the command ends (closed, made again for another port, up already, or gone to another host) is not asked.

use super::*;

impl Workspace {
    /// A tab in the folder of the one that is open with the ssh `line` that sets the Computer called `computer` up, typed and not run (the Return is the person's, as an install's
    /// is), and followed to the end of its command.
    pub fn open_set_up_tab(&mut self, computer: String, line: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_set_up_tab_for(computer, line, None, window, cx);
    }

    /// `open_set_up_tab`, begun beside one forward of the Computer that was refused a login (`forward` is its port here and its port there): the end of the command asks that forward to try now, and the
    /// Computer, its files and its other forwards are told nothing. With none it is the Computer's own sign-in, which tells the end to the window as it always did.
    pub fn open_set_up_tab_for(&mut self, computer: String, line: String, forward: Option<(u16, u16)>, window: &mut Window, cx: &mut Context<Self>) {
        // The tab of this very sign-in is still there, its line typed and its command not over: it comes to the front and nothing is typed again. The Files, the Browser's page and the Computers
        // page each offer the sign-in, so a second press would otherwise leave a second ssh line waiting beside the first, and each of the two tabs would tell its own end.
        if let Some(ix) = self.set_up_pane_waiting(&computer, forward).and_then(|pane| self.tab_of_pane(pane)) {
            self.select_tab_at(ix, window, cx);
            return;
        }
        self.open_tab_with(line, false, window, cx);
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.follow_set_up_for(pane, computer, forward);
        }
    }

    /// The pane of a tab that already waits for this sign-in: one that was opened for `computer` (beside the same forward, or beside none), has no command that ended yet (its end is waited for
    /// still, `set_up_panes`), is in a tab of this window, and holds the line that was typed for the host and port that the file gives the name now. A line typed for another host is not this
    /// sign-in's, and the file that has no such Computer has nothing to sign in to.
    pub(super) fn set_up_pane_waiting(&self, computer: &str, forward: Option<(u16, u16)>) -> Option<PaneId> {
        let now = self.config.machines.iter().find(|spec| spec.name == computer)?;
        self.set_up_panes
            .iter()
            .filter(|(pane, (name, typed, beside))| {
                name == computer
                    && *beside == forward
                    && typed.as_ref().is_some_and(|typed| crate::forward::same_destination(typed, now))
                    && self.tab_of_pane(**pane).is_some()
            })
            .map(|(pane, _)| *pane)
            .min()
    }

    /// The pane `pane` is where `computer` is set up: the end of the next command in it is told (`set_up_ended`). The entry that the file has for the name now is kept with it, as the one that
    /// the line in the pane was typed for.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn follow_set_up(&mut self, pane: PaneId, computer: String) {
        self.follow_set_up_for(pane, computer, None);
    }

    /// `follow_set_up` for a pane that was opened beside one forward: the forward is kept with the pane, by its port here and its port there.
    pub(super) fn follow_set_up_for(&mut self, pane: PaneId, computer: String, forward: Option<(u16, u16)>) {
        let typed = self.config.machines.iter().find(|spec| spec.name == computer).cloned();
        self.set_up_panes.insert(pane, (computer, typed, forward));
    }

    /// A command ended in `pane`. Where the pane is one that sets a Computer up, the window says so, once: the pane is let go of, and a second command in it asks nothing more. It says so only while the
    /// file still has the name at the host and port that the line was typed for; with another host there, or with no such Computer, the end is not told to anyone. A pane that was followed with no entry
    /// to go by (the file had none for the name) is told as it always was. A pane that was opened beside one forward asks that forward to try now (`forward::retry_after_sign_in`, which asks it only if
    /// it is still what the sign-in was for) and tells the end to nobody.
    pub(super) fn set_up_ended(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let Some((computer, typed, forward)) = self.set_up_panes.remove(&pane) else { return };
        let now = self.config.machines.iter().find(|spec| spec.name == computer);
        let same = match (&typed, now) {
            (Some(typed), Some(now)) => crate::forward::same_destination(typed, now),
            (Some(_), None) => false,
            (None, _) => true,
        };
        if !same {
            return;
        }
        match (forward, now) {
            (Some((local, remote)), Some(now)) => {
                crate::forward::retry_after_sign_in(now, local, remote);
            }
            (Some(_), None) => {}
            (None, _) => cx.emit(WorkspaceEvent::SetUpEnded(computer)),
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

    /// The same, begun beside the forward of `computer` that listens on `local` here and goes to `remote` there.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn follow_forward_sign_in_for_test(&mut self, pane: PaneId, computer: &str, local: u16, remote: u16) {
        self.follow_set_up_for(pane, computer.to_string(), Some((local, remote)));
    }

    /// The command in the pane `pane` ends, as the pane's terminal says it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn end_sign_in_for_test(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.set_up_ended(pane, cx);
    }
}
