//! What a press says it carried (`switch_carry`): the reasons that the two places that decide it give, and that every reason of the closed list of the timeline is one that some press can give
//! (`switch_timeline::Why::ALL`), so that a word that the file may carry is never one that no code says.

use super::switch_carry::{after_lookup, at_press};
use crate::sessions::Back;
use crate::switch_timeline::{Carried, Why};

/// Every state that a press can be in when it asks `at_press`.
fn at_every_press() -> Vec<(Back, bool, bool, bool)> {
    let mut all = Vec::new();
    for back in [Back::Known("a".to_string()), Back::Found("b".to_string()), Back::New] {
        for used in [false, true] {
            for rival in [false, true] {
                for looked in [false, true] {
                    all.push((back.clone(), used, rival, looked));
                }
            }
        }
    }
    all
}

#[test]
fn a_press_that_goes_back_to_a_session_carried_it_whatever_else_is_true() {
    for (back, used, rival, looked) in at_every_press() {
        if back.session().is_some() {
            assert_eq!(at_press(&back, used, rival, looked), (Carried::Yes, Why::Found), "{back:?} used {used} rival {rival} looked {looked}");
        }
    }
}

#[test]
fn a_press_that_has_no_session_says_which_of_nothing_asked_a_twin_a_place_not_looked_into_and_a_file_that_is_missing_it_met() {
    assert_eq!(at_press(&Back::New, false, false, true), (Carried::Nothing, Why::NothingAsked), "nothing was said in the form that was left");
    assert_eq!(at_press(&Back::New, false, true, true), (Carried::Nothing, Why::NothingAsked), "a twin does not make a thing that was never said one that was lost");
    assert_eq!(at_press(&Back::New, true, true, true), (Carried::No, Why::Rival), "two screens of one agent in one folder cannot be told apart");
    assert_eq!(at_press(&Back::New, true, false, false), (Carried::No, Why::Other), "a computer far away, or no folder, has nothing here to look into");
    assert_eq!(at_press(&Back::New, true, false, true), (Carried::No, Why::FileMissing), "something was said, and the agent's files do not have it");
}

#[test]
fn the_answer_of_the_agent_after_the_press_says_found_none_or_nothing_in_time_and_leaves_a_plain_new_thread_as_the_press_said_it() {
    assert_eq!(after_lookup(true, false, true), Some((Carried::Yes, Why::Found)));
    assert_eq!(after_lookup(true, true, false), Some((Carried::Yes, Why::Found)), "a conversation that was found is carried, whatever else the pane says");
    assert_eq!(after_lookup(false, true, true), Some((Carried::No, Why::NoAnswerInTime)), "the agent ended or ran out of time");
    assert_eq!(after_lookup(false, false, true), Some((Carried::No, Why::AgentSaidNone)), "the agent answered and named none");
    assert_eq!(after_lookup(false, true, false), None, "a screen that nothing was sent into has nothing to find and nothing to lose, answered or not");
    assert_eq!(after_lookup(false, false, false), None);
}

#[test]
fn every_reason_of_the_closed_list_is_given_by_some_press() {
    let mut given: Vec<Why> = Vec::new();
    for (back, used, rival, looked) in at_every_press() {
        given.push(at_press(&back, used, rival, looked).1);
    }
    for found in [false, true] {
        for unanswered in [false, true] {
            for used in [false, true] {
                given.extend(after_lookup(found, unanswered, used).map(|(_, why)| why));
            }
        }
    }
    for why in Why::ALL {
        assert!(given.contains(&why), "{why:?} is a word of the file that no press gives");
    }
}
