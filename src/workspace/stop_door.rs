//! `Stop the agent` by name, for the Thread with the keyboard: a row of the palette and a line of the Edit menu. Stop was a button of the field and of the live line and the key Escape,
//! with no door that a person could type or find in a menu; the two doors here press the button's own Stop (`ChatView::stop_by_name`, which is `press_stop`), so that what they do
//! is what the button does, in the same code.
//!
//! While nothing runs the row stays in the palette over a Thread, written quietly with the reason under it (`Entry::off`), and the menu line is dim: it is drawn from whether the
//! window hears its action, and the window hears it only while there is something to stop (`can_stop_the_agent`). A press on the row where nothing runs says the same words in the pane.

use super::*;

/// Why `Stop the agent` does nothing now: the second line of its row while nothing runs, and what a press says where it finds nothing to stop.
pub(super) const NOTHING_RUNNING: &str = tr_const!("Nothing is running");

impl Workspace {
    /// The Thread with the keyboard: the pane in front where it shows its conversation.
    fn thread_to_stop(&self) -> Option<Entity<ChatView>> {
        let tab = self.tabs.get(self.active)?;
        self.panes.get(&tab.focused).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone())
    }

    /// Whether the palette lists `Stop the agent`: over a Thread, whether or not it runs, so that the word finds its row at any time and the row says why when it cannot act.
    pub(super) fn stop_agent_is_listed(&self) -> bool {
        self.thread_to_stop().is_some()
    }

    /// Whether the Thread with the keyboard has something to stop now: what draws the button at its field as Stop (`ChatView::can_stop`).
    pub(super) fn can_stop_the_agent(&self, cx: &gpui_kit::App) -> bool {
        self.thread_to_stop().is_some_and(|chat| chat.read(cx).can_stop(cx))
    }

    /// The row of `Stop the agent` as the palette lists it: as it is while something can be stopped, quiet with its reason while nothing runs.
    pub(super) fn stop_agent_entry(&self, entry: Entry, cx: &gpui_kit::App) -> Entry {
        if self.can_stop_the_agent(cx) { entry } else { Entry::off(entry, tr!(NOTHING_RUNNING)) }
    }

    /// The press of `Stop the agent`: the Thread with the keyboard is stopped as its button stops it. Where nothing runs (a row pressed while it is quiet, a key that was given to it) the
    /// pane says why and nothing is sent.
    pub(super) fn stop_the_agent(&mut self, cx: &mut Context<Self>) {
        let stopped = self.thread_to_stop().is_some_and(|chat| chat.update(cx, |chat, cx| chat.stop_by_name(cx)));
        if !stopped {
            self.say_plain_here(tr!(NOTHING_RUNNING).to_string(), cx);
        }
    }

    /// The Edit menu's `Stop the Agent`. The window hears the action only while the Thread in front has something to stop (see the render of the window), so the line is dim otherwise.
    pub(super) fn on_stop_agent(&mut self, _: &StopAgent, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::StopAgent, window, cx);
    }
}
