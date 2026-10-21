//! Stop on a card (`stop.rs`): how a press stands, what the card says while it is waited for, and which panes it goes to. No window is made:
//! the clock is a value that a test moves by hand, so that nothing here sleeps.

use super::*;

/// `millis` after `base`.
fn after(base: Instant, millis: u64) -> Instant {
    base + Duration::from_millis(millis)
}

#[test]
fn a_press_is_waited_for_four_seconds_and_then_the_card_says_the_agent_did_not_stop() {
    let t = Instant::now();
    let pressed = StopState::Idle.pressed(t);
    assert_eq!(pressed, StopState::Stopping { since: t });
    assert!(pressed.waits(), "the button is dimmed while the agent is waited for");
    // Still at work 3.999 s after: still waited for. At 4 s: it did not stop, and the line stays until 8 s after that.
    assert_eq!(pressed.looked(after(t, 3_999), true), pressed);
    let missed = pressed.looked(after(t, 4_000), true);
    assert_eq!(missed, StopState::DidNotStop { until: after(t, 12_000) });
    assert!(!missed.waits(), "the buttons of the card are live again");
}

#[test]
fn the_line_that_says_it_did_not_stop_stays_eight_seconds_and_goes_by_the_clock() {
    let t = Instant::now();
    let missed = StopState::DidNotStop { until: after(t, 12_000) };
    assert_eq!(missed.looked(after(t, 11_999), true), missed);
    assert_eq!(missed.line(after(t, 11_999)), Some(Line { words: NOT_STOPPED, amber: true }));
    // It ends at 12 s: the line is gone in the frame that follows, whether or not anything looked.
    assert_eq!(missed.line(after(t, 12_000)), None);
    assert_eq!(missed.looked(after(t, 12_000), true), StopState::Idle);
    // A look that comes late, after both the wait and the line (a window that was not drawn for a while), does not stop at the middle.
    assert_eq!(StopState::Stopping { since: t }.looked(after(t, 13_000), true), StopState::Idle);
}

#[test]
fn an_agent_that_stopped_ends_the_stop_whichever_line_the_card_had() {
    let t = Instant::now();
    for state in [StopState::Idle, StopState::Stopping { since: t }, StopState::DidNotStop { until: after(t, 12_000) }] {
        assert_eq!(state.looked(after(t, 500), false), StopState::Idle, "{state:?}");
        assert_eq!(state.looked(after(t, 6_000), false), StopState::Idle, "{state:?}");
    }
}

#[test]
fn a_second_press_while_one_is_waited_for_changes_nothing_and_one_after_a_miss_begins_again() {
    let t = Instant::now();
    let pressed = StopState::Idle.pressed(t);
    assert_eq!(pressed.pressed(after(t, 1_000)), pressed, "a second Esc is an act of the agent's own: it is not sent");
    let missed = pressed.looked(after(t, 4_000), true);
    assert_eq!(missed.pressed(after(t, 5_000)), StopState::Stopping { since: after(t, 5_000) }, "after a miss the person may try again");
}

#[test]
fn the_card_says_stopping_in_plain_words_and_the_miss_in_the_colour_of_a_warning() {
    let t = Instant::now();
    assert_eq!(StopState::Idle.line(t), None);
    assert_eq!(StopState::Stopping { since: t }.line(after(t, 2_000)), Some(Line { words: "Stopping\u{2026}", amber: false }));
    let miss = StopState::DidNotStop { until: after(t, 12_000) }.line(after(t, 5_000)).expect("the line is up");
    assert_eq!((miss.words, miss.amber), ("It did not stop. Open it to stop it yourself.", true));
    // The waiting is the button's word as well: one word for one state.
    assert_eq!(Act::Stop.reading(), STOPPING);
}

#[test]
fn a_look_at_the_panes_follows_the_stop_through_its_states() {
    let t = Instant::now();
    let working = [(7, rail::Look::Working)];
    assert_eq!(after_look(StopState::Stopping { since: t }, after(t, 1_000), &working), StopState::Stopping { since: t });
    assert_eq!(after_look(StopState::Stopping { since: t }, after(t, 4_000), &working), StopState::DidNotStop { until: after(t, 12_000) });
    // The agent says that it is done, or asks, or failed: it does not work, and the wait is over.
    for look in [rail::Look::Done, rail::Look::Waiting, rail::Look::Error, rail::Look::Idle] {
        assert_eq!(after_look(StopState::Stopping { since: t }, after(t, 1_000), &[(7, look)]), StopState::Idle, "{look:?}");
    }
    assert_eq!(after_look(StopState::Stopping { since: t }, after(t, 1_000), &[]), StopState::Idle, "a pane that is gone is not waited for");
}

#[test]
fn stop_goes_to_a_pane_that_works_and_to_none_that_does_not() {
    let member = |pane, look| Member { pane, look, began_by: None };
    assert_eq!(targets(&[member(1, rail::Look::Working)]), vec![1]);
    assert_eq!(targets(&[member(1, rail::Look::Done), member(2, rail::Look::Working)]), vec![2]);
    // Every pane of the card that works, in the card's order, and none that does not.
    let pair = [member(4, rail::Look::Working), member(5, rail::Look::Done), member(6, rail::Look::Working), member(7, rail::Look::Waiting)];
    assert_eq!(targets(&pair), vec![4, 6]);
    assert!(targets(&[member(1, rail::Look::Waiting), member(2, rail::Look::Error), member(3, rail::Look::Idle)]).is_empty());
    assert!(targets(&[]).is_empty());
}

#[test]
fn a_pane_has_stopped_when_its_agent_ended_its_turn_or_went_quiet_and_not_when_it_asks_or_failed() {
    use rail::Look::{Done, Error, Idle, Waiting, Working};
    assert_eq!(stopped(&[(1, Done), (2, Idle), (3, Working), (4, Waiting), (5, Error)]), vec![1, 2]);
    assert!(stopped(&[(3, Working), (4, Waiting), (5, Error)]).is_empty());
    assert!(stopped(&[]).is_empty());
}

#[test]
fn a_managers_card_stops_the_manager_and_not_the_helpers_that_stand_beside_it() {
    use rail::Look::{Done, Working};
    let (manager, beside, alone) = (Member { pane: 1, look: Working, began_by: None }, Member { pane: 2, look: Working, began_by: Some(1) }, Member { pane: 3, look: Working, began_by: None });
    assert_eq!(targets(&[manager, beside]), vec![1], "the Manager is stopped and the helper beside it, which is not the card's own, is not");
    // A helper in a tab of its own is the whole of its card: its parent is in another tab.
    assert_eq!(targets(&[Member { began_by: Some(1), ..beside }]), vec![2]);
    // Two panes that a person opened side by side are both the card's.
    assert_eq!(targets(&[manager, alone]), vec![1, 3]);
    // A Manager that is not at work leaves nothing to stop in a card whose only pane at work is a helper beside it.
    assert!(targets(&[Member { look: Done, ..manager }, beside]).is_empty());
}
