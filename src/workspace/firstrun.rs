use super::*;

impl Workspace {
    // ---- what the first run asks for -----------------------------------------

    /// A tab in `folder` (where a tab opens when there is none), with `line` typed into its shell when there is one: what the
    /// first run opens for a sign-in (the agent's own, which the person goes through there). It gives back the pane that the tab
    /// opened with and the terminal of it, which is what the window listens to for the end of the sign-in's program.
    pub fn open_tab_running(
        &mut self,
        folder: Option<PathBuf>,
        line: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(PaneId, Entity<Terminal>)> {
        if self.machine.is_none()
            && let Some(dir) = &folder
            && let Some(found) = projects::find_in(dir, Some(dir), crate::procinfo::home().as_deref())
            && self.projects.recents.touch(&found.root)
        {
            self.touch(cx);
        }
        // The return is what runs the line, as for the other tabs that start an agent.
        self.open_tab(folder, line.map(|line| format!("{line}\r")), window, cx);
        // The tab that was just opened is the one in front, and its one pane the one that has the keyboard.
        let pane = self.tabs.get(self.active)?.focused;
        Some((pane, self.panes.get(&pane)?.terminal.clone()))
    }

    /// A tab in the folder of the one that is open (else the home folder) with `line` typed into its shell, and run when `run`
    /// says so. What the Chat agents list asks for: a chat with an agent or its sign-in, which run; and a line that installs
    /// an agent, which is only typed, so that Return is the person's.
    pub fn open_tab_with(&mut self, line: String, run: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tab_typing(line, run, window, cx);
    }

    /// `open_tab_with`, giving back the pane that the tab opened with and the terminal of it: what the window listens to for the end of the program that a
    /// person runs there, for the install that the first screen sent to a tab (`shell::sign_in_back`).
    pub fn open_tab_typing(&mut self, line: String, run: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<(PaneId, Entity<Terminal>)> {
        let folder = self.current_directory(cx).or_else(crate::procinfo::home);
        self.open_tab(folder, Some(if run { format!("{line}\r") } else { line }), window, cx);
        let pane = self.tabs.get(self.active)?.focused;
        Some((pane, self.panes.get(&pane)?.terminal.clone()))
    }

    /// The terminal of a pane, and the end of a tab, for the tests of the window that listens to the tab of a sign-in: they play what the
    /// program in it does and what a person does with the tab.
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
