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

    /// The folders of the projects that the tabs of this window are grouped under, each once, in the order of the tabs.
    fn tab_roots(&self) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();
        for ix in 0..self.tabs.len() {
            if let Some(root) = self.tab_root_at(ix)
                && !roots.contains(&root)
            {
                roots.push(root);
            }
        }
        roots
    }

    /// What tells the project at `root` from another project that is called alike (`projects::tell_apart`): the folder above it, first, and then the folder that tells each of
    /// those twins. The twins are the projects of this window's tabs and `others`, the projects of the windows that go with this one (`banner_holder`): the line of each is made
    /// from the same list, so that no two of them are cut to read alike (`address::place_of`). Empty when its name is its own. While the window hides what is private every
    /// email address in them is a mask before anything is cut, as it is in the name of a tab (`tab_label`), so that no cut leaves half of an address.
    fn apart_from_twins(&self, root: &Path, others: &[PathBuf]) -> Vec<String> {
        let mut roots = vec![root.to_path_buf()];
        for other in self.tab_roots().into_iter().chain(others.iter().cloned()) {
            if !roots.contains(&other) {
                roots.push(other);
            }
        }
        let labels: Vec<String> = roots.iter().map(|root| self.config.project_label(root)).collect();
        let named: Vec<projects::Named<'_>> = roots.iter().zip(&labels).map(|(root, label)| projects::Named { label, root, computer: None }).collect();
        let told = projects::tell_apart(&named, self.home_here().as_deref());
        let Some(own) = told.first().cloned().flatten() else { return Vec::new() };
        let mut folders = vec![own];
        folders.extend(told.iter().zip(&labels).skip(1).filter(|(_, label)| **label == labels[0]).filter_map(|(folder, _)| folder.clone()));
        if self.config.hide_private {
            for folder in &mut folders {
                *folder = crate::privacy::hide_emails(folder).into_owned();
            }
        }
        folders
    }

    /// The first line of a banner about the pane: its project and its tab, in the words the window's own title uses, with the computer between them for a
    /// pane that is on another one, and the folder above the project where another project of this window is called as it is (`address::lead`).
    pub(crate) fn banner_lead(&self, id: PaneId, cx: &gpui_kit::App) -> String {
        self.banner_lead_among(id, &[], cx)
    }

    /// `banner_lead` where the projects of the windows that go with this one (`others`) count as twins too: the first line of a banner is the same wherever the Thread is shown.
    fn banner_lead_among(&self, id: PaneId, others: &[PathBuf], cx: &gpui_kit::App) -> String {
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
            None => self.panes.get(&id).and_then(|pane| self.folder_word_of(pane.terminal.read(cx))),
        };
        let folders = root.as_deref().map(|root| self.apart_from_twins(root, others)).unwrap_or_default();
        let place = address::place_of(self.machine.as_deref(), &folders);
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
        let id = self.banner_caller(id, cx)?;
        let pane = self.panes.get(&id)?;
        let project = self.banner_project(id, self.tab_ix_of(id));
        let thread = pane.terminal.read(cx).session().map(str::to_string);
        (project.is_some() || thread.is_some()).then_some(Anchor { project, thread, recipient: self.banner_recipient(id, cx) })
    }

    /// What a banner about the pane begins with and keeps, for a caller outside the window (the queue of asks): its first line, told apart from twins among the tabs of this window
    /// and the projects `others` of the windows that go with it, and what it held. None where this window does not hold the pane.
    pub(crate) fn banner_place(&self, id: PaneId, others: &[PathBuf], cx: &gpui_kit::App) -> Option<(String, Option<Anchor>)> {
        self.panes.contains_key(&id).then(|| (self.banner_lead_among(id, others, cx), self.banner_anchor(id, cx)))
    }

    /// The window that holds the pane `id`, this one or the window of an agent that was taken out of it (`windows`, which `agent_window_workspaces` gave), with the folders of the projects
    /// that the tabs of the other windows hold, once each: what a project of the pane's window is told apart from where another is called as it is. None where no window holds the pane.
    fn banner_holder<'a>(&'a self, id: PaneId, windows: &'a [Entity<Workspace>], cx: &'a gpui_kit::App) -> Option<(&'a Workspace, Vec<PathBuf>)> {
        let holder = if self.panes.contains_key(&id) { self } else { windows.iter().map(|window| window.read(cx)).find(|window| window.panes.contains_key(&id))? };
        let mut others: Vec<PathBuf> = Vec::new();
        for workspace in std::iter::once(self).chain(windows.iter().map(|window| window.read(cx))) {
            if std::ptr::eq(workspace, holder) {
                continue;
            }
            for root in workspace.tab_roots() {
                if !others.contains(&root) {
                    others.push(root);
                }
            }
        }
        Some((holder, others))
    }

    /// `banner_place` for a pane that this window holds or that one of the windows of its agents does: an agent that works in a window of its own begins its ask as one in a tab
    /// does, with the project and the tab that its window says, and with the folder above its project where a project of another of these windows is called as it is. Only a caller
    /// outside every window asks this (the queue of asks), which is no part of an update of any of them.
    pub(crate) fn banner_place_anywhere(&self, id: PaneId, cx: &gpui_kit::App) -> Option<(String, Option<Anchor>)> {
        let windows = self.agent_window_workspaces();
        let (holder, others) = self.banner_holder(id, &windows, cx)?;
        holder.banner_place(id, &others, cx)
    }

    /// The first line of a banner about the pane `id`, which this window or a window of one of its agents holds, made again so that a project that is called alike in another of these
    /// windows is told apart from this one: `told` is the line that the pane's window gave the banner when it knew its own tabs only. None where `told` is not that line any more, and
    /// where there is nothing more to tell. Only a caller outside every window asks this (the shell, once the news of a window is its own to hear).
    pub(crate) fn told_apart_anywhere(&self, id: PaneId, told: &str, cx: &gpui_kit::App) -> Option<String> {
        let windows = self.agent_window_workspaces();
        let (holder, others) = self.banner_holder(id, &windows, cx)?;
        if others.is_empty() || holder.banner_lead(id, cx) != told {
            return None;
        }
        let among = holder.banner_lead_among(id, &others, cx);
        (among != told).then_some(among)
    }

    /// What the window holds of each of its panes, and what the windows of its agents hold of theirs (a Thread that was taken out into a window of its own is still the Thread of the
    /// banner), to find a banner's target among. A pane holds the sessions that its Thread went on from as well: a Thread whose agent was switched is in a pane of a new number, and a
    /// banner that was told before the switch names the session of the agent before.
    fn banner_seats(&self, cx: &gpui_kit::App) -> Vec<Seat> {
        let seats_of = |workspace: &Workspace| -> Vec<Seat> {
            workspace
                .panes
                .iter()
                .map(|(&pane, held)| {
                    let terminal = held.terminal.read(cx);
                    Seat {
                        pane,
                        project: workspace.banner_project(pane, workspace.tab_ix_of(pane)),
                        thread: terminal.session().map(str::to_string),
                        carried: terminal.carried_sessions().to_vec(),
                    }
                })
                .collect()
        };
        let mut seats = seats_of(self);
        for window in self.agent_window_workspaces() {
            seats.extend(seats_of(window.read(cx)));
        }
        seats
    }

    /// A pane number alone is enough only when the banner kept no address. A pane in a separate window may now hold a different Thread too.
    fn banner_arrival(&self, told: PaneId, anchor: Option<&Anchor>, cx: &gpui_kit::App) -> Arrival {
        if anchor.is_none() {
            return Arrival::Pane(told);
        }
        if let Some(address) = anchor && let Some(expected) = &address.recipient {
            let windows = self.agent_window_workspaces();
            let matches = |seat: &Seat| {
                let Some((holder, _)) = self.banner_holder(seat.pane, &windows, cx) else { return false };
                if holder.is_a_task_thread(seat.pane) { return false }
                let current = holder.banner_recipient(seat.pane, cx);
                expected.accepts(address.thread.as_deref(), current.as_ref().zip(seat.thread.as_deref()))
            };
            return self.banner_seats(cx).iter().filter(|seat| matches(seat))
                .min_by_key(|seat| (seat.pane != told, seat.pane))
                .map_or(Arrival::Gone, |seat| Arrival::Pane(seat.pane));
        }
        let seats = self.banner_seats(cx);
        if self.machine.is_none() { address::arrive_local(told, anchor, &seats) } else { address::arrive(told, anchor, &seats) }
    }

    /// The pane in front of the first tab of this window that is grouped under the project at `root`.
    fn front_of_project(&self, root: &Path) -> Option<PaneId> {
        (0..self.tabs.len()).find(|ix| self.tab_root_at(*ix).as_deref() == Some(root)).map(|ix| self.tabs[ix].focused)
    }

    /// The pane in front of the tab, in a window of an agent that was taken out of this one, that is grouped under the project at `root`.
    fn project_front_in_agent_windows(&self, root: &Path, cx: &gpui_kit::App) -> Option<PaneId> {
        self.agent_window_workspaces().into_iter().find_map(|window| window.read(cx).front_of_project(root))
    }

    /// Whether a press on a banner that was told for the pane `told` comes to a window of an agent that was taken out of this one, and not to this window: `reveal_banner` brings that
    /// window to the front, so what asked is not to bring this one forward over it (`Shell::reveal_pane_as`).
    pub(crate) fn banner_arrives_in_a_window(&self, told: PaneId, anchor: Option<&Anchor>, cx: &gpui_kit::App) -> bool {
        match self.banner_arrival(told, anchor, cx) {
            Arrival::Pane(id) => self.is_out_in_a_window(id, cx),
            Arrival::Project(root) => self.front_of_project(&root).is_none() && self.project_front_in_agent_windows(&root, cx).is_some(),
            Arrival::Gone => false,
        }
    }

    /// `reveal_or_say` for a press on a banner that was told for the pane `told` and kept what it was about: the pane that holds that Thread comes in front wherever
    /// it is now; failing that the project's own tab does (in this window, or in the window of an agent that was taken out of it), with the quiet line that the tab was closed in the window
    /// that came forward; and where nothing of it is left only the line is said. A banner that kept nothing goes to the pane it names, as it always did. Whether a pane was brought in front.
    pub(crate) fn reveal_banner(&mut self, told: PaneId, anchor: Option<&Anchor>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.banner_arrival(told, anchor, cx) {
            Arrival::Pane(id) => {
                let route = anchor.and_then(|place| place.recipient.as_ref()).and_then(|recipient| recipient.task.as_ref());
                let Some(route) = route else { return self.reveal_or_say(id, window, cx) };
                let Some((_, task)) = self.routed_task(route, cx).filter(|(pane, _)| *pane == id) else {
                    self.say_here(tr!("The original Thread is not open").to_string(), true, cx);
                    return false;
                };
                if !self.reveal_or_say(id, window, cx) { return false }
                route.acknowledge();
                self.reveal_task_report(id, task, cx);
                true
            }
            Arrival::Project(root) => {
                let closed = tr!(crate::update_check::follow::CLOSED).to_string();
                if let Some(pane) = self.front_of_project(&root) {
                    self.reveal(pane, window, cx);
                    self.say_plain_here(closed, cx);
                } else if let Some(pane) = self.project_front_in_agent_windows(&root, cx) {
                    self.raise_agent_window_saying(pane, Some(closed), cx);
                } else {
                    self.say_plain_here(closed, cx);
                }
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
