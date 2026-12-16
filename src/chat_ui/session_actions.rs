//! What the session of this Thread can do (`vendors::session_actions`), for the paths of the window that ask it at the moment they act.
//!
//! The keys of the field read the one thing they need from the log at every frame (`ChatLog::steering`, `send_ways`). A path that acts once and must not act on what was true a moment ago
//! asks for the whole view here: a spoken turn at the moment it is handed to the Thread, and whoever else asks the Thread what it can do (an assistant, a menu). The view is made from
//! what the log holds when it is asked, so it is never older than the last thing the program told, and nothing is kept of it.

use super::*;
use crate::vendors::session_actions::ways::{Want, Way};
use crate::vendors::session_actions::{Block, SessionActions};
use crate::voice::turns::Refusal;

impl ChatView {
    /// What the session of this Thread can do now, or none for a pane that is a terminal screen. `account_moved` is what the window that looks at the store of accounts says of it
    /// (`Workspace::account_moved`): the view does not read the disk, so a caller that has not looked says no.
    pub(crate) fn session_actions(&self, account_moved: bool, cx: &App) -> Option<SessionActions> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let live = log.live(terminal.takes_a_line_now(), self.stopping(cx), account_moved);
        Some(log.session_actions(log.target(self.machine.as_deref().unwrap_or_default(), terminal.restarts()), live))
    }

    /// Why the session of this Thread does not take words that a person said aloud as its next turn now, where the way of the typed message differs from that: none where they go as a
    /// turn of their own. The other reasons are `verdict`'s, which is asked first.
    pub(super) fn session_refusal(&self, account_moved: bool, cx: &App) -> Option<Refusal> {
        let view = self.session_actions(account_moved, cx)?;
        refusal_of(view.way(Want::Send))
    }
}

/// What a way of sending that is not a turn of its own comes to for a spoken message, in the words of the refusals that a conversation already has. A spoken message is only ever handed
/// over as a turn of its own to the session that it was said in: it is never queued, put into a turn that is at work, kept for an agent that is not up, or sent to the new session that an
/// account that moved would begin.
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
        // A spoken message never goes into a turn that is at work, and never stops one.
        for way in [Way::AfterTurn, Way::IntoTurn, Way::StopsThenSends] {
            assert_eq!(refusal_of(way), Some(Refusal::Busy), "{way:?}");
        }
    }
}
