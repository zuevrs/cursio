//! The programs of a tab that was closed, kept alive for a while instead of being ended (`closed_tab_keep_secs`; the server's side is `server_keep.rs`), and the way back to them.
//!
//! Closing a tab used to end its programs, so `Reopen Closed Tab` made new ones in the same folders. With the keeping on, the window asks the server to keep each pane of the tab
//! (`Request::Keep`) and keeps in the record of the tab (`ClosedTab::kept`) how the tab stood and what its panes were: reopening it attaches the same panes, in the layout the tab was
//! saved with, so a program that ran goes on running and a Thread keeps its engine. Only a whole tab is kept; a pane that is closed by itself ends as it always did.
//!
//! What the window does:
//! - it closes a tab: `keeping` says whether and for how long, `drop_pane_as` asks the server to keep each pane, and the record carries the layout (`tab_ops::close_tab_at`);
//! - another window closed a tab that this window shows the same panes of: the server says each pane is kept (`News::Appeared` with `kept_secs`), and this window records the tab
//!   as well, so that it can be reopened from either window, and lets go of the panes without ending them (`kept_away`);
//! - the server says a pane is not kept any more, because it ended or because a window took it back (`kept_gone`): no record names it as alive;
//! - a window that is opened again keeps the records whose panes the server still keeps and only those (`kept_restored`);
//! - the tab is reopened: the panes that are still there are taken back (`reopen_kept`); when none is, it is brought back as it always was, in new programs.

use super::*;
use crate::config::{ClosedTab, KeptTab};
use std::collections::BTreeMap;

/// What happens to the program of a pane that the window lets go of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Letting {
    /// It is ended with the pane, as a close always did.
    End,
    /// The server keeps it alive for this many seconds, in no window.
    Keep(u32),
    /// Another window closed the tab and the server keeps the program already: this window only lets go of the pane.
    Kept,
}

/// The panes of a tab that is being closed and are to be kept: for how long, and what the record of the tab keeps to bring them back.
pub(super) struct Keeping {
    pub(super) secs: u32,
    pub(super) kept: KeptTab,
}

impl Workspace {
    /// Whether closing the tab at `ix` keeps its programs alive, and what the record of it keeps then. Not when the keeping is off (`closed_tab_keep_secs` is 0), when the server cannot
    /// read the request (a build from before, or a Computer that runs one: it ends the programs, as it always did), when a Thread that said nothing stands in a folder that was made
    /// for it (it goes with the tab, `scratch_threads`), or when a pane of the tab is not a program that runs (the Browser, a program that ended, a link that was lost).
    pub(super) fn keeping(&self, ix: usize, cx: &gpui_kit::App) -> Option<Keeping> {
        let secs = self.keep_secs_of(ix, cx)?;
        Some(Keeping { secs, kept: self.kept_tab(ix, secs, cx)? })
    }

    /// For how long closing the tab at `ix` would keep its programs alive: the question of `keeping` without the record, which is cheap enough to ask each time a tip is drawn. None where
    /// `keeping` says none: the keeping is off, the server cannot keep, a Thread that said nothing would take its scratch folder with it, or a pane of the tab runs no program (the Browser,
    /// one that ended, one whose link was lost).
    pub(super) fn keep_secs_of(&self, ix: usize, cx: &gpui_kit::App) -> Option<u32> {
        let secs = self.config.closed_tab_keep_secs;
        if secs == 0 || !self.session.can_keep() {
            return None;
        }
        let panes = self.float.panes(self.tabs.get(ix)?);
        if panes.is_empty() || panes.iter().any(|id| self.scratch_of_silent_pane(*id, cx).is_some()) {
            return None;
        }
        for id in panes {
            let held = self.panes.get(&id)?;
            if held.browser.is_some() {
                return None;
            }
            let terminal = held.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                return None;
            }
        }
        Some(secs)
    }

    /// The tab at `ix` as a record of kept programs: how it stands, and each of its panes as the window holds it, to hold it again. None when a pane of it runs no program here.
    pub(super) fn kept_tab(&self, ix: usize, secs: u32, cx: &gpui_kit::App) -> Option<KeptTab> {
        let tab = self.tabs.get(ix)?;
        let mut panes = Vec::new();
        for id in self.float.panes(tab) {
            let held = self.panes.get(&id)?;
            if held.browser.is_some() {
                return None;
            }
            let terminal = held.terminal.read(cx);
            if terminal.exited.is_some() || terminal.lost {
                return None;
            }
            let mut info = terminal.held();
            info.pid = panes::pane_shell_pid(&self.hud_key(id));
            info.name = held.own_name.clone();
            panes.push(info);
        }
        if panes.is_empty() {
            return None;
        }
        let names: BTreeMap<u32, String> = self.pane_names_saved().into_iter().filter(|(id, _)| panes.iter().any(|info| info.id == *id)).collect();
        // The words that stand in the field of a Thread with no session are kept under the number of its pane, which the close lets go of: they go with the record.
        let words: BTreeMap<u32, crate::scrollsave::ChatDraft> =
            panes.iter().filter_map(|info| Some((info.id, self.panes.get(&info.id)?.chat.as_ref()?.read(cx).draft_to_carry(cx)?))).collect();
        Some(KeptTab { tab: self.tab_saved(tab, cx), until: tabs::unix_now() + u64::from(secs), panes, names, server: self.session.server_id(), words })
    }

    /// The numbers of the panes that the closed tabs of the list keep alive, in the order of the list.
    pub(super) fn kept_panes(&self) -> Vec<u32> {
        self.closed.iter().filter_map(|closed| closed.kept.as_ref()).flat_map(|kept| kept.panes.iter().map(|held| held.id)).collect()
    }

    /// The programs that the panes kept for the closed tabs of the list were running (anything but a shell at its prompt or an agent), by the number of the pane and what the program is called.
    pub(super) fn kept_programs(&self) -> Vec<(u32, String)> {
        self.closed
            .iter()
            .filter_map(|closed| closed.kept.as_ref())
            .flat_map(|kept| kept.panes.iter())
            .filter(|info| !crate::procinfo::is_shell(&info.process) && !self.is_agent(&info.process))
            .map(|info| (info.id, self.program_name(&info.process)))
            .collect()
    }

    /// A record went into the list of the closed tabs and others fell off its end: the programs of those can never be reopened, so they are ended now and not when their time is over.
    /// `running` is what `kept_programs` said before the record went in; the names of those among them that ended are given back, once each, for the close to say so.
    pub(super) fn end_fallen(&mut self, before: &[u32], running: &[(u32, String)]) -> Vec<String> {
        let after = self.kept_panes();
        let mut stopped = Vec::new();
        for pane in before.iter().filter(|pane| !after.contains(pane)) {
            self.session.request(&Request::Close { pane: *pane });
            stopped.extend(running.iter().filter(|(id, _)| id == pane).map(|(_, name)| name.clone()));
        }
        stopped.sort();
        stopped.dedup();
        stopped
    }

    /// What the window learns of a pane that `Appeared` (`News::Appeared`): a pane that was started from outside gets a tab (`adopt`), but not one that the server keeps for a closed
    /// tab, which no tab shows, nor one that was taken back from the keeping (`kept_secs` of 0): neither is new.
    pub(super) fn appeared(&mut self, info: &PaneInfo, window: &mut Window, cx: &mut Context<Self>) {
        match info.kept_secs {
            Some(0) => self.kept_gone(info.id),
            Some(secs) => self.kept_away(info, secs, window, cx),
            None => self.adopt(info, window, cx),
        }
    }

    /// The server keeps a pane for a closed tab. A window that shows the pane in a tab of its own did not close that tab: it records the tab as the closing window did (the first pane of it
    /// that is told is the tab that was closed, so the record has every pane the tab held here), and lets go of the pane without ending it. A window that does not show it has nothing to do.
    fn kept_away(&mut self, info: &PaneInfo, secs: u32, window: &mut Window, cx: &mut Context<Self>) {
        let id = info.id;
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else {
            return;
        };
        let recorded = self.kept_panes().contains(&id);
        if !recorded && let Some(kept) = self.kept_tab(ix, secs, cx) {
            self.note_closed(ix, Some(kept), cx);
        }
        self.close_unasked(&[id], window, cx, |this, window, cx| this.close_pane_as(id, Letting::Kept, window, cx));
    }

    /// The server does not keep `pane` any more: it ended, or a window took it back. No record names it as a program that is alive, and a record that has none left is a plain record again,
    /// which brings back new programs.
    pub(super) fn kept_gone(&mut self, pane: u32) {
        for closed in &mut self.closed {
            if let Some(kept) = closed.kept.as_mut() {
                kept.panes.retain(|held| held.id != pane);
                if kept.panes.is_empty() {
                    closed.kept = None;
                }
            }
        }
    }

    /// A window that is opened again: its records of kept programs stand where this server still keeps the panes, as the welcome says (`PaneInfo::kept_secs`), and are plain records where
    /// it does not (the server is another one, or the time ran out while no window was there). The time that is left is the server's.
    pub(super) fn kept_restored(&mut self, live: &HashMap<u32, PaneInfo>) {
        let now = tabs::unix_now();
        let server = self.session.server_id();
        for closed in &mut self.closed {
            let Some(kept) = closed.kept.as_mut() else { continue };
            if kept.server != server {
                closed.kept = None;
                continue;
            }
            kept.panes.retain(|held| live.get(&held.id).is_some_and(|there| there.kept_secs.is_some_and(|secs| secs > 0)));
            let left = kept.panes.iter().filter_map(|held| live.get(&held.id)?.kept_secs).max();
            match left {
                Some(left) if !kept.panes.is_empty() => kept.until = now + u64::from(left),
                _ => closed.kept = None,
            }
        }
    }

    /// Takes back the panes that the server keeps for a closed tab, in the tab the record saved: the same programs, attached to this window again, in the layout (the tree, the floats, the
    /// marks, the zoom, the panel) that the tab was closed with. A pane that has ended since, or that another window shows now, is left out and the layout is mended around it. Returns the new
    /// tab and whether every pane of the record is in it; None when no pane could be taken back, and then the caller makes a new tab as it always did.
    pub(super) fn reopen_kept(&mut self, closed: &ClosedTab, window: &mut Window, cx: &mut Context<Self>) -> Option<(u64, bool)> {
        let kept = closed.kept.as_ref().filter(|kept| kept.server == self.session.server_id())?;
        let alive: Vec<u32> = kept.panes.iter().map(|held| held.id).filter(|id| !self.panes.contains_key(id)).collect();
        let mut used = HashSet::new();
        let (tab, _) = crate::config::mend::tab(&kept.tab, &|pane| alive.contains(&pane), &mut used)?;
        let mut marked: Vec<(PaneId, Mark)> = Vec::new();
        let mut brought: Vec<PaneId> = Vec::new();
        let mut resolve = |pane: u32, _cwd: Option<&str>| -> Option<PaneId> {
            let held = kept.panes.iter().find(|held| held.id == pane)?;
            // The server lets go of the keeping before the window attaches: the request goes first on the same line, so its time cannot run out between the two.
            self.session.keep(pane, 0);
            // The words that stood in the field of a Thread with no session are put back under the number of the pane before the Thread comes up to look for them.
            if let Some(draft) = kept.words.get(&pane) {
                crate::chat_ui::ChatView::put_words_back(self.machine.as_deref().unwrap_or(""), pane, draft);
            }
            let made = self.attach_pane(held, window, cx);
            // The quotes of its words that a press found gone while the tab was closed are not marked any more.
            crate::excerpt::clear_lost_in(made);
            // The screen of an agent holds what its Thread had picked, and a Thread that was asked for its picks is asked again (`carry_on::restore_held`), as for a window that is opened again.
            if let Some(saved) = tab.agents.get(&pane).filter(|_| self.machine.is_none())
                && let Some(attached) = self.panes.get(&made)
            {
                attached.terminal.update(cx, |terminal, _| carry_on::restore_held(terminal, saved));
                self.ask_restored_thread(made, saved, window, cx);
            }
            if self.machine.is_none() && tab.agents.get(&pane).is_some_and(|saved| saved.page) {
                self.pending_pages.insert(made);
            }
            // A page that had no Thread of an agent under it is made again over its shell (`bring_back_bare_page`).
            if self.machine.is_none()
                && let Some(saved) = tab.agents.get(&pane).filter(|saved| saved.is_bare_page())
            {
                self.bring_back_bare_page(made, held.cwd.as_deref(), saved.cold, cx);
            }
            if self.machine.is_none() && tab.agents.get(&pane).is_some_and(|saved| saved.is_agentless_thread()) {
                self.bring_back_agentless_thread(made, held.cwd.as_deref(), window, cx);
            }
            if self.machine.is_none()
                && let Some(seam) = tab.agents.get(&pane).and_then(|saved| saved.seam.clone())
                && let Some(restored) = self.panes.get(&made)
            {
                restored.terminal.update(cx, |terminal, _| terminal.pending_seam = Some(seam));
            }
            if let Some(mark) = tab.marks.get(&pane).map(|text| Mark::parse(text)).filter(|mark| !mark.is_empty()) {
                marked.push((made, mark));
            }
            if let Some(name) = kept.names.get(&pane)
                && let Some(attached) = self.panes.get_mut(&made)
            {
                attached.given_name = tabs::clean_name(name);
            }
            brought.push(made);
            Some(made)
        };
        let root = Node::from_state(&tab.root, &mut resolve)?;
        let floating: Vec<(PaneId, &crate::config::FloatState)> =
            tab.floats.iter().take(float::MAX_FLOATS).filter_map(|float| Some((resolve(float.pane, float.cwd.as_deref())?, float))).collect();
        for (id, mark) in marked {
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.mark = mark;
            }
        }
        let mut floats: Vec<float::Float> = floating.iter().map(|(made, saved)| float::from_state(saved, *made, &Some)).collect();
        // The keyboard is never in a pane that is not drawn: the float that has it is drawn.
        for float in floats.iter_mut().filter(|float| float.pane == tab.focused) {
            float.minimized = false;
        }
        let floated = floats.iter().any(|float| float.pane == tab.focused);
        let focused = if root.contains(tab.focused) || floated { tab.focused } else { root.leaves()[0] };
        let zoomed = layout::keep_zoom(tab.zoomed, &root);
        let focused = if floated { focused } else { zoomed.unwrap_or(focused) };
        // The tab stands with the tabs of its project, as a new tab does (`open_tab_with_program`).
        let cwd = kept.panes.iter().find(|held| held.id == focused).and_then(|held| held.cwd.clone()).map(PathBuf::from);
        let project = match (&cwd, &self.machine) {
            (Some(dir), None) => self.find_project(dir, crate::procinfo::home().as_deref()),
            _ => None,
        };
        let at = {
            let others: Vec<Option<&Path>> = self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
            let pinned: Vec<bool> = self.tabs.iter().map(|tab| tab.pinned).collect();
            tabs::place_new(&pinned, &others, project.as_ref().map(|found| found.root.as_path()))
        };
        if let Some(shown) = self.panes.get_mut(&focused) {
            shown.project = project;
        }
        let id = self.next_tab;
        self.next_tab += 1;
        for float in floats {
            self.float.add(id, float);
        }
        self.tabs.insert(
            at,
            Tab { id, root, focused, name: tab.name.as_deref().and_then(tabs::clean_name), kept_with: tab.kept_with.as_ref().map(PathBuf::from), pinned: false, zoomed },
        );
        if let Some(saved) = &tab.panel {
            self.files.memory.restore(id, saved);
        }
        self.active = at;
        self.arrived = Some(id);
        self.scroll_to_tab(self.active);
        self.close_peek(window, cx);
        self.focus_current(window, cx);
        let whole = brought.len() == kept.panes.len();
        Some((id, whole))
    }
}
