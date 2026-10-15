use super::*;

impl Workspace {
    // ---- what the first run asks for -----------------------------------------

    /// A tab in `folder` (where a tab opens when there is none), with `line` typed into its shell when there is one: what the
    /// first run opens for a sign-in (the agent's own, which the person goes through there) and for a first tab with an agent.
    pub fn open_tab_running(&mut self, folder: Option<PathBuf>, line: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_none()
            && let Some(dir) = &folder
            && let Some(found) = projects::find_in(dir, Some(dir), crate::procinfo::home().as_deref())
            && self.projects.recents.touch(&found.root)
        {
            self.touch(cx);
        }
        // The return is what runs the line, as for the other tabs that start an agent.
        self.open_tab(folder, line.map(|line| format!("{line}\r")), window, cx);
    }

    /// A tab in the folder of the one that is open (else the home folder) with `line` typed into its shell, and run when `run`
    /// says so. What the Chat agents list asks for: a chat with an agent or its sign-in, which run; and a line that installs
    /// an agent, which is only typed, so that Return is the person's.
    pub fn open_tab_with(&mut self, line: String, run: bool, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.current_directory(cx).or_else(crate::procinfo::home);
        self.open_tab(folder, Some(if run { format!("{line}\r") } else { line }), window, cx);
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
                Err(error) => cx.emit(WorkspaceEvent::Tell(format!("The report could not be made: {error}"))),
            });
        })
        .detach();
    }
}
