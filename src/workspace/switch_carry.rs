//! What a press of the switch carried of the earlier messages, in the words of the timeline (his A1137e, «я хочу по всем агентам рабочее»).
//!
//! A row of `to_thread` or `to_terminal` in the file of starts says whether the earlier messages of the form that was left came along (`carried`) and why (`why`, one of
//! `switch_timeline::Why`), so that a press that did not take them along is found in the file by the person who met it, with the true reason, and not guessed from the marks. This is the one place that
//! says which reason a press found: at the press, from what `back_of` made of it (`at_press`); where the agent is asked after the press, from what it answered (`after_lookup`, called where
//! `lookup_switched_session` ends); and for Cursor Agent, from what the copy between its two stores did (`cursor_bridge::carried_by`). The last word said stays (`Clock::carried`).

use crate::sessions::Back;
use crate::switch_timeline::{Carried, Why};

/// What the press itself knows. `back` is what the switch goes back to; `used` is whether the form that was left had something to lose (a Thread that was asked something, a screen that sent a
/// line); `rival` is whether another screen of the agent stands in the folder with no session named, so that what the agent or its files say cannot tell whose messages are whose; `looked` is
/// whether the files or the agent could be looked into at all (a computer far away keeps its own, and a pane with no folder has none to look in).
pub(super) fn at_press(back: &Back, used: bool, rival: bool, looked: bool) -> (Carried, Why) {
    if back.session().is_some() {
        return (Carried::Yes, Why::Found);
    }
    // Nothing was said in the form that was left: there is nothing to go back to, and nothing is lost.
    if !used {
        return (Carried::Nothing, Why::NothingAsked);
    }
    if rival {
        return (Carried::No, Why::Rival);
    }
    if !looked {
        return (Carried::No, Why::Other);
    }
    (Carried::No, Why::FileMissing)
}

/// What the agent said when it was asked, after the press, which messages the screen had (`lookup_switched_session`): `found` is whether it named a conversation of the screen's, `unanswered`
/// whether it ended or ran out of time without saying, and `used` whether the screen sent a line. None where the press said all there is: a screen that nothing was sent into is a plain new Thread,
/// and there was nothing to find.
pub(super) fn after_lookup(found: bool, unanswered: bool, used: bool) -> Option<(Carried, Why)> {
    match (found, used, unanswered) {
        (true, _, _) => Some((Carried::Yes, Why::Found)),
        (false, false, _) => None,
        (false, true, true) => Some((Carried::No, Why::NoAnswerInTime)),
        (false, true, false) => Some((Carried::No, Why::AgentSaidNone)),
    }
}
