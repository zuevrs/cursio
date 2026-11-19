//! The sheet of an agent's settings over the agent's own screen. A Thread has `/settings` for it (and omp a gear); an agent's screen has no
//! field of ours to type into, so the menu of the pane's head carries the same line (`omp settings`, `Claude Code settings`) and the sheet
//! that opens is the Thread's, over the body of the pane. omp's begins on Appearance (what that screen shows of its own settings) and says
//! that the omp that is running has a change at once; the sheet of any other agent reads that agent's files and changes none (`agent_sheet`),
//! so its foot says "the next start". The pane holds it (`Pane::omp_sheet` or `Pane::agent_sheet`), so it goes with the pane: a pane that
//! is switched to a Thread has none, and the Thread's own sheet is `ChatView`'s. (The names here say omp because it was the first.)

use super::*;
use crate::sessions::Product;
use crate::vendors::VendorId;

impl Workspace {
    /// The label of the line that the head menu of the pane `id` carries over omp's screen: the pane shows the screen of omp, and not a
    /// Thread, and nothing has ended there (a pane that exited or lost its computer has no program to change the settings of).
    pub(super) fn omp_screen_door(&self, id: PaneId, cx: &gpui_kit::App) -> Option<&'static str> {
        let pane = self.panes.get(&id)?;
        if pane.shows_chat() {
            return None;
        }
        let switch = self.switch_of(id, cx)?;
        if switch.from != Form::Terminal {
            return None;
        }
        let vendor = switch.product.spec().id;
        // The sheet of another agent reads the files of this computer: a window that is on another computer has none (omp's goes through
        // its own program, there).
        if vendor != VendorId::Omp && self.machine.is_some() {
            return None;
        }
        crate::vendors::settings_door(vendor)
    }

    /// What the line `omp settings` (or `Claude Code settings` ...) of the head menu does: opens the sheet over the Thread that the pane
    /// shows, or over the agent's screen.
    pub(super) fn open_omp_settings_from_head(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_thread_in(id, cx).is_some() {
            self.toggle_settings_in(id, window, cx);
        } else {
            self.toggle_omp_door(id, window, cx);
        }
    }

    /// What the door of an agent's page in Settings does (`Open omp's settings`): the sheet of that agent's own settings opens over the Thread of it that is in front, and where none is the
    /// Thread starts with `line`, whose `/settings` is the same sheet.
    pub(crate) fn open_agent_sheet(&mut self, vendor: VendorId, line: String, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.tabs.get(self.active).map(|tab| tab.focused);
        let there = front.filter(|id| self.settings_thread_in(*id, cx).is_some_and(|chat| chat.read(cx).settings_agent(cx) == Some(vendor)));
        match there {
            Some(id) => self.toggle_settings_in(id, window, cx),
            None => self.open_tab_with(line, true, window, cx),
        }
    }

    /// Opens the sheet over the agent's screen in the pane `id`, or puts it away when it is open (the line of the menu once more).
    pub(super) fn toggle_omp_door(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.panes.get(&id).is_some_and(|pane| pane.omp_sheet.is_some() || pane.agent_sheet.is_some()) {
            self.close_omp_door(id, window, cx);
            return;
        }
        if self.omp_screen_door(id, cx).is_none() {
            return;
        }
        // The pane whose menu it was is the one in front, and the keyboard goes from it to the sheet.
        self.focus_pane(id, window, cx);
        // The screen of another agent has the sheet that reads that agent's files.
        if let Some(product) = self.switch_of(id, cx).map(|switch| switch.product).filter(|product| *product != Product::Omp) {
            let project = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone()).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
            let door = crate::chat_ui::AgentDoor::open(
                self.theme,
                product.spec().id,
                project,
                &self.config,
                window,
                cx,
                move |this: &mut Workspace, window, cx| this.close_omp_door(id, window, cx),
                // The head's button leads on to Customize, narrowed to this agent, and the sheet goes first.
                move |this: &mut Workspace, vendor, window, cx| {
                    this.close_omp_door(id, window, cx);
                    cx.emit(WorkspaceEvent::Customize(None, Some(vendor)));
                },
            );
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.agent_sheet = door;
            }
            cx.notify();
            return;
        }
        let door = crate::chat_ui::OmpDoor::open(self.theme, self.machine.clone(), &self.config, window, cx, move |this: &mut Workspace, window, cx| {
            this.close_omp_door(id, window, cx)
        });
        if let Some(pane) = self.panes.get_mut(&id) {
            pane.omp_sheet = Some(door);
        }
        cx.notify();
    }

    /// Puts the sheet away: the keyboard goes back to the screen under it.
    pub(super) fn close_omp_door(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let was_open = self.panes.get_mut(&id).is_some_and(|pane| pane.omp_sheet.take().is_some() | pane.agent_sheet.take().is_some());
        if was_open {
            self.focus_pane(id, window, cx);
            cx.notify();
        }
    }
}
