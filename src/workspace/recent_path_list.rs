//! `Insert recent path...` (`build186`, l2): the folders and files that the last commands of this Mac's panes were about, as a list to filter by what is
//! typed, and the one that is picked typed into the pane that has the keyboard. What is listed, in which order and how a path is quoted is
//! `recent_paths.rs`; this is the window's side: where the panes are now, which commands have run, and where the words go.

use super::*;
use crate::recent_paths::{self, Sources as Looked};

/// What the list says when it has nothing in it.
pub(super) const NOTHING: &str = "No recent paths yet. The folders your panes are in, and the paths of the commands you ran in them, are listed here.";

/// What a window of another computer says: the commands and the folders that are remembered are this Mac's.
pub(super) const NOT_HERE: &str = "The recent paths are this Mac's: a window of another computer lists none.";

impl Workspace {
    /// The list of recent paths in a palette of its own, as the other lists are opened (one that is open is put away first).
    pub(super) fn open_recent_paths(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let (entries, nothing) = self.recent_path_entries(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::recent_paths(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The rows of the list, newest first, and the sentence for an empty one. The folders of the panes of the tab in front come first, the pane
    /// that has the keyboard before the rest, then the paths of the commands that ran (`recent_paths::recent`). A window of another computer has
    /// none: what the record holds is this Mac's.
    pub(super) fn recent_path_entries(&self, cx: &gpui_kit::App) -> (Vec<Entry>, String) {
        if self.machine.is_some() {
            return (Vec::new(), NOT_HERE.to_string());
        }
        let panes = self.pane_folders(cx);
        let runs = self.history.own().runs();
        let home = crate::procinfo::home();
        let there = |path: &Path| path.exists();
        let found = recent_paths::recent(&Looked { panes: &panes, runs: runs.as_slice(), home: home.as_deref() }, &there);
        let entries = found
            .iter()
            .map(|path| Entry::recent_path(path, &recent_paths::shown_folder(path, home.as_deref()), path.is_dir()))
            .collect();
        (entries, NOTHING.to_string())
    }

    /// The folders that the panes of the tab in front are in now, as the shells said (`OSC 7`): the pane with the keyboard first, then the others in
    /// the order of the tab. A pane that has said none is left out.
    pub(super) fn pane_folders(&self, cx: &gpui_kit::App) -> Vec<PathBuf> {
        let Some(tab) = self.tabs.get(self.active) else {
            return Vec::new();
        };
        let mut ids = self.float.panes(tab);
        ids.sort_by_key(|id| *id != tab.focused);
        ids.iter()
            .filter_map(|id| self.panes.get(id))
            .filter_map(|pane| pane.terminal.read(cx).cwd.clone())
            .collect()
    }

    /// A path of the list was picked: it is typed into the pane that has the keyboard, whole and quoted for the shell, or as `@path` where an agent has
    /// the keyboard (a Thread's field takes it as the text of its composer), and the keyboard goes back to the pane. Nothing is sent: a line is only
    /// begun, and the person ends it.
    pub(super) fn insert_recent_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let text = recent_paths::typed(path, self.focused_runs_agent(cx));
        if self.paste_into_focused_or_chat(&text, window, cx) {
            self.focus_current(window, cx);
        }
    }
}
