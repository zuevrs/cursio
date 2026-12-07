//! The shell's half of the menu on the app's icon (`dock_menu.rs`, b2579): the lines are made again whenever the rail is, given to the system only when they are not what it has, and what a
//! line asks is done here. It is a person's act, so the window comes to the front with it, as it does for a folder that is handed over (`door.rs`).

use super::*;
use crate::dock_menu::{self, Act};
use crate::open_door::Said;

impl Shell {
    /// Makes the menu from what the rail lists and the recent projects of this Mac, and gives it to the system when it is not what the system has. A scripted window keeps what it
    /// would have given and touches no Dock icon.
    pub(super) fn keep_dock_menu(&mut self, agents: &[rail::Agent], cx: &mut Context<Self>) {
        let workspace = self.local().read(cx);
        let projects = workspace.dock_projects();
        let lines = dock_menu::lines(agents, &projects, crate::procinfo::home().as_deref(), &|root| workspace.dock_label(root));
        if !self.dock.changed(lines) || self.scripted {
            return;
        }
        dock_menu::give(self.dock.lines(), cx);
    }

    /// What the menu on the app's icon says now.
    #[cfg(test)]
    pub fn dock_lines(&self) -> &[dock_menu::Line] {
        self.dock.lines()
    }

    /// A line of the menu was pressed. A new Thread or Terminal is made in the window that is in front, as the Shell menu's lines make it; a project is opened as `cursio PATH` opens it, and an
    /// agent that waits or works is gone to, on whichever computer it is.
    pub fn dock_picked(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::NewThread | Act::NewTerminal => {
                self.show(window, cx);
                let workspace = match self.workspace() {
                    Some(workspace) => workspace,
                    None => {
                        self.select(0, window, cx);
                        self.local()
                    }
                };
                workspace.update(cx, |workspace, cx| workspace.dock_new(act == Act::NewThread, window, cx));
            }
            Act::Project(path) => self.open_path_handed_over(&path, window, cx),
            Act::Agent { machine, pane } => self.reveal_pane(&machine, pane, window, cx),
        }
    }

    /// A task of the Jump List was asked for by its number (`open_door::Asked::Dock`): the line that has it in the menu that was given last is pressed. A number that no line has any more is
    /// refused, and nothing is opened.
    pub fn dock_asked(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) -> Said {
        match dock_menu::task_at(self.dock.lines(), number) {
            Some(act) => {
                self.dock_picked(act, window, cx);
                Said::Opened
            }
            None => Said::Refused(tr!("That line of the menu is not there any more, so nothing was opened.").to_string()),
        }
    }
}
