//! What a tab says of sleep from what its panes say (`Sleep::of_panes`): the rule is logic, so a table holds it; how the mark looks is not pinned.

use super::{Rest, Sleep, Status};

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

#[test]
fn a_thread_that_is_idle_until_its_next_run_is_what_its_tab_says_unless_something_in_the_tab_is_up() {
    assert_eq!(tab(&[Rest::NextRun]), Some(Sleep::NextRun));
    assert_eq!(tab(&[Rest::NextRun, Rest::Plain]), Some(Sleep::NextRun), "a shell at its prompt beside it has no say");
    assert_eq!(tab(&[Rest::NextRun, Rest::Up]), None, "a pane that is up keeps the tab awake");
    assert_eq!(tab(&[Rest::Up, Rest::NextRun]), None);
    assert_eq!(tab(&[Rest::NextRun, Rest::Asleep]), Some(Sleep::Asleep), "a Thread that was let go of is the quieter of the two");
    assert_eq!(tab(&[Rest::NextRun, Rest::Waking]), Some(Sleep::Waking), "one that is coming back is what the tab is on its way to");
}

#[test]
fn a_thread_that_waits_for_its_next_run_has_its_own_word_and_keeps_the_name_it_has() {
    assert_ne!(Sleep::NextRun.word(), Sleep::Asleep.word(), "a Thread that waits for its run is not read as one that sleeps");
    assert!(!Sleep::NextRun.quiets_the_name(), "its agent is there: only a Thread that was let go of has the quietest name");
    assert!(Sleep::NextRun.detail().is_some(), "the tip says why it is quiet");
}

#[test]
fn what_the_engine_tells_of_a_thread_reaches_the_mark_through_the_log_and_the_fold() {
    use crate::chat::{ChatLog, Event};
    let rest = |told: Vec<Event>| {
        let mut log = ChatLog::default();
        for event in told {
            log.apply(event);
        }
        Rest::of_thread(&log)
    };
    assert_eq!(rest(vec![Event::NextRun { on: true }]), Rest::NextRun);
    assert_eq!(rest(vec![Event::NextRun { on: true }, Event::NextRun { on: false }]), Rest::Up, "a turn began: the Thread is up again");
    assert_eq!(rest(vec![Event::NextRun { on: true }, Event::Asleep { on: true }]), Rest::Asleep, "a Thread that was let go of sleeps, whatever it waited for");
    assert_eq!(rest(vec![Event::NextRun { on: true }, Event::Over]), Rest::Plain, "a program that ended says nothing");
    assert_eq!(tab(&[rest(vec![Event::NextRun { on: true }])]), Some(Sleep::NextRun));
}

#[test]
fn a_result_nobody_has_seen_is_said_instead_of_the_sleep_and_nothing_else_is_hidden() {
    for sleep in [Sleep::Asleep, Sleep::Waking, Sleep::NextRun] {
        assert_eq!(Sleep::unless_unseen(Some(sleep), Some(Status::Unseen)), None, "a green dot and a crescent are not said of one target: {sleep:?}");
        assert_eq!(Sleep::unless_unseen(Some(sleep), None), Some(sleep), "the crescent comes back when nothing is left to read: {sleep:?}");
        // The marks of what asks or fails never meet a sleep (a pane that is up keeps its tab awake), and if one did the rule would not be the one to hide either of them.
        for kept in [Status::Needs, Status::Failed, Status::Limit, Status::Working] {
            assert_eq!(Sleep::unless_unseen(Some(sleep), Some(kept)), Some(sleep), "only an unseen result gives way: {kept:?}");
        }
    }
    assert_eq!(Sleep::unless_unseen(None, Some(Status::Unseen)), None, "a target that does not sleep has nothing to give up");
}
