//! The end of the program is the end of the turn that it cut (b5041). A turn that the person stops has its footer (`Event::Done`, `How::Stopped`); a turn that the program's own end cut (`Event::Over`:
//! the agent was killed, or quit, in the middle of it) had none, so the turn "went on" for everything that asks where a turn ends (`run_of`: the plan over the field, the strips, the list of to-dos) in a
//! Thread that nothing more can be said to. The end of a program that was at work in a turn gives it the end that a stop gives, and a program that was not at work in a turn gives nothing.

use super::*;
use crate::testkit::small::{log_of as told, said_event as said, user};

fn footers(log: &ChatLog) -> usize {
    log.items.iter().filter(|item| matches!(item, Item::Footer { .. })).count()
}

fn waits(text: &str) -> Event {
    Event::User { text: text.into(), queued: true, files: Vec::new() }
}

#[test]
fn a_turn_that_the_end_of_the_program_cut_has_the_end_that_a_stopped_one_has() {
    let log = told(vec![user("go"), Event::Started, said("working on it"), Event::Over]);
    assert!(matches!(log.items.last(), Some(Item::Footer { how: How::Stopped, .. })), "the cut turn ends like a stopped one: {:?}", log.items);
    assert_eq!(footers(&log), 1);
    // The turn is over for everything that asks where a turn ends: nothing of this Thread goes on in it.
    assert_eq!(run_start(&log.items, log.history), log.items.len(), "no turn goes on after the end of the program");
    assert!(log.working.is_none() && log.over);
}

#[test]
fn a_turn_that_had_its_end_before_the_program_ended_gets_no_second_one() {
    for how in [How::Fine, How::Failed, How::Stopped] {
        let log = told(vec![user("go"), Event::Started, said("done it"), Event::Done { how, words: "ended".into(), secs: 2 }, Event::Over]);
        assert_eq!(footers(&log), 1, "{how:?}: the turn that ended has one end, and the end of the program adds none: {:?}", log.items);
    }
}

#[test]
fn a_program_that_was_at_work_in_no_turn_leaves_no_footer_when_it_ends() {
    // Nothing was said: no turn.
    let log = told(vec![Event::Over]);
    assert_eq!(footers(&log), 0, "{:?}", log.items);
    // Work that was told between turns (omp's goal begins one with no `Started`) is no turn of the Thread, and the end of the program does not make one.
    let log = told(vec![user("go"), Event::Started, Event::Done { how: How::Fine, words: "done".into(), secs: 1 }, Event::Working { doing: None, secs: 3 }, Event::Over]);
    assert_eq!(footers(&log), 1, "only the turn that ended has an end: {:?}", log.items);
}

#[test]
fn the_end_of_the_program_is_told_again_and_the_footer_is_not() {
    let mut log = told(vec![user("go"), Event::Started, said("working on it"), Event::Over]);
    log.apply(Event::Over);
    assert_eq!(footers(&log), 1, "a window that is told the end twice has the turn's end once");
}

#[test]
fn a_message_that_waits_for_its_turn_stays_after_the_end_of_the_turn_that_the_program_ended() {
    let log = told(vec![user("go"), Event::Started, said("working on it"), waits("and then"), Event::Over]);
    let at = log.items.iter().position(|item| matches!(item, Item::Footer { .. })).expect("the cut turn has its end");
    assert!(matches!(log.items[at + 1], Item::User { queued: true, .. }), "what waits stays after the end of the turn it waited behind: {:?}", log.items);
}
