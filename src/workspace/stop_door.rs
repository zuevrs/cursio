//! `Stop the agent` by name, for the Thread with the keyboard: a row of the palette and a line of the Edit menu. Stop was a button of the field and of the live line and the key Escape,
//! with no door that a person could type or find in a menu; the two doors here press the button's own Stop (`ChatView::stop_by_name`, which is `press_stop`), so that what they do
//! is what the button does, in the same code.
//!
//! While nothing runs the row stays in the palette over a Thread, written quietly with the reason under it (`Entry::off`), and the menu line is dim: it is drawn from whether the
//! window hears its action, and the window hears it only while there is something to stop (`can_stop_the_agent`). A press on the row where nothing runs says the same words in the pane.
//! While the stop that was asked for is on its way the row says so too, as the button does, and a press says it instead of asking twice.

use super::*;
use crate::chat_ui::StopDoor;

/// Why `Stop the agent` does nothing now: the second line of its row while nothing runs, and what a press says where it finds nothing to stop.
pub(super) const NOTHING_RUNNING: &str = tr_const!("Nothing is running");

/// Why it does nothing more while the stop is on its way: what the button at the field says in its tip, the same words.
const STOPPING: &str = tr_const!("Stopping\u{2026}");

impl Workspace {
    /// The Thread that `Stop the agent` is about: the one in the pane with the keyboard, and where the keyboard is in a pane that is no Thread (a Terminal), the Thread nearest to it in
    /// the same tab, as `Ask agent` finds its agent, so that a Terminal beside a running Thread is no reason for the row to go missing.
    fn thread_to_stop(&self) -> Option<Entity<ChatView>> {
        let tab = self.tabs.get(self.active)?;
        let chat_of = |id: PaneId| self.panes.get(&id).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        chat_of(tab.focused).or_else(|| {
            let leaves = self.float.panes(tab);
            let threads: Vec<PaneId> = leaves.iter().copied().filter(|&id| chat_of(id).is_some()).collect();
            super::panes::nearest_agent_pane_in_tab(tab.focused, &leaves, &threads).and_then(chat_of)
        })
    }

    /// What a press would meet in that Thread now; where there is none, nothing to stop.
    fn door_of_the_agent(&self, cx: &gpui_kit::App) -> StopDoor {
        self.thread_to_stop().map_or(StopDoor::Nothing, |chat| chat.read(cx).stop_door(cx))
    }

    /// Whether the palette lists `Stop the agent`: over a Thread, whether or not it runs, so that the word finds its row at any time and the row says why when it cannot act.
    pub(super) fn stop_agent_is_listed(&self) -> bool {
        self.thread_to_stop().is_some()
    }

    /// Whether the Thread it is about has something to stop now: what draws the button at its field as Stop (`ChatView::can_stop`). A stop that is on its way counts: the menu line is
    /// drawn from the last frame, and a press that finds the stop on its way says so.
    pub(super) fn can_stop_the_agent(&self, cx: &gpui_kit::App) -> bool {
        self.door_of_the_agent(cx) != StopDoor::Nothing
    }

    /// The row of `Stop the agent` as the palette lists it: as it is while a stop can be asked, quiet with its reason while nothing runs or the stop is on its way.
    pub(super) fn stop_agent_entry(&self, entry: Entry, cx: &gpui_kit::App) -> Entry {
        match self.door_of_the_agent(cx) {
            StopDoor::Ready => entry,
            StopDoor::OnItsWay => Entry::off(entry, tr!(STOPPING)),
            StopDoor::Nothing => Entry::off(entry, tr!(NOTHING_RUNNING)),
        }
    }

    /// The press of `Stop the agent`: the Thread it is about is stopped as its button stops it. Where nothing runs (a row pressed while it is quiet, a key that was given to it) or the
    /// stop is on its way, the pane says why and nothing is sent.
    pub(super) fn stop_the_agent(&mut self, cx: &mut Context<Self>) {
        let door = self.thread_to_stop().map_or(StopDoor::Nothing, |chat| chat.update(cx, |chat, cx| chat.stop_by_name(cx)));
        let why = match door {
            StopDoor::Ready => return,
            StopDoor::OnItsWay => tr!(STOPPING),
            StopDoor::Nothing => tr!(NOTHING_RUNNING),
        };
        self.say_plain_here(why.to_string(), cx);
    }

    /// The Edit menu's `Stop the Agent`. The window hears the action only while the Thread it is about has something to stop (see the render of the window), so the line is dim otherwise.
    pub(super) fn on_stop_agent(&mut self, _: &StopAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::StopAgent, window, cx);
    }
}
