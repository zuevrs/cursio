//! The doors that ask for a task, on the window's side (`design27_new_task_as_a_chip`): `New task...` of the palette, the button of the bar and the line of its
//! menu, the quick entry, and the hand-over of an issue or a pull request all open a new Thread with the chip on `New worktree` (`isolation`), where there
//! used to be a sheet of their own.

use super::*;
use crate::controls::{no_agent_found_line, AgentKind, Host};

impl Workspace {
    /// `New task...` of the palette, the button of the bar and the line of its menu: a new Thread in the folder of the pane in front, with the chip on `New
    /// worktree`. Where that cannot be done the window says why in a line: the door that looks for an agent (`open_thread_tab`) says it of a Thread that has
    /// none, so only the refusal of a tab on another computer is said here.
    pub(in crate::workspace) fn new_task_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(why) = self.open_task_thread(None, None, window, cx)
            && self.machine.is_some()
        {
            cx.emit(WorkspaceEvent::Tell(why));
        }
    }

    /// A new Thread for a task, with the chip on `New worktree` and, where something handed words over (the quick entry, an issue or a pull request), those
    /// words in its field and the name that the task and its branch get (`name`). The folder is the one of the pane in front, as the New Thread key has it;
    /// git is asked about it at once, and a folder that cannot make a worktree says so in a line and keeps the Thread in it. Whether the Thread could be opened
    /// (a tab on another computer makes no task: the line says so).
    pub fn open_task_thread(&mut self, words: Option<&str>, name: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        if self.machine.is_some() {
            let this = crate::this_computer::in_a_sentence();
            return Err(tr_f!("A task is made on {this}, from a tab of {this}: this tab is on another computer.", this = this));
        }
        let Some(pane) = self.open_thread_tab(false, window, cx) else {
            // `open_thread_tab` has said why in a line of the window; the caller that keeps what a person typed (the quick entry) is told the same words.
            return Err(no_agent_found_line(AgentKind::Thread, Host::ThisMac));
        };
        let Some(folder) = self.panes.get(&pane).and_then(|pane| pane.terminal.read(cx).cwd.clone()) else { return Ok(()) };
        let mut held = Where::new(folder);
        // `task_worktree` says how a Task starts (`fix377_worktree_is_a_choice`): `ask` has the chip on, as every Task had it; `always` keeps the worktree on and
        // gives the Thread no chip to turn it off; `never` starts it in the folder with the chip there to turn a worktree on.
        held.wanted = self.config.task_worktree != crate::config::TaskWorktree::Never;
        held.fixed = self.config.task_worktree == crate::config::TaskWorktree::Always;
        held.name = name.map(str::trim).filter(|name| !name.is_empty()).map(str::to_string);
        self.isolation.panes.insert(pane, held);
        self.isolation_begin(pane, cx);
        if let Some(words) = words.map(str::trim).filter(|words| !words.is_empty())
            && let Some(chat) = self.panes.get(&pane).and_then(|pane| pane.chat.clone())
        {
            chat.update(cx, |chat, cx| chat.add_text(words, window, cx));
        }
        Ok(())
    }
}
