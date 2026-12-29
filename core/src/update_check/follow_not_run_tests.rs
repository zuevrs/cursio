//! The line that nobody ran (build139's follow, b916) and what the Agents page is told (b918). Ten minutes of a tab that only has the line typed end the
//! follow as `NotRun`, and the row says so once, in its own words and with its `Update` button; the Agents page of Settings is given the words and the
//! button of every follow by the one function that words the list's rows (`Stage::sentence`, `Stage::has_button`), so the two never say different
//! things. Pure: a stage and its words; no window and no tab.

use super::follow::{self, Ending, Front, Said, Seen, Stage, Status};

#[test]
fn a_line_that_nobody_ran_has_its_own_words_and_keeps_its_update_button() {
    let stage = Stage::Over(Ending::NotRun);
    assert_eq!(stage.sentence().as_deref(), Some("The update line was not run"));
    assert_eq!(follow::NOT_RUN, "The update line was not run");
    assert!(stage.is_over() && stage.status() != Some(Status::Going) && stage.has_button(), "it is over, and Update types the line in a new tab again");
    // What the tab does after that is not heard: the row has said it.
    for seen in [Seen::Command, Seen::Ended, Seen::PromptBack, Seen::Front(Front::Program), Seen::Front(Front::Shell)] {
        assert_eq!(stage.clone().after(seen), stage, "{seen:?}");
    }
}

#[test]
fn the_agents_page_is_told_the_words_and_the_button_of_the_list_for_every_stage_and_nothing_for_a_line_that_waits_for_return() {
    let stages = [
        (Stage::Running, "Updating\u{2026}", false),
        (Stage::Reading, "Updating\u{2026}", false),
        (Stage::Over(Ending::Took { now: "2.1.9".into() }), "Now on 2.1.9", false),
        (Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }), "Still on 2.1.2: it did not take", true),
        (Stage::Over(Ending::Unread { why: "no such file".into() }), "The version could not be read: no such file", true),
        (Stage::Over(Ending::NotEnded), "Update did not end: look at the tab", true),
        (Stage::Over(Ending::Closed), "The tab was closed", true),
        (Stage::Over(Ending::NotRun), "The update line was not run", true),
    ];
    for (stage, words, button) in stages {
        let said = Said::of("claude", &stage).expect("a stage with words");
        assert_eq!((said.key, said.words.as_str(), said.status.has_button()), ("claude", words, button), "{stage:?}");
        assert_eq!(Some(said.words.clone()), stage.sentence(), "the page says what the list says: {stage:?}");
        assert_eq!(said.status.has_button(), stage.has_button(), "{stage:?}");
    }
    assert_eq!(Said::of("claude", &Stage::Typed), None, "a line that waits for Return says nothing: the row says what it always did");
}
