//! What the wheel over the list of vertical tabs walks (`tabs_wheel`, b1850 B3), as numbers: a notch of a wheel is a tab, a trackpad's travel is a tab for each `PER_TAB` points
//! with what is left kept until the fingers lift, the system's momentum after that walks nothing, and the walk stops at the ends of the list instead of coming round.

use super::swipe::Phase;
use super::wheel::{PER_TAB, Wheel, neighbour};

#[test]
fn a_notch_of_a_wheel_is_one_tab_and_the_content_going_up_walks_forward() {
    let mut wheel = Wheel::default();
    // A wheel turned so that the list would scroll down (the content goes up, a negative number) goes to the next tab.
    assert_eq!(wheel.hear(-1.0, false, Phase::Moved), 1);
    assert_eq!(wheel.hear(1.0, false, Phase::Moved), -1);
    // Three notches in one event are three tabs, and half a notch is none until the other half comes.
    assert_eq!(wheel.hear(-3.0, false, Phase::Moved), 3);
    assert_eq!(wheel.hear(-0.5, false, Phase::Moved), 0);
    assert_eq!(wheel.hear(-0.5, false, Phase::Moved), 1);
}

#[test]
fn a_trackpad_walks_a_tab_for_each_stretch_of_its_travel_and_keeps_the_rest_until_the_fingers_lift() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.hear(-15.0, true, Phase::Started), 0);
    assert_eq!(wheel.hear(-15.0, true, Phase::Moved), 0);
    assert_eq!(wheel.hear(-11.0, true, Phase::Moved), 1, "41 points are a stretch and one over");
    // What is over the stretch stays (a point), so the next stretch is shorter by it.
    assert_eq!(wheel.hear(-(PER_TAB - 0.5), true, Phase::Moved), 1);
    // The fingers lift with nearly a tab carried: it is dropped, and the next gesture begins from nothing.
    assert_eq!(wheel.hear(-(PER_TAB - 2.0), true, Phase::Moved), 0);
    assert_eq!(wheel.hear(0.0, true, Phase::Ended), 0);
    assert_eq!(wheel.hear(-3.0, true, Phase::Started), 0);
    assert_eq!(wheel.hear(-3.0, true, Phase::Moved), 0, "six points of a new gesture are not a tab: what was carried before is gone");
}

#[test]
fn the_other_way_walks_back_and_a_turn_inside_a_gesture_pays_back_what_was_carried() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.hear(2.0 * PER_TAB, true, Phase::Started), -2);
    assert_eq!(wheel.hear(-PER_TAB / 2.0, true, Phase::Moved), 0);
    assert_eq!(wheel.hear(PER_TAB * 0.75, true, Phase::Moved), 0, "a quarter of a tab back is not a tab");
    assert_eq!(wheel.hear(PER_TAB * 0.75, true, Phase::Moved), -1);
}

#[test]
fn the_momentum_after_the_fingers_lift_and_a_gesture_that_began_elsewhere_walk_nothing() {
    let mut wheel = Wheel::default();
    // A gesture that was under way when the pointer came onto the list is heard from the next one that begins.
    for _ in 0..5 {
        assert_eq!(wheel.hear(-PER_TAB, true, Phase::Moved), 0);
    }
    assert_eq!(wheel.hear(-PER_TAB, true, Phase::Started), 1);
    assert_eq!(wheel.hear(-PER_TAB, true, Phase::Moved), 1);
    assert_eq!(wheel.hear(0.0, true, Phase::Ended), 0);
    // The system's momentum comes as moves with no gesture under way.
    for _ in 0..8 {
        assert_eq!(wheel.hear(-PER_TAB, true, Phase::Moved), 0, "momentum");
    }
}

#[test]
fn a_gesture_that_is_let_go_of_drops_what_it_carried_and_has_to_begin_again() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.hear(-PER_TAB / 2.0, true, Phase::Started), 0);
    wheel.forget();
    assert_eq!(wheel.hear(-PER_TAB, true, Phase::Moved), 0, "the fingers' coming down was forgotten with it");
    assert_eq!(wheel.hear(-PER_TAB, true, Phase::Started), 1);
}

#[test]
fn the_walk_stops_at_the_ends_and_does_not_come_round() {
    let tabs = [4usize, 9, 2, 7];
    assert_eq!(neighbour(&tabs, 9, 1), Some(2));
    assert_eq!(neighbour(&tabs, 9, -1), Some(4));
    assert_eq!(neighbour(&tabs, 7, 1), None, "past the last tab there is none: a long scroll does not go on to the first");
    assert_eq!(neighbour(&tabs, 4, -1), None);
    assert_eq!(neighbour(&tabs, 4, 3), Some(7));
    assert_eq!(neighbour(&tabs, 4, 4), None);
    assert_eq!(neighbour(&tabs, 4, isize::MIN), None);
    assert_eq!(neighbour(&tabs, 7, isize::MAX), None);
}

#[test]
fn a_tab_in_front_that_the_list_leaves_out_is_walked_from_the_end_that_the_way_asks_for() {
    let tabs = [4usize, 9, 2];
    assert_eq!(neighbour(&tabs, 100, 1), Some(4));
    assert_eq!(neighbour(&tabs, 100, -1), Some(2));
    assert_eq!(neighbour::<usize>(&[], 100, 1), None);
}
