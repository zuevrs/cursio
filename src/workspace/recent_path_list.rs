//! `Insert recent path...` (`build186`, l2): the folders and files that the last commands of this Mac's panes were about, as a list to filter by what is
//! typed, and the one that is picked typed into the pane that has the keyboard. What is listed, in which order and how a path is quoted is
//! `recent_paths.rs`; this is the window's side: where the panes are now, which commands have run, and where the words go.
//!
//! The list is also a place to browse (`palette/path_page.rs`, `recent_paths/browse.rs`): a path typed in its field is looked into, and the paths that were put into a pane through the list
//! come first with a clock (`recent_paths/chosen.rs`), which Command-Delete takes out of those.
//!
//! `Go to recent folder...` is the same list kept to the folders, and the one that is picked is gone to: the pane's shell is told to `cd` there
//! (`recent_paths::cd_input`), where `Insert recent path...` only types a path and sends nothing.

use super::*;
use crate::recent_paths::seen::Seen;
use crate::recent_paths::{self, Sources as Looked};

/// What the list says when it has nothing in it.
pub(super) const NOTHING: &str = tr_const!("No recent paths yet");

/// What a window of another computer says: the commands and the folders that are remembered are this Mac's.
pub(super) fn paths_not_here() -> String {
    tr_f!("The recent paths are {}'s: a window of another computer lists none.", crate::this_computer::in_a_sentence())
}

/// What the list of folders says when it has nothing in it.
pub(super) const NO_FOLDERS: &str =
    tr_const!("No recent folders yet");

/// What the list of folders of `Go to folder in new tab...` says when it has nothing in it: a path is what it is for, so the sentence says how one begins.
pub(super) const NO_FOLDERS_BY_PATH: &str = tr_const!("No recent folders yet. Type a path that begins with / or ~ to go to a folder.");

/// What a window of another computer says to the list of folders: the commands and the folders that are remembered are this Mac's.
pub(super) fn folders_not_here() -> String {
    tr_f!("The recent folders are {}'s: a window of another computer lists none.", crate::this_computer::in_a_sentence())
}

/// What the pane says when the folder was picked and a program has the keyboard of the pane by then: no line was typed.
const NOT_AT_A_PROMPT: &str = tr_const!("A program is in front here: nothing was typed");

/// Whether a shell waits for a command in `terminal`: its session is not over, nothing is in front but a shell, and no program has the whole screen. A line typed into anything else is read
/// by a program that did not ask for it (an editor, an agent's own screen, a password prompt).
fn shell_waits(terminal: &Terminal) -> bool {
    terminal.exited.is_none() && terminal.process.as_deref().is_none_or(is_shell) && !terminal.mode().contains(alacritty_terminal::term::TermMode::ALT_SCREEN)
}

impl Workspace {
    /// The list of recent paths in a palette of its own, as the other lists are opened (one that is open is put away first).
    pub(super) fn open_recent_paths(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let (entries, nothing) = self.recent_path_entries(cx);
        let theme = self.theme;
        // A window of this Mac browses: a path typed in the field is looked into on its disk. A window of another computer lists none of this Mac's paths, and has nothing to browse.
        let browse = self.machine.is_none().then(|| (crate::procinfo::home(), self.used_paths()));
        let palette = cx.new(|cx| {
            let palette = Palette::recent_paths(entries, nothing, theme, window, cx);
            match browse {
                Some((home, used)) => palette.browsing(home, used),
                None => palette,
            }
        });
        self.show_palette(palette, window, cx);
    }

    /// The paths that were put into a pane through the list before, newest first, that are still there. None where `terminal.recent_paths` is off (it is the switch of keeping a record of paths) and in
    /// a window of another computer.
    pub(super) fn used_paths(&self) -> Vec<PathBuf> {
        let kept = self.used_kept();
        let seen = Seen::of(&self.seen_notes, kept.clone());
        kept.into_iter().filter(|path| seen.exists(path)).collect()
    }

    /// The paths that were put into a pane through the list before, newest first, as they are kept and whether or not they are still there: the disk is asked about them by whoever lists them (`recent_paths::seen`), and never
    /// by the thread of the window alone. None where `terminal.recent_paths` is off and in a window of another computer.
    fn used_kept(&self) -> Vec<PathBuf> {
        if self.machine.is_some() || !self.config.terminal.recent_paths {
            return Vec::new();
        }
        self.inserted_paths.listed()
    }

    /// A row that has a clock was taken out (Command-Delete): the path is no more among those that were put into a pane before, and the list is made again where it stands, with what is typed and
    /// the place of the light kept. A path that the panes or the commands name too is still listed, without the clock: those rows are read from what is there, and are not a thing to forget.
    pub(super) fn forget_inserted_path(&mut self, path: &Path, palette: &Entity<Palette>, cx: &mut Context<Self>) {
        self.inserted_paths.forget(path);
        let (entries, _) = self.recent_path_entries(cx);
        let used = self.used_paths();
        palette.update(cx, |palette, cx| {
            palette.set_used_paths(used);
            palette.set_entries(entries, cx);
        });
    }

    /// The rows of the list, newest first, and the sentence for an empty one. The folders of the panes of the tab in front come first, the pane
    /// that has the keyboard before the rest, then the paths of the commands that ran (`recent_paths::recent`), unless `terminal.recent_paths` is
    /// off. A window of another computer has none: what the record holds is this Mac's.
    pub(super) fn recent_path_entries(&self, cx: &gpui_kit::App) -> (Vec<Entry>, String) {
        if self.machine.is_some() {
            return (Vec::new(), paths_not_here());
        }
        let panes = self.pane_folders(cx);
        // The record of the commands is read only while `terminal.recent_paths` is on: off, the list is the folders the panes are in now.
        let runs = if self.config.terminal.recent_paths { self.history.own().runs() } else { std::sync::Arc::default() };
        let home = crate::procinfo::home();
        let sources = Looked { panes: &panes, runs: runs.as_slice(), home: home.as_deref() };
        // What the disk says of every path that the list could be made of is asked once, together, away from this thread (`recent_paths::seen`): a mount that does not answer must not hold the opening of the list.
        let kept = self.used_kept();
        let mut asked = recent_paths::candidates(&sources);
        asked.extend(kept.iter().cloned());
        let seen = Seen::of(&self.seen_notes, asked);
        let found = recent_paths::recent(&sources, &|path: &Path| seen.exists(path));
        // The paths that were put into a pane through the list come first, with a clock; the paths that the panes and the commands name follow, those among the first left out.
        let used: Vec<PathBuf> = kept.into_iter().filter(|path| seen.exists(path)).collect();
        let mut entries: Vec<Entry> =
            used.iter().map(|path| Entry::used_path(path, &recent_paths::shown_folder(path, home.as_deref()), seen.is_dir(path))).collect();
        entries.extend(
            found
                .iter()
                .filter(|path| !used.contains(path))
                .map(|path| Entry::recent_path(path, &recent_paths::shown_folder(path, home.as_deref()), seen.is_dir(path))),
        );
        (entries, tr!(NOTHING).to_string())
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
            // It is the newest of the paths that were put into a pane, and the list shows it first with a clock the next time (not for a window of another computer, and not with the record of paths off).
            if self.machine.is_none() && self.config.terminal.recent_paths {
                self.inserted_paths.choose(path);
            }
            self.focus_current(window, cx);
        }
    }

    /// Whether the pane that has the keyboard is a Terminal whose shell waits for a command (`shell_waits`): the one place that `Go to recent folder...` can be asked from, and the one
    /// that the key is bound in (`view.rs`, the key context `Prompt`).
    pub(super) fn front_is_at_a_prompt(&self, cx: &gpui_kit::App) -> bool {
        self.focused_pane().is_some_and(|pane| !pane.shows_chat() && shell_waits(pane.terminal.read(cx)))
    }

    /// The list of recent folders in a palette of its own, as the other lists are opened (one that is open is put away first).
    pub(super) fn open_recent_directories(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let (entries, nothing) = self.recent_directory_entries(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::recent_directories(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The rows of the list of folders, newest first: the folders of the panes of the tab in front, then the folders that the last commands were run in or named. Only a folder that is
    /// there is listed (`recent_paths::recent` asks the disk with `is_dir`). The switch of `Insert recent path...` (`terminal.recent_paths`) is not this list's: the command is about
    /// the folders, and the record of the commands is where the folders that a person went to are.
    pub(super) fn recent_directory_entries(&self, cx: &gpui_kit::App) -> (Vec<Entry>, String) {
        if self.machine.is_some() {
            return (Vec::new(), folders_not_here());
        }
        let entries = self.recent_folders(cx).iter().map(|(path, shown)| Entry::recent_directory(path, shown)).collect();
        (entries, tr!(NO_FOLDERS).to_string())
    }

    /// The rows of the list of `Go to folder in new tab...` before a path is typed: the same folders as `Go to recent folder...` lists, and each opens a tab. A window of another computer
    /// has none: what the record holds is this Mac's.
    pub(super) fn folders_by_path_entries(&self, cx: &gpui_kit::App) -> (Vec<Entry>, String) {
        if self.machine.is_some() {
            return (Vec::new(), folders_not_here());
        }
        let entries = self.recent_folders(cx).iter().map(|(path, shown)| Entry::folder_to_open(path, shown)).collect();
        (entries, tr!(NO_FOLDERS_BY_PATH).to_string())
    }

    /// The folders that the panes of the tab in front are in, and then the folders that the last commands were run in or named, each with the folder that holds it as it is shown (`~` for the
    /// home folder): what the two lists of recent folders are made of. Only a folder that is there is listed, as `recent_paths::recent` asks the disk with `is_dir`.
    fn recent_folders(&self, cx: &gpui_kit::App) -> Vec<(PathBuf, String)> {
        let panes = self.pane_folders(cx);
        let runs = self.history.own().runs();
        let home = crate::procinfo::home();
        let sources = Looked { panes: &panes, runs: runs.as_slice(), home: home.as_deref() };
        // The disk is asked once, together, away from this thread (`recent_paths::seen`).
        let seen = Seen::of(&self.seen_notes, recent_paths::candidates(&sources));
        let found = recent_paths::recent(&sources, &|path: &Path| seen.is_dir(path));
        found
            .into_iter()
            .map(|path| {
                let shown = recent_paths::shown_folder(&path, home.as_deref());
                (path, shown)
            })
            .collect()
    }

    /// A folder of the list was picked: the shell of the pane that has the keyboard is told to go there (`recent_paths::cd_input`: the line being typed is put away, `cd`, the folder whole and
    /// quoted, Return), and the keyboard goes back to the pane. Where a program has come in front since the list was opened nothing is typed and the pane says so.
    pub(super) fn go_to_recent_directory(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return;
        };
        let Some(line) = recent_paths::cd_input(path) else {
            return;
        };
        if !self.front_is_at_a_prompt(cx) {
            self.say_here(tr!(NOT_AT_A_PROMPT).to_string(), true, cx);
            self.focus_current(window, cx);
            return;
        }
        if let Some(pane) = self.panes.get(&id) {
            pane.terminal.update(cx, |terminal, _| {
                terminal.input(line.into_bytes());
            });
        }
        self.focus_current(window, cx);
    }
}
