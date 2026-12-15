//! `Resume when the limit resets` and `Compact context` by name: two rows of the palette for what a Thread already had a button for. `Resume at 18:40` stands on the limit line of a Thread that
//! stopped at its agent's limit, and `Compact context` in the tray that the ring of the context opens; a person who does not see the line or the ring (a narrow pane, a bar with no room for the
//! ring) had no door to type the word at. Each row asks the Thread what its own button asks, and presses what that button presses (`ChatView::resume_offer_by` and `press_resume`,
//! `compact_door` and `compact_by_name`), so the row stands where the button stands and does what it does.
//!
//! `Resume when the limit resets` is listed only while the limit line of the Thread with the keyboard offers the button. The line asks the window through a source while the Thread is drawn; the
//! palette's rows are made by the window, which reads the Thread, so it asks the window's own function (`resume_state_of`) with the very same arguments. `Compact context` is listed over a Thread whose
//! agent has the command, and quiet with its reason (`Entry::off`) while the tray's button waits for the agent to be done. A press of either where it finds nothing to do says why in the pane
//! (`reasons.rs`): that is what a key given to the row meets.

use super::*;
use crate::chat_ui::{CompactDoor, ResumeOffer};
use crate::reasons::{Reason, Spot};

impl Workspace {
    /// The Thread in the pane with the keyboard, and the pane: what the two rows are about. None over a Terminal, a Browser, and in a window with no pane.
    fn thread_with_the_keyboard(&self) -> Option<(PaneId, Entity<ChatView>)> {
        let id = self.tabs.get(self.active)?.focused;
        let pane = self.panes.get(&id)?;
        pane.chat.clone().filter(|_| pane.shows_chat()).map(|chat| (id, chat))
    }

    /// The Thread with the keyboard and the stop that its limit line offers `Resume at` for, if the line offers it now: the button is there for nothing less (the page's switch is off, nothing
    /// holds the Thread, it is not asked for already, and the agent said when its limit resets).
    pub(super) fn resume_offer(&self, cx: &gpui_kit::App) -> Option<(Entity<ChatView>, ResumeOffer)> {
        let (id, chat) = self.thread_with_the_keyboard()?;
        let offer = chat.read(cx).resume_offer_by(|thread, row, said| self.resume_state_of(id, thread, row, said, cx), cx)?;
        Some((chat, offer))
    }

    /// The press of `Resume when the limit resets`: the line's own press (`ChatView::resume_press`) for the stop that it offers. Where the line offers nothing now (a key that was given to the row,
    /// a stop that was gone on from the moment before) the pane says why, and nothing is asked.
    pub(super) fn resume_when_the_limit_resets(&mut self, cx: &mut Context<Self>) {
        match self.resume_offer(cx) {
            Some((chat, offer)) => chat.update(cx, |chat, cx| chat.press_resume(offer, cx)),
            None => self.say_plain_here(Reason::NoResumeOffered.at(Spot::Notice).to_string(), cx),
        }
    }

    /// What a press of `Compact context` would meet in the Thread with the keyboard now: the tray's own question of that Thread.
    pub(super) fn compact_door(&self, cx: &gpui_kit::App) -> CompactDoor {
        self.thread_with_the_keyboard().map_or(CompactDoor::Nothing, |(_, chat)| chat.read(cx).compact_door(cx))
    }

    /// The row of `Compact context` as the palette lists it: as it is while the tray's button would be answered, quiet with its reason while that button waits.
    pub(super) fn compact_entry(&self, entry: Entry, cx: &gpui_kit::App) -> Entry {
        match self.compact_door(cx) {
            CompactDoor::Waits => Entry::off(entry, Reason::CompactNeedsIdleAgent.at(Spot::Notice)),
            CompactDoor::Ready(_) | CompactDoor::Nothing => entry,
        }
    }

    /// Whether the palette lists `Restart agent`: over the Thread with the keyboard, whether or not its agent can be begun again. The Thread says so in its own words where it cannot, and nothing is
    /// lost (`ChatView::restart_agent`), as the word finds its row at any time.
    pub(super) fn restart_agent_is_listed(&self) -> bool {
        self.thread_with_the_keyboard().is_some()
    }

    /// The press of `Restart agent`: the Thread with the keyboard begins its agent again as `/restart` and the pill of a Thread that lost its server do, by the one path (`ChatView::restart_agent`).
    pub(super) fn restart_the_agent(&mut self, cx: &mut Context<Self>) {
        if let Some((_, chat)) = self.thread_with_the_keyboard() {
            chat.update(cx, |chat, cx| chat.restart_agent(cx));
        }
    }

    /// The press of `Compact context`: the tray's own press for the Thread with the keyboard (the agent is told `/compact`, or `/compress`). Where the tray's button would not be answered, or there is no
    /// agent that has the command, the pane says why and nothing is sent.
    pub(super) fn compact_the_context(&mut self, cx: &mut Context<Self>) {
        let door = match self.thread_with_the_keyboard() {
            Some((_, chat)) => chat.update(cx, |chat, cx| chat.compact_by_name(cx)),
            None => CompactDoor::Nothing,
        };
        let why = match door {
            CompactDoor::Ready(_) => return,
            CompactDoor::Waits => Reason::CompactNeedsIdleAgent,
            CompactDoor::Nothing => Reason::NoAgentToCompact,
        };
        self.say_plain_here(why.at(Spot::Notice).to_string(), cx);
    }
}
