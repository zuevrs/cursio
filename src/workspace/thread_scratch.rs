//! A Thread that has no project works in a folder of its own, and a line of the tab's menu turns that folder into a project (`scratch_threads`). What needs no window is
//! `crate::thread_scratch`: where the folders are, how they are named, made and taken away. Here is what the window decides: which start gets one, which tab has one, and
//! what closing and bringing back a tab does to it.

use super::*;
use crate::thread_scratch as scratch;

/// How long the folder of a closed Thread is waited for, one wait after another, while a program of the Thread still has it: some seconds in all, for a program that is ended with its pane.
const FREE_WAITS: [Duration; 6] =
    [Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(4), Duration::from_secs(8), Duration::from_secs(16), Duration::from_secs(32)];

impl Workspace {
    /// Whether a Thread that is started in `cwd` is given a folder of its own: the switch is on (`Config::scratch_threads`), the window is this Mac's (a folder of another
    /// Computer is not made from here), and `cwd` is where no project is: the home folder, no folder at all, or the folder of another Thread of this kind (a new tab next to a
    /// scratch Thread is another Thread with a folder of its own, not a second one in the first's). A folder that a person went to is theirs.
    pub(super) fn scratch_wanted_for(&self, cwd: Option<&Path>) -> bool {
        if self.machine.is_some() || !self.config.scratch_threads() {
            return false;
        }
        let home = crate::procinfo::home();
        scratch::at_home(cwd, home.as_deref())
            || cwd.is_some_and(|dir| scratch::folder_of(&scratch::root(), dir).is_some() && self.without_scratch_project(dir, home.as_deref()))
    }

    /// Opening a parent of the data directory does not turn every temporary Thread into a project.
    /// Keep a real repository or an explicitly promoted folder, even when it is below that parent.
    fn without_scratch_project(&self, dir: &Path, home: Option<&Path>) -> bool {
        let Some(found) = self.find_project(dir, home) else { return true };
        if found.kind != projects::Kind::Folder {
            return false;
        }
        let root = scratch::root();
        if crate::os_fs::is_within(&root, &found.root) {
            return true;
        }
        if crate::os_fs::is_within(&found.root, &root) {
            return false;
        }
        let alias = root.clone();
        crate::stuck_disk::looked_in("project_of", &root, move || {
            crate::os_fs::canonical(&alias).is_ok_and(|real| crate::os_fs::is_within(&real, &found.root))
        }).unwrap_or(false)
    }

    /// The folder that a Thread started in `cwd` runs in: a new folder under the scratch root where `scratch_wanted_for` says so, else `cwd` as it is. A folder that cannot be made
    /// (a full disk, a data folder that is read only) costs the Thread its folder and nothing else: it starts where it would have.
    pub(super) fn thread_folder(&self, cwd: Option<PathBuf>) -> Option<PathBuf> {
        if !self.scratch_wanted_for(cwd.as_deref()) {
            return cwd;
        }
        match scratch::make(&scratch::root(), &crate::zone::Zone::local(), crate::limits::now()) {
            Ok(dir) => Some(dir),
            Err(_) => cwd,
        }
    }

    /// The folder of the Thread that the tab holds, when it is one made for it that is no project yet: what `Turn into project` is offered for. None on another Computer.
    pub(super) fn scratch_folder_of_tab(&self, tab: &Tab, cx: &gpui_kit::App) -> Option<PathBuf> {
        if self.machine.is_some() {
            return None;
        }
        let dir = self.folder_of_pane(tab.focused, cx)?;
        let folder = scratch::folder_of(&scratch::root(), &dir)?;
        self.without_scratch_project(&folder, crate::procinfo::home().as_deref()).then_some(folder)
    }

    /// `Turn into project`: the folder of the tab's Thread is a project from now on, where it is. Nothing moves and the agent goes on in the same place; the tab stands with the
    /// tabs of its project, and the folder stays when the tab is closed as any project does.
    pub(super) fn turn_into_project(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some(folder) = self.tabs.iter().find(|candidate| candidate.id == tab).and_then(|found| self.scratch_folder_of_tab(found, cx)) else { return };
        self.remember_started_in(&folder, cx);
        // The projects of the panes are looked at again at once, so that the tab stands with its project in the next frame and not at the next look.
        self.projects.at = None;
        // The two words that the Thread's folder is called by everywhere, and not the path with its date and id.
        let shown = scratch::display_name(&folder).unwrap_or_else(|| projects::shown(&folder, crate::procinfo::home().as_deref()));
        cx.emit(WorkspaceEvent::Tell(tr_f!("{shown} is a project now", shown = shown)));
        self.touch(cx);
        cx.notify();
    }

    /// The folder made for the Thread of a pane that is about to go, when that Thread has said nothing: asked before the pane is gone, and given to `tidy_scratch` after. A Thread that was
    /// spoken in keeps its folder: the agent keeps its session by the folder, and a tab that is brought back goes back to it.
    pub(super) fn scratch_of_silent_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<PathBuf> {
        if self.machine.is_some() {
            return None;
        }
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        match terminal.chat() {
            Some(log) if !super::agent_switch::said_something(log) => {}
            _ => return None,
        }
        scratch::folder_of(&scratch::root(), &self.folder_of_pane(id, cx)?)
    }

    /// Takes away the folder of a Thread whose pane has gone, where nothing was written in it: a tab that was opened and closed again with nothing said leaves no folder behind. A folder with
    /// anything in it stays (what the agent wrote is the person's), and so does one that a pane still works in or that a project has become. Says whether the folder is still there, empty, because a
    /// program of the Thread has it for its working folder (`thread_scratch::left_empty`).
    pub(super) fn tidy_scratch(&self, folder: &Path, cx: &gpui_kit::App) -> bool {
        if self.machine.is_some() {
            return false;
        }
        let used = self.panes.keys().any(|id| self.folder_of_pane(*id, cx).is_some_and(|other| other.starts_with(folder)));
        if used || !self.without_scratch_project(folder, crate::procinfo::home().as_deref()) {
            return false;
        }
        !scratch::tidy(&scratch::root(), folder) && scratch::left_empty(&scratch::root(), folder)
    }

    /// `tidy_scratch` for the pane that has just gone, and again after each of `FREE_WAITS` where the folder could not be taken away because a program of the Thread is still in it: the program was
    /// told to end with the pane and has not ended yet, and a system that does not take away a folder that a program works in (Windows) takes it away when it has. Each try looks at the panes and the
    /// projects again, so a tab that was brought back in the meantime keeps the folder.
    pub(super) fn tidy_scratch_after(&self, folder: PathBuf, cx: &mut Context<Self>) {
        if !self.tidy_scratch(&folder, cx) {
            return;
        }
        cx.spawn(async move |this, cx| {
            for wait in FREE_WAITS {
                cx.background_executor().timer(wait).await;
                let Ok(held) = this.update(cx, |this, cx| this.tidy_scratch(&folder, cx)) else { return };
                if !held {
                    return;
                }
            }
        })
        .detach();
    }

    /// The folder of a tab that is being brought back is made again when `tidy_scratch` took it away: only a folder under the scratch root, only on this Mac.
    pub(super) fn remake_scratch(&self, dir: &Path) {
        if self.machine.is_none() {
            scratch::remake(&scratch::root(), dir);
        }
    }
}
