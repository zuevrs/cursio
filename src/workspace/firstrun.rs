use super::*;

impl Workspace {
    // ---- what the first run asks for -----------------------------------------

    /// A tab in the folder of the one that is open (else the home folder) with `line` typed into its shell, and run when `run`
    /// says so. What the Chat agents list asks for: a chat with an agent or its sign-in, which run; and a line that installs
    /// an agent, which is only typed, so that Return is the person's.
    pub fn open_tab_with(&mut self, line: String, run: bool, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.current_directory(cx).or_else(crate::procinfo::home);
        self.open_tab(folder, Some(if run { format!("{line}\r") } else { line }), window, cx);
    }

    /// The terminal of a pane, and the end of a tab, for the tests of the window: they play what the program in it does and what a person does with the tab.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn terminal_of(&self, pane: PaneId) -> Option<Entity<Terminal>> {
        self.panes.get(&pane).map(|pane| pane.terminal.clone())
    }

    /// The terminal of the pane that has the keyboard in the tab in front.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn active_terminal(&self) -> Option<Entity<Terminal>> {
        self.terminal_of(self.tabs.get(self.active)?.focused)
    }

    /// The number of the pane that has the keyboard in the tab in front, for a test of the shell that closes it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn active_pane_of_test(&self) -> Option<PaneId> {
        Some(self.tabs.get(self.active)?.focused)
    }

    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn close_pane_of_test(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.close_pane_by_id(pane, window, cx);
    }

    // ---- Report a Problem... -------------------------------------------------

    /// Makes the report, away from the window (it reads logs and asks `doctor`), shows the file in Finder, and says in a line what is
    /// in it. Nothing is sent anywhere.
    pub(super) fn report_problem(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async { crate::report::make(None) }).await;
            let _ = this.update(cx, |_, cx| match made {
                Ok(report) => {
                    crate::files::open(&report.path, crate::files::Open::Show);
                    cx.emit(WorkspaceEvent::Tell(crate::report::explain(&report)));
                }
                Err(error) => cx.emit(WorkspaceEvent::TellError(tr_f!("The report could not be made: {error}", error = error))),
            });
        })
        .detach();
    }
}
