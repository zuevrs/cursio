//! The ring of work (`work_ring`): which states are told by it, in the one function that says it (`rings`, `Status::is_ring`). The corner of a rail tile, the head of the card beside it and the foot of a
//! card on the Board ask that function, so that an agent at work is one drawing in the three places. These are the rules of the choice, not of what the ring looks like.

use super::*;
use crate::rail::Look;

#[test]
fn only_an_agent_at_work_is_told_by_the_ring_and_every_other_state_keeps_its_own_sign() {
    for look in [Look::Working, Look::Waiting, Look::Error, Look::Done, Look::Idle] {
        assert_eq!(rings(look), look == Look::Working, "{look:?}");
    }
    for status in [Status::Needs, Status::Failed, Status::Limit, Status::Unseen, Status::Working] {
        assert_eq!(status.is_ring(), status == Status::Working, "{status:?}");
    }
}

#[test]
fn the_look_and_the_mark_of_a_state_agree_on_the_ring_whether_or_not_its_finish_was_seen() {
    for look in [Look::Working, Look::Waiting, Look::Error, Look::Done, Look::Idle] {
        for unseen in [false, true] {
            assert_eq!(Status::of(look, unseen).is_some_and(Status::is_ring), rings(look), "{look:?}, finish unseen: {unseen}");
        }
    }
}
