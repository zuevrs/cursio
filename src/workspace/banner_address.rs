//! Where a banner about a pane says the pane is, and where a press on it comes to (`notify::address`).
//!
//! The window knows the facts that the words are made from: which tab holds the pane, which project the tab is grouped under (the sidebar's and the window
//! title's), what the tab is called (masked where the window hides what is private), who the agent is, and which Thread the pane holds. The pure half, which
//! puts them in order and finds a target again, is `notify::address`; this half only reads them.

use super::*;
use crate::notify::address::{self, Anchor, Arrival, Lead, Seat};

impl Workspace {
    /// The tab that holds the pane; none for a pane that is parked.
    fn tab_ix_of(&self, id: PaneId) -> Option<usize> {
        self.tabs.iter().position(|tab| self.float.holds(tab, id))
    }

    /// The folder of the project that a banner about the pane is about: the one its tab is grouped under, where the sidebar and the window's title put it, or the
    /// pane's own for a pane that no tab holds.
    fn banner_project(&self, id: PaneId, tab: Option<usize>) -> Option<PathBuf> {
        tab.and_then(|ix| self.tab_root_at(ix)).or_else(|| self.panes.get(&id)?.project.as_ref().map(|found| found.root.clone()))
    }

    /// What tells the project at `root` from another project of this window that is called alike (`projects::tell_apart`): the folder above it. None when its
    /// name is its own.
    fn apart_from_twins(&self, root: &Path) -> Option<String> {
        let mut roots = vec![root.to_path_buf()];
        for ix in 0..self.tabs.len() {
            if let Some(other) = self.tab_root_at(ix)
                && !roots.contains(&other)
            {
                roots.push(other);
            }
        }
        let labels: Vec<String> = roots.iter().map(|root| self.config.project_label(root)).collect();
        let named: Vec<projects::Named<'_>> = roots.iter().zip(&labels).map(|(root, label)| projects::Named { label, root, computer: None }).collect();
        projects::tell_apart(&named, self.home_here().as_deref()).into_iter().next().flatten()
    }

    /// The first line of a banner about the pane: its project and its tab, in the words the window's own title uses, with the computer between them for a
    /// pane that is on another one, and the folder above the project where another project of this window is called as it is (`address::lead`).
    pub(crate) fn banner_lead(&self, id: PaneId, cx: &gpui_kit::App) -> String {
        let tab_ix = self.tab_ix_of(id);
        let root = self.banner_project(id, tab_ix);
        // A pane in a tab is called as its tab is, in the window's own words; one that no tab holds, as it is told of elsewhere.
        let tab = match tab_ix {
            Some(ix) => self.tab_label(ix, cx).0,
            None => self.pane_name(id, cx),
        };
        // A pane that is in no project is where its folder is, so that its banner still begins with a place.
        let project = match &root {
            Some(root) => Some(self.config.project_label(root)),
            None => self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).folder()),
        };
        let apart = root.as_deref().and_then(|root| self.apart_from_twins(root));
        let place = address::place_of(self.machine.as_deref(), apart.as_deref());
        address::lead(Lead { project: project.as_deref(), place: place.as_deref(), tab: Some(&tab) })
    }

    /// Who speaks for the pane: the agent of its Thread, or the agent that runs in it. None for a shell and for any other program, whose banner has no one to name.
    pub(crate) fn banner_agent(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        if pane.browser.is_some() {
            return None;
        }
        let terminal = pane.terminal.read(cx);
        if let Some(who) = terminal.chat().and_then(|chat| crate::tabs::non_empty(Some(chat.who.as_str()))) {
            return Some(who.to_string());
        }
        terminal.process.as_deref().filter(|process| !is_shell(process) && self.is_agent(process)).map(|process| self.program_name(process))
    }

    /// What a banner about the pane keeps for its press: the project of its tab and the Thread it holds. None for a pane this window does not hold.
    pub(crate) fn banner_anchor(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Anchor> {
        let pane = self.panes.get(&id)?;
        let project = self.banner_project(id, self.tab_ix_of(id));
        let thread = pane.terminal.read(cx).session().map(str::to_string);
        (project.is_some() || thread.is_some()).then_some(Anchor { project, thread })
    }

    /// What a banner about the pane begins with and keeps, for a caller outside the window (the queue of asks): its first line and what it held. None where this window
    /// does not hold the pane.
    pub(crate) fn banner_place(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, Option<Anchor>)> {
        self.panes.contains_key(&id).then(|| (self.banner_lead(id, cx), self.banner_anchor(id, cx)))
    }

    /// `banner_place` for a pane that this window holds or that one of the windows of its agents does: an agent that works in a window of its own begins its ask as one in a tab
    /// does, with the project and the tab that its window says. Only a caller outside every window asks this (the queue of asks), which is no part of an update of any of them.
    pub(crate) fn banner_place_anywhere(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, Option<Anchor>)> {
        self.banner_place(id, cx).or_else(|| self.agent_window_workspaces().iter().find_map(|window| window.read(cx).banner_place(id, cx)))
    }

    /// What the window holds of each of its panes, and what the windows of its agents hold of theirs (a Thread that was taken out into a window of its own is still the Thread of the
    /// banner), to find a banner's target among.
    fn banner_seats(&self, cx: &gpui_kit::App) -> Vec<Seat> {
        let seats_of = |workspace: &Workspace| -> Vec<Seat> {
            workspace
                .panes
                .iter()
                .map(|(&pane, held)| Seat {
                    pane,
                    project: workspace.banner_project(pane, workspace.tab_ix_of(pane)),
                    thread: held.terminal.read(cx).session().map(str::to_string),
                })
                .collect()
        };
        let mut seats = seats_of(self);
        for window in self.agent_window_workspaces() {
            seats.extend(seats_of(window.read(cx)));
        }
        seats
    }

    /// `reveal_or_say` for a press on a banner that was told for the pane `told` and kept what it was about: the pane that holds that Thread comes in front wherever
    /// it is now; failing that the project's own tab does, with the quiet line that the tab was closed; and where nothing of it is left only the line is said. A banner
    /// that kept nothing goes to the pane it names, as it always did, and so does a pane that is in a window of its own. Whether a pane was brought in front.
    pub(crate) fn reveal_banner(&mut self, told: PaneId, anchor: Option<&Anchor>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if anchor.is_none() || self.is_out_in_a_window(told, cx) {
            return self.reveal_or_say(told, window, cx);
        }
        match address::arrive(told, anchor, &self.banner_seats(cx)) {
            Arrival::Pane(id) => self.reveal_or_say(id, window, cx),
            Arrival::Project(root) => {
                let front = (0..self.tabs.len()).find(|ix| self.tab_root_at(*ix).as_deref() == Some(root.as_path())).map(|ix| self.tabs[ix].focused);
                if let Some(pane) = front {
                    self.reveal(pane, window, cx);
                }
                self.say_plain_here(tr!(crate::update_check::follow::CLOSED).to_string(), cx);
                false
            }
            Arrival::Gone => {
                if told != 0 && !elsewhere::is_elsewhere(told) {
                    self.say_plain_here(tr!(crate::update_check::follow::CLOSED).to_string(), cx);
                }
                false
            }
        }
    }
}
