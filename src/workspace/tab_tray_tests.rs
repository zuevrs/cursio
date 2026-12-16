//! What the tray of a stack does with the pointer and the keys (`tab_tray.rs`): when it opens, when it goes, and what stands in it.

use super::tab_tray::{Next, Open, Spot, Tray, name_of, stepped};

/// A tray with its pointer on the stack of tab 1 for the whole rest, and open.
fn opened() -> Tray {
    let mut tray = Tray::default();
    let Next::OpenIn(epoch) = tray.pointer(1, Spot::Stack, true) else { panic!("a pointer that arrives is a rest that may open") };
    assert!(tray.settle_open(epoch));
    tray
}

#[test]
fn a_rest_on_the_stack_opens_the_tray_when_its_time_comes() {
    let mut tray = Tray::default();
    let next = tray.pointer(1, Spot::Stack, true);
    let Next::OpenIn(epoch) = next else { panic!("expected a rest to wait for, got {next:?}") };
    assert!(!tray.is_open(), "it does not open before its time");
    assert!(tray.wanted(1), "the chip keeps quiet from the moment the pointer is on the stack");
    assert!(tray.settle_open(epoch));
    assert!(tray.is_open());
}

#[test]
fn a_pointer_that_left_before_the_time_opens_nothing() {
    let mut tray = Tray::default();
    let Next::OpenIn(epoch) = tray.pointer(1, Spot::Stack, true) else { panic!("rest") };
    assert_eq!(tray.pointer(1, Spot::Stack, false), Next::Draw);
    assert!(!tray.settle_open(epoch), "the time of a rest that is over opens nothing");
    assert!(!tray.is_open());
    assert!(!tray.wanted(1), "the chip may speak again");
}

#[test]
fn a_second_rest_does_not_open_on_the_time_of_the_first() {
    let mut tray = Tray::default();
    let Next::OpenIn(first) = tray.pointer(1, Spot::Stack, true) else { panic!("rest") };
    tray.pointer(1, Spot::Stack, false);
    let Next::OpenIn(second) = tray.pointer(1, Spot::Stack, true) else { panic!("rest") };
    assert!(!tray.settle_open(first));
    assert!(tray.settle_open(second));
}

#[test]
fn the_step_from_the_stack_to_the_tray_keeps_it_whichever_event_comes_first() {
    for tray_first in [false, true] {
        let mut tray = opened();
        let mut next = Next::Nothing;
        if tray_first {
            assert_eq!(tray.pointer(1, Spot::Tray, true), Next::Nothing, "already on the tab: nothing to do");
            next = tray.pointer(1, Spot::Stack, false);
        } else if let Next::CloseIn(epoch) = tray.pointer(1, Spot::Stack, false) {
            assert_eq!(tray.pointer(1, Spot::Tray, true), Next::Draw, "the pointer is back on the tab");
            assert!(!tray.settle_close(epoch), "the time to go of a pointer that came back does nothing");
        }
        assert_eq!(next, Next::Nothing, "the pointer is still on the tray");
        assert!(tray.is_open());
        assert!(tray.wanted(1));
    }
}

#[test]
fn a_pointer_that_has_gone_closes_the_tray_after_the_grace_and_not_before() {
    let mut tray = opened();
    let Next::CloseIn(epoch) = tray.pointer(1, Spot::Stack, false) else { panic!("the pointer left an open tray") };
    assert!(tray.is_open(), "it waits for the grace");
    assert!(tray.wanted(1), "and the chip keeps quiet while it does");
    assert!(tray.settle_close(epoch));
    assert!(!tray.is_open());
    assert!(!tray.wanted(1));
}

#[test]
fn a_pointer_that_comes_back_within_the_grace_keeps_the_tray() {
    let mut tray = opened();
    let Next::CloseIn(epoch) = tray.pointer(1, Spot::Stack, false) else { panic!("left") };
    assert_eq!(tray.pointer(1, Spot::Stack, true), Next::Draw);
    assert!(!tray.settle_close(epoch));
    assert!(tray.is_open());
}

#[test]
fn the_tray_of_one_stack_is_not_the_tray_of_the_next() {
    let mut tray = opened();
    tray.pointer(1, Spot::Stack, false);
    let next = tray.pointer(2, Spot::Stack, true);
    assert!(matches!(next, Next::OpenIn(_)), "the second stack has a rest of its own, got {next:?}");
    assert!(!tray.is_open(), "what was open for the first is gone");
    assert!(tray.wanted(2) && !tray.wanted(1));
}

#[test]
fn putting_it_away_stops_the_rest_on_its_way_and_it_stays_away_while_the_pointer_does() {
    let mut tray = Tray::default();
    let Next::OpenIn(epoch) = tray.pointer(1, Spot::Stack, true) else { panic!("rest") };
    // A quick press on a card: the tray that was on its way is not wanted.
    tray.close();
    assert!(!tray.settle_open(epoch));
    assert!(!tray.is_open());
    // Escape on an open one; the pointer does not move, so nothing opens it again.
    let mut tray = opened();
    assert!(tray.close());
    assert!(!tray.is_open());
    assert_eq!(tray.pointer(1, Spot::Stack, true), Next::Nothing);
    assert!(!tray.is_open());
}

#[test]
fn a_tray_that_goes_while_the_pointer_is_on_it_leaves_nothing_behind_that_stops_the_next_one() {
    let mut tray = opened();
    tray.pointer(1, Spot::Tray, true);
    tray.pointer(1, Spot::Stack, false);
    // Escape with the pointer on the tray: the box is gone and will never say that the pointer left it.
    assert!(tray.close());
    let next = tray.pointer(1, Spot::Stack, true);
    assert!(matches!(next, Next::OpenIn(_)), "the pointer comes back to the stack and a rest begins as it does at any time, got {next:?}");
}

#[test]
fn the_pointer_that_enters_another_stack_is_no_longer_on_the_first_whatever_it_said() {
    let mut tray = opened();
    tray.pointer(1, Spot::Tray, true);
    let next = tray.pointer(2, Spot::Stack, true);
    assert!(matches!(next, Next::OpenIn(_)), "the second stack has a rest of its own, got {next:?}");
    assert!(tray.wanted(2) && !tray.wanted(1) && !tray.is_open());
}

#[test]
fn a_tray_is_put_away_when_the_panes_of_its_tab_are_not_the_ones_it_opened_for() {
    let mut tray = opened();
    assert_eq!(tray.shown(1, &[4, 5, 6]), Some(None), "its first frame says what it stands for");
    assert_eq!(tray.shown(1, &[6, 4, 5]), Some(None), "a pane brought to the front changes the order and not the panes");
    assert_eq!(tray.shown(2, &[4, 5, 6]), None, "it is not the tray of another tab");
    assert!(tray.is_open());
    assert_eq!(tray.shown(1, &[4, 5]), None, "a pane went");
    assert!(!tray.is_open());
    let mut tray = opened();
    tray.shown(1, &[4, 5]);
    assert_eq!(tray.shown(1, &[4, 5, 6]), None, "a pane came");
    assert!(!tray.is_open());
}

#[test]
fn a_tray_whose_stack_a_frame_did_not_build_goes_with_that_frame_and_holds_no_keys_before() {
    let mut tray = opened();
    assert!(!tray.is_live(), "it has not been drawn yet: the keys are not its");
    tray.frame_begins();
    assert_eq!(tray.shown(1, &[4, 5]), Some(None));
    tray.frame_ends();
    assert!(tray.is_live(), "a frame that drew it keeps it");
    // The tab went, or its chip is not in the strip now: the frame builds no stack for it.
    tray.frame_begins();
    assert!(!tray.is_live(), "until the frame has drawn it again it is not known to be there");
    tray.frame_ends();
    assert!(!tray.is_open() && !tray.is_live());
    // Nothing is open: a frame changes nothing.
    tray.frame_begins();
    tray.frame_ends();
    assert!(!tray.is_open());
}

#[test]
fn the_keys_go_round_the_targets_and_stand_on_one_that_is_there() {
    let order = [10, 11, 12];
    assert_eq!(stepped(&order, None, true), Some(10));
    assert_eq!(stepped(&order, None, false), Some(12));
    assert_eq!(stepped(&order, Some(10), true), Some(11));
    assert_eq!(stepped(&order, Some(12), true), Some(10), "after the last is the first");
    assert_eq!(stepped(&order, Some(10), false), Some(12), "before the first is the last");
    assert_eq!(stepped(&order, Some(99), true), Some(10), "a pane that is not there is no place to step from");
    assert_eq!(stepped(&[], None, true), None);

    let mut tray = opened();
    tray.shown(1, &order);
    assert_eq!(tray.chosen(), None, "Enter takes nothing before the keys are on a target");
    tray.step(true);
    tray.step(true);
    assert_eq!(tray.chosen(), Some((1, 11)));
    // The pointer takes the lead: what the keys stood on is let go, so that one target is lit and not two.
    assert!(tray.unpick());
    assert_eq!(tray.chosen(), None);
    assert!(!tray.unpick());
    // A pane that went is not stood on any more.
    tray.step(false);
    assert_eq!(tray.chosen(), Some((1, 12)));
    assert_eq!(tray.shown(1, &[10, 11]), None);
    assert_eq!(tray.chosen(), None);
}

#[test]
fn a_target_says_the_name_of_its_agent_and_not_how_it_stands() {
    assert_eq!(name_of("Claude \u{b7} Working: reading the tests"), "Claude");
    assert_eq!(name_of("Terminal"), "Terminal");
    assert_eq!(name_of(""), "");
    assert_eq!(Open::default().pick, None);
}
