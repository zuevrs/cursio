use super::*;

/// The first tab that Start opened with no agent found: over its empty place it says so, in one line, with one action that shows
/// how to get an agent, until the person has used the tab.
pub(super) struct BareTab {
    pane: PaneId,
    /// Whether the lines that install an agent are shown.
    install: bool,
    /// Whether the tab was used (what its screen shows is more than a prompt): it says nothing after, whatever the screen shows later.
    used: Cell<bool>,
}

impl BareTab {
    fn new(pane: PaneId) -> Self {
        BareTab { pane, install: false, used: Cell::new(false) }
    }
}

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

    /// The first tab, when no agent was found: a shell in `folder`, which says so over its empty place (`bare_tab_block`).
    pub fn open_first_tab_bare(&mut self, folder: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_tab_running(folder, None, window, cx);
        self.bare_tab = self.tabs.get(self.active).map(|tab| BareTab::new(tab.focused));
        cx.notify();
    }

    /// What the first tab says over its empty place, under the prompt: that no agent was found, and one action that shows how to
    /// get one. It is there while the screen holds no more than a prompt and goes, for good, when the person has used the tab.
    pub(super) fn bare_tab_block(&self, id: PaneId, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let bare = self.bare_tab.as_ref().filter(|bare| bare.pane == id && !bare.used.get())?;
        let pane = self.panes.get(&id)?;
        if !crate::firstrun::screen_is_bare(&pane.terminal.read(cx).screen_text()) {
            bare.used.set(true);
            // What a script knows of its controls is not to be believed once they are not drawn.
            crate::probe::forget_exact("bare-tab-install");
            crate::probe::forget_exact("state-first-tab");
            return None;
        }
        let theme = self.theme;
        let block = controls::state_block(controls::Phase::Empty, controls::Room::Page, crate::firstrun::NONE_FOUND_START, &theme)
            .icon(assets::BOT)
            .action(
                "bare-tab-install",
                crate::firstrun::SHOW_HOW_TO_INSTALL,
                cx.listener(|this, _: &gpui_kit::ClickEvent, _, cx| {
                    if let Some(bare) = this.bare_tab.as_mut() {
                        bare.install = !bare.install;
                    }
                    cx.notify();
                }),
            )
            .named("state-first-tab");
        // The commands only shown, one for each agent; the person runs one, in a terminal of their own.
        let lines = bare.install.then(|| {
            div().flex_none().flex().flex_col().gap(px(4.0)).pb(px(12.0)).children(crate::firstrun::install_lines().into_iter().map(
                |(agent, line)| {
                    div()
                        .flex()
                        .gap(px(10.0))
                        .text_size(px(12.0))
                        .child(div().flex_none().w(px(104.0)).text_color(theme.text_dim).child(agent.title()))
                        .child(div().text_color(theme.text).child(line))
                },
            ))
        });
        // Below the prompt and the line or two the shell may have put above it, where the screen is empty.
        Some(
            div()
                .absolute()
                .top(px(72.0))
                .left_0()
                .right_0()
                .bottom_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .child(block)
                .children(lines)
                .into_any_element(),
        )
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

#[cfg(all(test, feature = "offscreen"))]
#[path = "firstrun_tests.rs"]
mod tests;
