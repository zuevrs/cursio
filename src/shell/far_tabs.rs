//! The tabs of the computers that are not in front, told to the list that is (`build131_tab_list_computers_and_eye`, b754). Every computer that is
//! open has a window of its own (`Slot::Ready`) that the shell holds live, so its tabs are known whether or not it is the one in front; the list of
//! the window in front draws the rows of every computer under its heading from what `Machines` holds (`Machines::tabs_of`). This tells it: a window
//! that is not in front says its rows when it changes, and every computer says them once when the front changes hands. Nothing is attached, asked
//! for or started to do it, and with one computer open nothing is told at all (there is no other list to draw).

use super::*;

impl Shell {
    /// The rows of the computer at `only` (every computer when none) are told to the list: a window that is not in front says what its tabs are, and
    /// the one in front says none (its own list is drawn from its own window), as does a computer with no window yet. `Machines` draws the list
    /// again only when what it was told is not what it was told before.
    pub(super) fn publish_far_tabs(&self, only: Option<usize>, cx: &mut Context<Self>) {
        if self.list.len() < 2 {
            return;
        }
        for (ix, machine) in self.list.iter().enumerate() {
            if only.is_some_and(|only| only != ix) {
                continue;
            }
            let rows = match &machine.slot {
                Slot::Ready { workspace, .. } if ix != self.active => workspace.update(cx, |workspace, cx| workspace.far_tabs(cx)),
                _ => Vec::new(),
            };
            self.machines.update(cx, |machines, cx| machines.set_tabs(&machine.name, rows, cx));
        }
    }

    /// A window said that it changed: when it is not the one in front, its rows are told again.
    pub(super) fn far_tabs_changed(&self, source: &Entity<Workspace>, cx: &mut Context<Self>) {
        let at = self.list.iter().position(|machine| matches!(&machine.slot, Slot::Ready { workspace, .. } if workspace == source));
        if let Some(ix) = at
            && ix != self.active
        {
            self.publish_far_tabs(Some(ix), cx);
        }
    }

    /// A row of the computer at `machine` was pressed in the list of tabs: that computer comes to the front, and its window goes to the tab. The tab
    /// is looked for by its number when the press arrives: it may have been closed since the row was drawn, and then the computer is in front and
    /// nothing else happened.
    pub(super) fn open_tab_of(&mut self, machine: usize, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = match self.list.get(machine).map(|machine| &machine.slot) {
            Some(Slot::Ready { workspace, .. }) => Some(workspace.clone()),
            _ => None,
        };
        self.select(machine, window, cx);
        if let Some(workspace) = workspace {
            workspace.update(cx, |workspace, cx| {
                workspace.go_to_tab(tab, window, cx);
            });
        }
    }
}
