//! What a test of the shell needs of the tabs of a window to move them as a drag in the strip moves them, and to read where they stand and what the pane in front says, before and after it
//! presses a banner that was told earlier (`shell/banner_return_tests.rs`): the strip's own drop is what is called, not a stand-in for it.

use super::*;

impl Workspace {
    /// The tab of the pane `id` is dropped on the tab of the pane `onto`, as the strip drops a tab that is carried there (`drop_tab_on`): it takes that place and, among the tabs of
    /// another project, it joins that project.
    pub(crate) fn drag_tab_for_test(&mut self, id: PaneId, onto: PaneId, cx: &mut Context<Self>) {
        let at = |window: &Workspace, pane: PaneId| window.tabs.iter().position(|tab| window.float.holds(tab, pane));
        let (Some(from), Some(to)) = (at(self, id), at(self, onto)) else {
            return;
        };
        let tab = self.tabs[from].id;
        self.drop_tab_on(tab, to, cx);
    }

    /// The pane that has the keyboard in each tab, in the order of the tabs.
    pub(crate) fn tab_order_for_test(&self) -> Vec<PaneId> {
        self.tabs.iter().map(|tab| tab.focused).collect()
    }

    /// The folder of the project that the tab of the pane `id` is grouped under.
    pub(crate) fn project_of_for_test(&self, id: PaneId) -> Option<PathBuf> {
        let tab = self.tabs.iter().find(|tab| self.float.holds(tab, id))?;
        self.tab_group(tab).map(Path::to_path_buf)
    }

    /// The quiet line that the pane in front says, if it says one: where a press on a banner whose tab is gone says so.
    pub(crate) fn quiet_line_for_test(&self) -> Option<String> {
        let front = self.tabs.get(self.active)?.focused;
        self.panes.get(&front)?.note.as_ref().map(|note| note.text.clone())
    }
}
