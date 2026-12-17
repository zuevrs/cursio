//! How the update of an agent stands (`follow::Status`) is one kind for every stage of a follow and every state of a run, and the pages that are told it decide from it: the same whichever language the window
//! speaks, with the words only drawn for it. The words of a row are never read to find out what the row is (a page that compared them with its own took an update that went on for one that was over when the
//! language changed under it). Pure: a stage or a state, and what it says.

use super::{Needs, State};
use crate::update_check::follow::{Ending, Said, Stage, Status};
use crate::i18n::Lang;

/// Every stage that a follow comes to, with how it stands: none while the line waits for Return, where the row says what it always did.
fn stages() -> Vec<(Stage, Option<Status>)> {
    vec![
        (Stage::Typed, None),
        (Stage::Running, Some(Status::Going)),
        (Stage::Reading, Some(Status::Going)),
        (Stage::Over(Ending::Took { now: "2.1.9".into() }), Some(Status::Took)),
        (Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }), Some(Status::NeedsYou)),
        (Stage::Over(Ending::Unread { why: "no such file".into() }), Some(Status::Failed)),
        (Stage::Over(Ending::NotEnded), Some(Status::Failed)),
        (Stage::Over(Ending::Closed), Some(Status::Failed)),
        (Stage::Over(Ending::NotRun), Some(Status::Failed)),
    ]
}

/// Every state that a run comes to, with how it stands: none while nothing happens.
fn states() -> Vec<(State, Option<Status>)> {
    let mut all = vec![
        (State::Idle, None),
        (State::Running, Some(Status::Going)),
        (State::Done { now: "2.1.9".into() }, Some(Status::Took)),
        (State::Failed { why: "it ended with an error".into() }, Some(Status::NeedsYou)),
        (State::Stayed { still: "2.1.2".into(), elsewhere: None }, Some(Status::NeedsYou)),
    ];
    for needs in [Needs::Password, Needs::Question, Needs::Permission, Needs::Time, Needs::Program, Needs::Way] {
        all.push((State::NeedsTerminal(needs), Some(Status::NeedsYou)));
    }
    all
}

#[test]
fn every_stage_of_a_follow_stands_by_its_kind_in_english_and_in_russian_and_only_its_words_differ() {
    let mut told_in: Vec<Vec<String>> = Vec::new();
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = crate::testkit::i18n::forced::speak(lang);
        let mut words = Vec::new();
        for (stage, wanted) in stages() {
            assert_eq!(stage.status(), wanted, "{lang:?}: {stage:?}");
            let said = Said::of("claude", &stage);
            assert_eq!(said.as_ref().map(|said| said.status), wanted, "{lang:?}: the page is told how {stage:?} stands");
            assert_eq!(stage.sentence().is_some(), wanted.is_some(), "{lang:?}: {stage:?} has words where it stands as something");
            // The list of the notice and the page have one rule for the button: a line that waits for Return keeps the button, and the rest follow from how the update stands.
            assert_eq!(stage.has_button(), wanted.is_none_or(Status::has_button), "{lang:?}: {stage:?}");
            words.extend(said.map(|said| said.words));
        }
        told_in.push(words);
    }
    assert_ne!(told_in[0], told_in[1], "the window spoke two languages, or the table says nothing of the words");
}

#[test]
fn every_state_of_a_run_stands_by_its_kind_in_english_and_in_russian_and_only_its_words_differ() {
    let mut told_in: Vec<Vec<String>> = Vec::new();
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = crate::testkit::i18n::forced::speak(lang);
        let mut words = Vec::new();
        for (state, wanted) in states() {
            assert_eq!(state.status(), wanted, "{lang:?}: {state:?}");
            assert_eq!(state.sentence().is_some(), wanted.is_some(), "{lang:?}: {state:?} has words where it stands as something");
            assert_eq!(state.needs_the_person(), wanted == Some(Status::NeedsYou), "{lang:?}: {state:?} sends the person to the Terminal as it stands as one that needs them");
            words.extend(state.sentence());
        }
        told_in.push(words);
    }
    assert_ne!(told_in[0], told_in[1], "the window spoke two languages, or the table says nothing of the words");
}

#[test]
fn how_an_update_stands_says_whether_its_row_has_a_button_and_what_that_button_opens() {
    let table = [
        (Status::Going, false, false),
        (Status::Waits, false, false),
        (Status::Took, false, false),
        (Status::NeedsYou, true, true),
        (Status::Failed, true, false),
    ];
    for (status, button, terminal) in table {
        assert_eq!((status.has_button(), status.opens_a_terminal()), (button, terminal), "{status:?}");
    }
}
