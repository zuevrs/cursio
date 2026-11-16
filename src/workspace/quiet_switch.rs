//! A switch of agent that does not speak at once (`fix176_thread_across_agents`, t7).
//!
//! The pointer to the hand-off brief used to be said to the new agent the moment it came up: the Thread showed its card and then the new agent's first
//! turn ("I'll read the handoff first ..."), before the person had said a word to it. When the last turn of the old agent ended as a turn ends and
//! nothing waits in the field, there is nothing to answer yet, so the pointer waits and goes as the first part of the person's next message
//! (`handoff::quiet_prelude`, taken by `chat_restart::take_prelude`, and cut in two again where it is told, `ChatLog::apply`). A turn that was cut (a
//! limit, an error, a stop), words that were typed and not sent, and messages that wait keep the old way, and `handoff_starts_at_once = true` brings it
//! back for every switch.

use super::*;
use crate::chat::{ChatLog, How, Item};

/// Whether the pointer waits for the person's next message, given the Thread as it stands and whether anything is waiting to be said in its field.
pub(crate) fn waits_for_the_person(log: &ChatLog, unsent: bool) -> bool {
    !unsent && !log.over && ended_well(log)
}

/// The last turn ended as a turn ends. A Thread that has nothing, and one whose last word is a message that was not answered or a call that never
/// ended, was cut. What is said last by the agent with no end told (a session that was read back from its file has no footers) is the end of it.
fn ended_well(log: &ChatLog) -> bool {
    let last = log.items.iter().rev().find(|item| !matches!(item, Item::Checkpoint { .. } | Item::Undone { .. } | Item::RunEnded { .. } | Item::Git(_) | Item::Note { bad: false, .. }));
    match last {
        Some(Item::Footer { how, .. }) => *how == How::Fine,
        Some(Item::Said(_)) => true,
        _ => false,
    }
}

impl Workspace {
    /// Whether the switch of the Thread in `pane` leaves the pointer to the person's next message: the key is off, the last turn ended well, and
    /// nothing waits (words in the field, files, messages held for an agent that was not up).
    pub(super) fn switch_is_quiet(&self, pane: PaneId, cx: &gpui_kit::App) -> bool {
        if self.config.handoff_starts_at_once {
            return false;
        }
        let Some(held) = self.panes.get(&pane) else { return false };
        let unsent = held.chat.as_ref().is_some_and(|chat| {
            let carry = chat.read(cx).carry_over(cx);
            !carry.0.trim().is_empty() || !carry.2.is_empty() || !carry.4.is_empty()
        });
        held.terminal.read(cx).chat().is_some_and(|log| waits_for_the_person(log, unsent))
    }
}
