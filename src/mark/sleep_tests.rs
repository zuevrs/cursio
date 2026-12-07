//! What a tab says of sleep from what its panes say (`Sleep::of_panes`): the rule is logic, so a table holds it; how the mark looks is not pinned.

use super::{Rest, Sleep};

fn tab(panes: &[Rest]) -> Option<Sleep> {
    Sleep::of_panes(panes.iter().copied())
}

#[test]
fn a_tab_with_one_pane_says_what_the_pane_says() {
    assert_eq!(tab(&[Rest::Asleep]), Some(Sleep::Asleep));
    assert_eq!(tab(&[Rest::Waking]), Some(Sleep::Waking));
    assert_eq!(tab(&[Rest::Up]), None);
    assert_eq!(tab(&[Rest::Plain]), None);
}

#[test]
fn a_tab_with_no_pane_that_can_sleep_is_awake() {
    assert_eq!(tab(&[]), None, "a tab that has no panes at all says nothing");
    assert_eq!(tab(&[Rest::Plain, Rest::Plain]), None, "two shells at their prompts are not asleep");
}

#[test]
fn one_pane_that_is_up_keeps_the_whole_tab_awake_whatever_order_they_come_in() {
    assert_eq!(tab(&[Rest::Asleep, Rest::Up]), None);
    assert_eq!(tab(&[Rest::Up, Rest::Asleep]), None);
    assert_eq!(tab(&[Rest::Asleep, Rest::Asleep, Rest::Up, Rest::Asleep]), None);
    assert_eq!(tab(&[Rest::Waking, Rest::Up]), None, "a tab with an agent at work is not on its way to anything");
}

#[test]
fn a_plain_pane_beside_a_pane_that_sleeps_does_not_wake_the_tab() {
    assert_eq!(tab(&[Rest::Asleep, Rest::Plain]), Some(Sleep::Asleep), "a Thread that sleeps and a shell at its prompt: the Thread is what the tab is for");
    assert_eq!(tab(&[Rest::Plain, Rest::Waking]), Some(Sleep::Waking));
}

#[test]
fn a_tab_with_a_pane_that_is_waking_and_one_that_sleeps_is_waking() {
    assert_eq!(tab(&[Rest::Asleep, Rest::Waking]), Some(Sleep::Waking));
    assert_eq!(tab(&[Rest::Waking, Rest::Asleep, Rest::Plain]), Some(Sleep::Waking));
}