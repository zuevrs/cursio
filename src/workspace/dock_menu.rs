//! The workspace's half of the menu on the app's icon (`dock_menu.rs`, b2579): the projects it lists, and the two lines that make a tab.

use super::*;

impl Workspace {
    /// The projects that the menu on the app's icon lists: the recent ones of this computer, the latest first, less those that were taken out of the lists. No folder is looked at, for the
    /// menu is made again whenever the rail is and a share that is gone holds the thread that asks for the system's own time-out (`projects::dirs_within`): a folder that is not there is told
    /// when its line is pressed.
    pub fn dock_projects(&self) -> Vec<PathBuf> {
        self.projects.recents.list().iter().filter(|root| !self.config.project_removed(root)).cloned().collect()
    }

    /// What a project of that menu is called: what the window draws it as (`Config::project_label`), so the menu says the name and the logo that the person gave the project.
    pub fn dock_label(&self, root: &Path) -> String {
        self.config.project_label(root)
    }

    /// New Thread or New Terminal from the menu on the app's icon: what the lines of the same words in the Shell menu do.
    pub fn dock_new(&mut self, thread: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(if thread { Command::NewChat } else { Command::NewTerminal }, window, cx);
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// How many tabs the window has.
    pub(crate) fn tab_count_for_test(&self) -> usize {
        self.tabs.len()
    }
}
