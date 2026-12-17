//! What a person is told to do on this computer, and what a look at the agent again may say.

use super::*;

fn with_line() -> Standing {
    Standing { install_line: true, ..Standing::default() }
}

#[test]
fn a_program_that_is_not_there_is_offered_the_install_line_only_where_the_card_has_one() {
    for trouble in [Trouble::MissingProgram, Trouble::NoAgent] {
        assert_eq!(steps_for(trouble, &with_line()), vec![Step::Install, Step::OpenAgents], "{trouble:?}");
        assert_eq!(steps_for(trouble, &Standing::default()), vec![Step::OpenAgents], "{trouble:?}");
    }
}

#[test]
fn every_trouble_has_something_to_do_and_a_wait_is_the_only_one_told_to_wait() {
    for trouble in Trouble::ALL {
        for standing in [Standing::default(), with_line()] {
            let steps = steps_for(trouble, &standing);
            assert!(!steps.is_empty(), "{trouble:?} has nothing to do");
            for step in &steps {
                assert!(!step.words().is_empty(), "{step:?}");
            }
            assert_eq!(steps.contains(&Step::KeepWaiting), trouble == Trouble::Timeout, "{trouble:?}");
            assert_eq!(steps.contains(&Step::Install), standing.install_line && matches!(trouble, Trouble::MissingProgram | Trouble::NoAgent), "{trouble:?}");
        }
    }
}

#[test]
fn the_steps_of_each_trouble_are_the_ones_that_fit_it() {
    let none = Standing::default();
    assert_eq!(steps_for(Trouble::SignIn, &none), vec![Step::SignIn]);
    assert_eq!(steps_for(Trouble::Permission, &none), vec![Step::CheckAccount, Step::ItsScreen]);
    assert_eq!(steps_for(Trouble::ComputerOffline, &none), vec![Step::CheckComputer]);
    assert_eq!(steps_for(Trouble::SessionUnavailable, &none), vec![Step::CloseHolder, Step::StartAnew]);
    assert_eq!(steps_for(Trouble::Network, &none), vec![Step::CheckNetwork]);
    assert_eq!(steps_for(Trouble::Timeout, &none), vec![Step::KeepWaiting, Step::CheckNetwork, Step::ItsScreen]);
}

#[test]
fn a_button_only_opens_something_and_most_steps_have_none() {
    assert_eq!(Step::Install.button().map(|(_, what)| what), Some(Do::TypeInstall));
    assert_eq!(Step::OpenAgents.button().map(|(_, what)| what), Some(Do::OpenAgents));
    assert_eq!(Step::SignIn.button().map(|(_, what)| what), Some(Do::OpenScreen));
    assert_eq!(Step::ItsScreen.button().map(|(_, what)| what), Some(Do::OpenScreen));
    assert_eq!(Step::CheckComputer.button().map(|(_, what)| what), Some(Do::OpenComputers));
    for step in [Step::CheckAccount, Step::CheckNetwork, Step::CloseHolder, Step::StartAnew, Step::KeepWaiting] {
        assert!(step.button().is_none(), "{step:?} is only to be read");
    }
}

#[test]
fn a_look_again_can_only_say_what_the_person_mends_on_this_computer() {
    for trouble in Trouble::ALL {
        let can = matches!(trouble, Trouble::MissingProgram | Trouble::SignIn | Trouble::NoAgent);
        assert_eq!(can_look_again(trouble), can, "{trouble:?}");
        // Whatever a look found, a trouble that it cannot judge stays unclear: never mended by a guess.
        if !can {
            let everything_fine = Standing { program_here: Some(true), signed_in: Some(true), ready: Some(true), install_line: true };
            assert_eq!(after_look(trouble, &everything_fine), Outcome::Unclear, "{trouble:?}");
        }
    }
}

#[test]
fn a_look_reads_the_fact_that_belongs_to_the_trouble_and_nothing_else() {
    let program = |found| Standing { program_here: found, signed_in: Some(false), ready: Some(false), ..Standing::default() };
    assert_eq!(after_look(Trouble::MissingProgram, &program(Some(true))), Outcome::Mended);
    assert_eq!(after_look(Trouble::MissingProgram, &program(Some(false))), Outcome::Same);
    assert_eq!(after_look(Trouble::MissingProgram, &program(None)), Outcome::Unclear);
    let signed = |found| Standing { signed_in: found, program_here: Some(false), ready: Some(false), ..Standing::default() };
    assert_eq!(after_look(Trouble::SignIn, &signed(Some(true))), Outcome::Mended);
    assert_eq!(after_look(Trouble::SignIn, &signed(Some(false))), Outcome::Same);
    assert_eq!(after_look(Trouble::SignIn, &signed(None)), Outcome::Unclear);
    let ready = |found| Standing { ready: found, program_here: Some(false), signed_in: Some(false), ..Standing::default() };
    assert_eq!(after_look(Trouble::NoAgent, &ready(Some(true))), Outcome::Mended);
    assert_eq!(after_look(Trouble::NoAgent, &ready(Some(false))), Outcome::Same);
    assert_eq!(after_look(Trouble::NoAgent, &ready(None)), Outcome::Unclear);
}
