//! The sheet of omp's settings over omp's own screen. A Thread has `/settings` and a gear for it; omp's screen has no field to type into,
//! so the menu of the pane's head carries the same line (`omp settings`) and the sheet that opens is the Thread's, over the body of the
//! pane, beginning on Appearance (what that screen shows of its own settings) and saying that the omp that is running has a change at
//! once. The pane holds it (`Pane::omp_sheet`), so it goes with the pane: a pane that is switched to a Thread has none, and the
//! Thread's own sheet is `ChatView`'s.

use super::*;
use crate::sessions::Product;

impl Workspace {
    /// The label of the line that the head menu of the pane `id` carries over omp's screen: the pane shows the screen of omp, and not a
    /// Thread, and nothing has ended there (a pane that exited or lost its computer has no program to change the settings of).
    pub(super) fn omp_screen_door(&self, id: PaneId, cx: &gpui_kit::App) -> Option<&'static str> {
        let pane = self.panes.get(&id)?;
        if pane.shows_chat() {
            return None;
        }
        let switch = self.switch_of(id, cx)?;
        // mock (design10): the other agents have the same line, when `CURSIO_MOCK_SHEET` is set (`vendors::settings_door`).
        if switch.from == Form::Terminal { crate::vendors::settings_door(switch.product.spec().id) } else { None }
    }

    /// What the line `omp settings` of the head menu does: opens the sheet over the Thread that the pane shows, or over omp's screen.
    pub(super) fn open_omp_settings_from_head(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.omp_thread_in(id, cx).is_some() {
            self.open_omp_settings_in(id, window, cx);
        } else {
            self.toggle_omp_door(id, window, cx);
        }
    }

    /// Opens the sheet over omp's screen in the pane `id`, or puts it away when it is open (the line of the menu once more).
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
        // mock (design10): the screen of another agent has the sheet of that agent's files.
        if let Some(product) = self.switch_of(id, cx).map(|switch| switch.product).filter(|product| *product != Product::Omp) {
            let project = self.panes.get(&id).and_then(|pane| pane.terminal.read(cx).cwd.clone()).or_else(|| std::env::current_dir().ok()).unwrap_or_default();
            let door = crate::chat_ui::AgentDoor::open(self.theme, product.spec().id, project, &self.config, window, cx, move |this: &mut Workspace, window, cx| {
                this.close_omp_door(id, window, cx)
            });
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
