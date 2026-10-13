use super::*;

impl Workspace {
    // ---- what the first run asks for -----------------------------------------

    /// A tab in `folder` (where a tab opens when there is none), with `line` typed into its shell when there is one: what the
    /// first run opens for a sign-in (the agent's own, which the person goes through there) and for a first tab with an agent.
    pub fn open_tab_running(&mut self, folder: Option<PathBuf>, line: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        // The return is what runs the line, as for the other tabs that start an agent.
        self.open_tab(folder, line.map(|line| format!("{line}\r")), window, cx);
    }
}
