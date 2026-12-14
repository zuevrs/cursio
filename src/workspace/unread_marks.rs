//! Mark as unread on any tab or pane (`⌥⌘U`, the line of the menu of a tab, of a pane's head and of a Browser pane's), and what keeps the mark over a restart.
//!
//! The mark is the pane's attention (`Pane::attention`), which is what an agent's ring is: the dot of its tab, the count of the dock and the place the jump key goes to follow it, and
//! looking at the pane puts it out. What this file adds is for a pane that is no agent's, or an agent that was looked at, and a mark that has to outlive the window: the panes that carry a
//! mark by the person's hand are in `unread_marks.json`, each told by the computer it runs on, the server that numbered it and its number (a server that starts again numbers its panes
//! from the start, and a mark of the old one stands for no pane of the new one). At most `MOST` marks are kept, the oldest taken out first.
//!
//! A pane that is marked while it is in front is not looked at as the others are until it has been left: the next frame would put the mark out, and the mark is for the person to come
//! back to. A window that is restarted with such a pane in front looks at it when it comes up, and the mark goes with that look.

use super::sidebar::TabDo;
use super::*;
use crate::atomic_file;
use serde::{Deserialize, Serialize};

/// The most marks that are kept: a mark past it takes the oldest out.
pub(super) const MOST: usize = 1000;

/// Which pane a mark is on: the computer it runs on (none for this one), the server that numbered it and its number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Key {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    machine: Option<String>,
    server: u64,
    pane: PaneId,
}

impl Key {
    #[cfg(test)]
    pub(super) fn new(machine: Option<&str>, server: u64, pane: PaneId) -> Key {
        Key { machine: machine.map(str::to_string), server, pane }
    }
}

/// The panes that carry a mark, the oldest mark first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Marks {
    #[serde(default)]
    marks: Vec<Key>,
}

impl Marks {
    pub(super) fn has(&self, key: &Key) -> bool {
        self.marks.contains(key)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    #[cfg(test)]
    pub(super) fn keys(&self) -> &[Key] {
        &self.marks
    }

    /// The marks of the panes of one window: the computer it is of and the server it is on.
    fn here<'a>(&'a self, machine: Option<&'a str>, server: u64) -> impl Iterator<Item = &'a Key> {
        self.marks.iter().filter(move |key| key.server == server && key.machine.as_deref() == machine)
    }

    /// The pane is marked. A pane that has a mark has it as the newest again; one past `MOST` takes the oldest out. True when the list is not what it was.
    pub(super) fn put(&mut self, key: Key) -> bool {
        if self.marks.last() == Some(&key) {
            return false;
        }
        self.marks.retain(|have| *have != key);
        self.marks.push(key);
        self.cap();
        true
    }

    /// The mark is taken off. True when there was one.
    pub(super) fn take(&mut self, key: &Key) -> bool {
        let had = self.marks.len();
        self.marks.retain(|have| have != key);
        self.marks.len() != had
    }

    fn cap(&mut self) {
        if self.marks.len() > MOST {
            let past = self.marks.len() - MOST;
            self.marks.drain(..past);
        }
    }

    /// What the file at `path` has: nothing there is no marks, and a file that cannot be read is kept beside as `.bad` before it is written over, and is no marks either.
    pub(super) fn load(path: &Path) -> Marks {
        atomic_file::keep_what_cannot_be_read::<Marks>(path);
        let mut marks: Marks = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
        marks.cap();
        marks
    }

    /// Writes them whole. A mark is put or taken off where the person pressed a line, on the thread of the window, and the write does not wait for the disk: a mark that a power cut took away
    /// is one that was not kept, and the person marks the pane again.
    pub(super) fn save(&self, path: &Path) {
        if let Ok(bytes) = serde_json::to_vec(self) {
            let _ = atomic_file::write_quick(path, &bytes, atomic_file::PRIVATE);
        }
    }
}

/// What a window holds of the marks.
#[derive(Default)]
pub(super) struct State {
    /// Where the marks are kept, unless it is the file in the folder of the data (a test gives its own).
    path: Option<PathBuf>,
    /// What the file held when it was last read or written; none before the first look.
    marks: Option<Marks>,
    /// The pane that was marked while it was in front: it is not looked at until it has been left.
    held: Option<PaneId>,
}

impl State {
    /// The marks kept in the file at `path`.
    #[cfg(test)]
    pub(super) fn at(path: PathBuf) -> State {
        State { path: Some(path), ..State::default() }
    }

    /// The file that keeps the marks. The window of a test has none unless it is given one: the folder of the data is one for every window of the process, and a mark that was kept in it would
    /// come back on the pane of the same number in the window of the next test.
    fn file(&self) -> Option<PathBuf> {
        if self.path.is_some() {
            return self.path.clone();
        }
        #[cfg(test)]
        {
            None
        }
        #[cfg(not(test))]
        {
            Some(crate::config::data_dir().join("unread_marks.json"))
        }
    }

    /// What the file has now, taken as it is on the disk; with no file, what this window kept of its marks.
    fn fresh(&mut self) -> Marks {
        match self.file() {
            Some(file) => Marks::load(&file),
            None => self.marks.take().unwrap_or_default(),
        }
    }

    fn save(&self, marks: &Marks) {
        if let Some(file) = self.file() {
            marks.save(&file);
        }
    }

    /// The marks, read from the file the first time they are asked for.
    pub(super) fn marks(&mut self) -> &Marks {
        let marks = self.marks.take().unwrap_or_else(|| self.fresh());
        self.marks.insert(marks)
    }

    /// The pane is marked, and the file says so. The file is read again first: a window of the same data folder may have written to it since.
    pub(super) fn put(&mut self, key: Key) {
        let mut marks = self.fresh();
        if marks.put(key) {
            self.save(&marks);
        }
        self.marks = Some(marks);
    }

    /// The mark of the pane is taken off, if there is one, and the file says so. The hold on the pane is let go of with it: what rings the pane next is looked at as usual.
    pub(super) fn take(&mut self, key: &Key) {
        if self.held == Some(key.pane) {
            self.held = None;
        }
        if !self.marks().has(key) {
            return;
        }
        let mut marks = self.fresh();
        if marks.take(key) {
            self.save(&marks);
        }
        self.marks = Some(marks);
    }

    /// Whether the window has read a mark on this pane of this computer and server.
    pub(super) fn has_for(&self, machine: Option<&str>, server: u64, pane: PaneId) -> bool {
        self.marks.as_ref().is_some_and(|marks| marks.here(machine, server).any(|key| key.pane == pane))
    }

    /// The pane in front was marked: it is left alone until it is not in front any more.
    pub(super) fn hold(&mut self, pane: PaneId) {
        self.held = Some(pane);
    }

    /// Whether the pane in front is to be looked at: it is not while it is the one that was marked in front. The hold on a pane that is not in front any more is let go.
    pub(super) fn looks_at(&mut self, front: PaneId) -> bool {
        if self.held.is_some_and(|held| held != front) {
            self.held = None;
        }
        self.held.is_none()
    }
}

/// The line of the menu of a tab that marks it as unread, or puts the rings of its panes out while one rings (`line`: `Workspace::tab_unread_line`, none for a tab that has no pane to mark):
/// after the line that mutes the tab, where the lines that say how it is kept end, and before the two that move it.
pub(super) fn with_unread_line(mut lines: Vec<(&'static str, &'static str, TabDo, bool)>, line: Option<(&'static str, &'static str, TabDo)>) -> Vec<(&'static str, &'static str, TabDo, bool)> {
    if let Some((label, key, what)) = line {
        let at = lines.iter().position(|(_, _, what, _)| matches!(what, TabDo::Mute | TabDo::Unmute)).map_or(lines.len(), |at| at + 1);
        lines.insert(at, (label, key, what, true));
    }
    lines
}

impl Workspace {
    /// Which pane a mark on `pane` is on.
    fn unread_key(&self, pane: PaneId) -> Key {
        Key { machine: self.machine.clone(), server: self.session.server_id(), pane }
    }

    /// The pane rings as an unread one, and the file keeps the mark. A pane in front is held (`State::hold`).
    pub(super) fn put_unread(&mut self, pane: PaneId) {
        let Some(entry) = self.panes.get_mut(&pane) else {
            return;
        };
        entry.attention = true;
        if self.tabs.get(self.active).is_some_and(|tab| tab.focused == pane) {
            self.unread.hold(pane);
        }
        let key = self.unread_key(pane);
        self.unread.put(key);
    }

    /// The mark of the pane is let go of: what keeps it over a restart forgets it.
    pub(super) fn forget_unread(&mut self, pane: PaneId) {
        let key = self.unread_key(pane);
        self.unread.take(&key);
    }

    /// A pane that the server was running when the window came up rings again if the person had marked it.
    pub(super) fn restore_unread(&mut self, pane: PaneId) {
        let key = self.unread_key(pane);
        if self.unread.marks().has(&key)
            && let Some(entry) = self.panes.get_mut(&pane)
        {
            entry.attention = true;
        }
    }

    /// Whether the pane rings because the person marked it: a pane that is no agent's and an agent that was looked at have no word of their own to say it with, so the dot is told from this
    /// (`badges_as`).
    pub(super) fn unread_by_hand(&self, pane: PaneId) -> bool {
        self.panes.get(&pane).is_some_and(|entry| entry.attention) && self.unread.has_for(self.machine.as_deref(), self.session.server_id(), pane)
    }

    /// The marks of the panes that do not ring any more are taken off. The looks that put a ring out are many (the pane in front, an answer, the jump to it, Mark as read), and none
    /// of them tells this one: the window reads, once a frame, whether each pane of its own that is marked still rings.
    pub(super) fn follow_unread(&mut self) {
        let (machine, server) = (self.machine.clone(), self.session.server_id());
        let panes = &self.panes;
        let marks = self.unread.marks();
        if marks.is_empty() {
            return;
        }
        let done: Vec<Key> = marks.here(machine.as_deref(), server).filter(|key| panes.get(&key.pane).is_some_and(|pane| !pane.attention)).cloned().collect();
        for key in done {
            self.unread.take(&key);
        }
    }

    /// Mark as unread by the key and the palette: the pane that has the keyboard in the tab in front, where it can be marked (`can_mark_unread`).
    pub(super) fn mark_front_unread(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        if self.can_mark_unread(pane, cx) {
            self.mark_pane_unread(pane, cx);
        } else if let Some(why) = self.why_not_unread(pane, cx) {
            // The palette lists the row only where it can be marked, so this is the key's own press: it says why it did nothing.
            self.say_plain_here(why.at(crate::reasons::Spot::Notice).to_string(), cx);
        }
    }

    /// The key of Mark as unread, which is heard by the window that has a tab.
    pub(super) fn on_mark_as_unread(&mut self, _: &MarkAsUnread, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::MarkAsUnread, window, cx);
    }

    /// The line of the menu of a tab for the marks of its panes: Mark as read while one of them rings, Mark as unread while the pane that has the keyboard in it can be marked, and none for a tab
    /// that has no pane to mark (the page of a new tab).
    pub(super) fn tab_unread_line(&self, ix: usize, cx: &gpui_kit::App) -> Option<(&'static str, &'static str, TabDo)> {
        let tab = self.tabs.get(ix)?;
        let rings = self.float.panes(tab).iter().any(|id| self.panes.get(id).is_some_and(|pane| pane.attention));
        if rings {
            return Some((tr!("Mark as read"), "mark-read", TabDo::MarkRead));
        }
        self.can_mark_unread(tab.focused, cx).then(|| (tr!("Mark as unread"), "mark-unread", TabDo::MarkUnread))
    }

    /// Mark as unread on a tab: the pane that has the keyboard in it is marked, and the dot of the tab is that pane's.
    pub(super) fn mark_tab_unread(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(pane) = self.tabs.get(ix).map(|tab| tab.focused) {
            self.mark_pane_unread(pane, cx);
        }
    }

    /// Mark as read on a tab: every pane of it that rings is put out, so that the dot of the tab goes.
    pub(super) fn mark_tab_read(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else {
            return;
        };
        let ringing: Vec<PaneId> = self.float.panes(tab).into_iter().filter(|id| self.panes.get(id).is_some_and(|pane| pane.attention)).collect();
        for pane in ringing {
            self.mark_pane_read(pane, cx);
        }
    }
}
