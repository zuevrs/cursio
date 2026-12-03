//! `Copy recent events` (b2577): what the window tells the diary (`diary`) as it goes, and the method that puts the diary's text on the clipboard. The window tells it where the keyboard is
//! once for each frame (only a move is kept), when an agent says how it is, and when the program of a pane ends; the keys and the edits are counted where they arrive (`diary::install`).
//! Nothing of what a person typed or an agent said goes in: a pane is told by its number, its kind and the key of its agent.

use super::focus_areas::Area;
use super::*;
use crate::diary::{self, Keyboard, Kind, Seat};
use crate::sessions::Product;

impl Workspace {
    /// The agent in the pane `id` as the key of one that Cursio knows, or none: the diary never holds the free words that an agent says of itself.
    fn diary_agent(&self, id: PaneId, cx: &gpui_kit::App) -> Option<&'static str> {
        self.product_of_pane(id, cx).map(Product::key)
    }

    /// The pane that the tab in front names as the one with the keyboard, and where the keyboard really is: in the pane (its line or its screen), in the list of tabs, in the panel beside the
    /// panes, or in none of them (a sheet, the palette or a menu has it). The agent is not looked for here. None where the window has no tab. A frame has no tree of keys to read yet
    /// (`Window::context_stack` fails in the first one), so a frame asks the places that hold a focus handle only and tells the panel beside the panes from the rest when the text is asked for.
    fn diary_place(&self, window: &Window, cx: &gpui_kit::App, in_a_frame: bool) -> Option<Seat> {
        let tab = self.tabs.get(self.active)?;
        let pane = self.panes.get(&tab.focused)?;
        let kind = if pane.browser.is_some() {
            Kind::Browser
        } else if pane.page {
            Kind::Page
        } else if pane.shows_chat() {
            Kind::Thread
        } else {
            Kind::Terminal
        };
        let keyboard = if pane.holds_keyboard(window, cx) {
            Keyboard::InPane
        } else if in_a_frame {
            if self.rail_has_keys(window, cx) { Keyboard::Tabs } else { Keyboard::Elsewhere }
        } else {
            match self.area_with_keyboard(window, cx) {
                Area::Rail => Keyboard::Tabs,
                Area::Files => Keyboard::Panel,
                Area::Panes => Keyboard::Elsewhere,
            }
        };
        Some(Seat { tab: self.active + 1, pane: tab.focused, kind, agent: None, keyboard, far: self.machine.is_some() })
    }

    /// Asked once for each frame: where the keyboard is goes in the diary when it is not where it was. The agent of the pane is looked for only then, so a frame that changes nothing
    /// costs a comparison.
    pub(super) fn note_diary_seat(&self, window: &Window, cx: &gpui_kit::App) {
        let Some(mut seat) = self.diary_place(window, cx, true) else { return };
        if !diary::is_seat(&seat) {
            seat.agent = self.diary_agent(seat.pane, cx);
            diary::seat(seat);
        }
    }

    /// The agent in the pane `id` told how it is.
    pub(super) fn note_diary_agent(&self, id: PaneId, state: AgentState, cx: &gpui_kit::App) {
        diary::agent(id, self.diary_agent(id, cx), state);
    }

    /// The program of the pane `id` ended with `code`.
    pub(super) fn note_diary_ended(&self, id: PaneId, code: i32, cx: &gpui_kit::App) {
        diary::ended(id, self.diary_agent(id, cx), code);
    }

    /// `Copy recent events`: the text of the diary and of the moment (`diary::report`) goes on the clipboard, and the window says so. It is the one text, from the window that is in front.
    pub fn copy_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seat = self.diary_place(window, cx, false).map(|seat| Seat { agent: self.diary_agent(seat.pane, cx), ..seat });
        let version = crate::version_info::copy_line();
        let now = diary::Now {
            version: &version,
            windows_build: Some(crate::backdrop::build_number()),
            at: crate::window_log::unix_now(),
            front: notify::window_active(window),
            tabs: self.tabs.len(),
            panes: self.panes.len(),
            seat,
        };
        let text = diary::report(&now, &diary::entries());
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        cx.emit(WorkspaceEvent::Tell(tr!("Copied the recent events").to_string()));
    }
}
