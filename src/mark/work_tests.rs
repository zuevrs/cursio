//! Which states are told by the sign of work (`work_motion`) in the places that have the look of an agent and not its mark: the head of a rail card and the foot of a card on the Board ask `works`, so that
//! an agent at work is one drawing there and at the corner of its tile. These are the rules of the choice, not of what the sign looks like.

use super::*;
use crate::rail::Look;

#[test]
fn only_an_agent_at_work_is_told_by_the_sign_and_every_other_state_keeps_its_own_dot() {
    for look in [Look::Working, Look::Waiting, Look::Error, Look::Done, Look::Idle] {
        assert_eq!(works(look), look == Look::Working, "{look:?}");
    }
}

#[test]
fn the_look_and_the_mark_of_a_state_agree_on_work_whether_or_not_its_finish_was_seen() {
    for look in [Look::Working, Look::Waiting, Look::Error, Look::Done, Look::Idle] {
        for unseen in [false, true] {
            assert_eq!(Status::of(look, unseen) == Some(Status::Working), works(look), "{look:?}, finish unseen: {unseen}");
        }
    }
}
