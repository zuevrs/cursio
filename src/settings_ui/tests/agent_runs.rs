//! What the Agents page says of the program of an agent as it goes from found to run: a program that was only seen on the disk has not shown that it runs, one that ran when it was asked its
//! version has, one that Check passed is ready, and one that could not be run or did not answer in time has failed, and says why. Everything here is a function of facts: no program is run
//! (`firstrun`'s own tests run stand-ins for the asking itself).

use super::*;
use crate::catalogue::State;
use crate::welcome::stand::Stand;
use catalogue_page::rows::{self, has_run, stand_after_run, state_of_program, word_of};

/// How a row stands for a program that the disk showed, as the page works it out: the state that the facts make, and the stand of that state with whether the program has run.
fn stands(seen: &State, checked: Option<&State>, ran: Option<&Result<(), String>>) -> (State, Stand) {
    let state = state_of_program(Some(seen), checked, ran);
    let stand = stand_after_run(Stand::of(&state, false), has_run(ran, checked.is_some()));
    (state, stand)
}

#[test]
fn a_program_goes_from_found_to_run_to_ready_and_a_program_that_does_not_run_has_failed_with_its_reason() {
    let ran: Result<(), String> = Ok(());
    let could_not_run: Result<(), String> = Err("it could not be run: no such file".into());
    let hung: Result<(), String> = Err("it did not answer in 5s".into());

    // Found: it was seen and nothing has been asked of it, so it is not said to have run.
    assert_eq!(stands(&State::Found, None, None), (State::Found, Stand::Seen));
    // Run: it answered its version, and `Found` is true of it now.
    assert_eq!(stands(&State::Found, None, Some(&ran)), (State::Found, Stand::Found));
    // Ready: Check passed, whatever the first asking said, for Check is the later word.
    for before in [None, Some(&ran), Some(&could_not_run), Some(&hung)] {
        assert_eq!(stands(&State::Found, Some(&State::Ready), before), (State::Ready, Stand::Ready));
    }
    // Failed with a reason: it could not be run, or it did not answer in time (a program that hangs on its version is one of these, and is given up on).
    for failure in [&could_not_run, &hung] {
        let why = failure.clone().unwrap_err();
        assert_eq!(stands(&State::Found, None, Some(failure)), (State::Failed(why), Stand::Failed));
    }
    assert_ne!(could_not_run, hung, "each says its own reason");
    // A Check that failed says its own reason over the first asking's.
    let refused = State::Failed("it did not start".into());
    assert_eq!(stands(&State::Found, Some(&refused), Some(&hung)), (refused, Stand::Failed));
    // A program that is gone since is not here, whatever it did before.
    assert_eq!(stands(&State::NotFound, None, Some(&hung)), (State::NotFound, Stand::NotInstalled));
    // The agents that the asking changes nothing of keep the stand they have: a step left, a sign-in wanted.
    assert_eq!(stand_after_run(Stand::OneStep, false), Stand::OneStep);
    assert_eq!(stand_after_run(Stand::SignIn, false), Stand::SignIn);
}

#[test]
fn while_check_goes_on_the_row_says_what_it_does_and_found_installed_ready_and_failed_each_read_in_a_word_of_their_own() {
    let checking = rows::working_of(true, None);
    assert!(checking.is_some(), "a Check that goes on is work, and the row says it");
    assert_eq!(word_of(Stand::Seen, checking), checking.unwrap());
    assert_eq!(word_of(Stand::Seen, None), Stand::Seen.word());
    let words = [Stand::Seen.word(), Stand::Found.word(), Stand::Ready.word(), Stand::Failed.word(), checking.unwrap()];
    for (at, word) in words.iter().enumerate() {
        assert!(!words[at + 1..].contains(word), "{word} is said of two of the five");
    }
}
