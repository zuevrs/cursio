//! What the session of this Thread can do (`vendors::session_actions`), for the paths of the window that ask it at the moment they act.
//!
//! The keys of the field read the one thing they need from the log at every frame (`ChatLog::steering`, `send_ways`). A path that acts once and must not act on what was true a moment ago
//! asks for the whole view here: a spoken turn at the moment it is handed to the Thread, and whoever else asks the Thread what it can do (an assistant, a menu). The view is made from
//! what the log holds when it is asked, so it is never older than the last thing the program told, and nothing is kept of it.

use super::*;
use crate::vendors::session_actions::ways::{Message, Want, Way};
use crate::vendors::session_actions::{Block, SessionActions};
use crate::voice::turns::{AtWork, Delivery, Refusal};

pub(super) type MenuTarget = (crate::vendors::session_actions::Target, String);

impl ChatView {
    /// Capture the same target as the send path, even for an idle or offline
    /// Thread. A restore in progress cannot identify the destination yet.
    pub(super) fn menu_origin(&self, cx: &App) -> Option<(u64, MenuTarget)> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        if log.awaiting_declaration {
            return None;
        }
        let target = log.target(self.machine.as_deref().unwrap_or_default(), terminal.restarts());
        Some((self.terminal.entity_id().as_u64(), (target, log.who.clone())))
    }


    /// What the session of this Thread can do now, or none for a pane that is a terminal screen. `account_moved` is what the window that looks at the store of accounts says of it
    /// (`Workspace::account_moved`): the view does not read the disk, so a caller that has not looked says no.
    pub(crate) fn session_actions(&self, account_moved: bool, cx: &App) -> Option<SessionActions> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let live = log.live(terminal.takes_a_line_now(), self.stopping(cx), account_moved);
        Some(log.session_actions(log.target(self.machine.as_deref().unwrap_or_default(), terminal.restarts()), live))
    }

    /// Where a message may go beside a turn that is at work, as the session says it now: asked for the offers of the strip, and for nothing else. Neither is true while no turn is at work,
    /// where there is nothing to be beside.
    pub(super) fn voice_at_work(&self, account_moved: bool, cx: &App) -> AtWork {
        let Some(view) = self.session_actions(account_moved, cx) else { return AtWork::default() };
        AtWork { queues: view.way(Want::Send) == Way::AfterTurn, steers: view.way(Want::Steer(Message::default())) == Way::IntoTurn }
    }
}

/// How words that were said go, by the place that the person asked for, as the session says it at this moment: a free session takes them as a turn of their own whatever was asked, a turn at
/// work takes them behind it where they were asked to wait, and into it where they were asked to steer and the session confirmed that it takes a message there. A place that the session did
/// not confirm is refused as busy (it is never swapped for the other), and what stops every way is refused for its own reason.
pub(super) fn way_of_saying(view: &SessionActions, words: &str, delivery: Delivery) -> Result<Delivery, Refusal> {
    let want = match delivery {
        Delivery::Turn | Delivery::Queue => Want::Send,
        Delivery::Steer => Want::Steer(Message { files: false, slash: crate::voice::turns::is_command_like(words) }),
    };
    match (delivery, view.way(want)) {
        (_, Way::NewTurn) => Ok(Delivery::Turn),
        (Delivery::Queue, Way::AfterTurn) => Ok(Delivery::Queue),
        (Delivery::Steer, Way::IntoTurn) => Ok(Delivery::Steer),
        (_, way) => Err(refusal_of(way).unwrap_or(Refusal::Busy)),
    }
}

/// What a way of sending that is not a turn of its own comes to for a spoken message, in the words of the refusals that a conversation already has. A spoken message is handed over as a turn
/// of its own to the session that it was said in, and is never kept for an agent that is not up or sent to the new session that an account that moved would begin. Beside a turn that is at
/// work it goes only where the person pressed for it (`way_of_saying`), never by itself and never in a way that stops the turn.
fn refusal_of(way: Way) -> Option<Refusal> {
    match way {
        Way::NewTurn => None,
        Way::InNewSession => Some(Refusal::Target),
        Way::Refused(Block::NoAgent) => Some(Refusal::NoText),
        Way::Refused(Block::Line) => Some(Refusal::LinkDown),
        Way::Refused(_) | Way::WhenUp => Some(Refusal::NotReady),
        // A turn is at work: the words would wait behind it, or go into it, or stop it.
        _ => Some(Refusal::Busy),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_way_that_hands_the_words_to_the_session_as_a_turn_of_its_own_is_not_refused() {
        assert_eq!(refusal_of(Way::NewTurn), None);
        // A session that the account would replace is not the Thread that the conversation is with.
        assert_eq!(refusal_of(Way::InNewSession), Some(Refusal::Target));
        assert_eq!(refusal_of(Way::Refused(Block::Line)), Some(Refusal::LinkDown));
        assert_eq!(refusal_of(Way::Refused(Block::NoAgent)), Some(Refusal::NoText));
        for way in [Way::Refused(Block::Over), Way::WhenUp] {
            assert_eq!(refusal_of(way), Some(Refusal::NotReady), "{way:?}");
        }
        // As a turn of its own, a spoken message never goes behind or into a turn that is at work, and never stops one.
        for way in [Way::AfterTurn, Way::IntoTurn, Way::StopsThenSends] {
            assert_eq!(refusal_of(way), Some(Refusal::Busy), "{way:?}");
        }
    }
}
