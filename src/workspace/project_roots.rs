//! The folders that a Project keeps beside its own, as this window gives them to the Threads that a person starts in it (`project_folders`).
//!
//! A start that a person asked for in a Project of this Mac (a new tab, the plus of a Project, New Thread, an agent chosen for the next Thread, a split, a profile) is made inside `beginning_a_thread`. The line that
//! it types is given the ids of the folders that the Project keeps at that moment (`--project-folder ID`, never a place), and the engine of the Thread reads the file and the disk each time it begins or goes back to
//! a session (`acp::engine`, `project_dirs_now`). The mark is taken by the first pane that the start makes and ends with the start, so that nothing else is given a folder: not an Automation, a link from outside, a
//! helper, the first tab of a window, a Thread of another Computer, one in a Worktree, one that goes back to an older session.
//!
//! A Thread that goes on in the same pane (another agent, begun again, forked) keeps the ids it had while it goes on in the Project that they belong to, and has none where it goes on in another (a folder chosen for
//! the tab, a Worktree): its scope is never widened by a switch, and a folder that the Project has let go of is not carried (`start::kept`).

use super::*;
use crate::project_folders::{Store, start};
use std::cell::Cell;

thread_local! {
    /// Whether the start that is being made is one that a person asked for in a Project: taken by the first line that a new pane is begun with, and put down when the start ends. It is of the thread that draws the
    /// window, which is the only one that begins panes.
    static ASKED: Cell<bool> = const { Cell::new(false) };
}

impl Workspace {
    /// Runs `begin`, a start that a person asked for, so that the Thread it begins is given the folders of its Project. Whatever `begin` does not begin a pane with, nothing after it can take the mark.
    pub(super) fn beginning_a_thread<T>(&mut self, begin: impl FnOnce(&mut Self) -> T) -> T {
        ASKED.with(|asked| asked.set(true));
        let made = begin(self);
        ASKED.with(|asked| asked.set(false));
        made
    }

    /// `line`, the line that a new pane in `cwd` is begun with, with the ids of the folders of the Project that `cwd` is in, where a person asked for this Thread (`beginning_a_thread`) in a Project of this Mac
    /// that keeps some. Any other line is as it was, and so is one that names ids already. The mark is taken here, whatever the line is.
    pub(super) fn with_project_folders(&self, line: String, cwd: Option<&Path>) -> String {
        if !ASKED.with(|asked| asked.replace(false)) {
            return line;
        }
        let Some(cwd) = cwd else { return line };
        if self.machine.is_some() || crate::agents::acp_command_of(&line).is_none() || !start::ids_in_line(&line).is_empty() {
            return line;
        }
        let snapshot = Store::here().read();
        if snapshot.projects().is_empty() {
            return line;
        }
        let home = crate::procinfo::home();
        let Some(found) = self.find_project(cwd, home.as_deref()) else { return line };
        // A Thread in a Worktree works in the Task's own copy: it is not given the folders that the Project keeps for its own.
        if found.copy.is_some() {
            return line;
        }
        start::with_ids(&line, &start::ids_for(&snapshot, "", &found.root, start::Start::Thread))
    }

    /// The line of the Thread that takes the place of the one in `old`, in `cwd`: `command` with the ids of the folders that the old Thread was begun with where they still belong to the Project that holds `cwd`, and
    /// no other (`start::kept`). A line and a pane that have none are not asked of the disk at all.
    pub(super) fn keep_project_folders(&self, old: PaneId, command: &str, cwd: Option<&Path>, cx: &gpui_kit::App) -> String {
        let had = self.panes.get(&old).map(|pane| pane.terminal.read(cx).project_folders.clone()).unwrap_or_default();
        if had.is_empty() && start::ids_in_line(command).is_empty() {
            return command.to_string();
        }
        if self.machine.is_some() {
            return start::without_ids(command);
        }
        start::kept(&Store::here().read(), &had, command, cwd)
    }
}
