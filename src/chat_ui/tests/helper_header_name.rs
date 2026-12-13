//! What a reader hears for the header of a helper's card (`subagent_card::header_name`): the card's title, its kind where it shows one, and how the helper stands. The dot that says how it
//! stands to the eye has no words, so the name has them in every state, including the one whose line under the title is empty.

use crate::chat_ui::subagent_card::{Phase, header_name, status_of};

#[test]
fn the_name_of_a_header_says_the_title_first_then_the_kind_and_how_the_helper_stands() {
    let name = header_name("Map the loaders", Some("explore"), "Reading the loaders");
    assert!(name.starts_with("Map the loaders"), "{name}");
    assert!(name.contains("explore") && name.contains("Reading the loaders"), "{name}");
    // A card that shows no kind has none in its name.
    assert!(!header_name("Map the loaders", None, "Reading the loaders").contains("explore"));
    // A kind that is empty is not a gap in the name.
    assert_eq!(header_name("Map the loaders", Some(""), "Reading the loaders"), header_name("Map the loaders", None, "Reading the loaders"));
}

#[test]
fn a_helper_in_every_state_has_a_name_that_says_more_than_its_title() {
    for phase in [Phase::Working, Phase::Waiting, Phase::Done, Phase::Failed, Phase::Stopped, Phase::Unreadable] {
        let status = status_of(phase, None, None, None);
        let name = header_name("Map the loaders", None, &status.words);
        assert!(name.starts_with("Map the loaders") && name.len() > "Map the loaders".len(), "{phase:?} says how the helper stands: {name}");
    }
    // The states differ in the name as they differ to the eye.
    let says = |phase: Phase| header_name("Map the loaders", None, &status_of(phase, None, None, None).words);
    assert_ne!(says(Phase::Done), says(Phase::Stopped));
    assert_ne!(says(Phase::Done), says(Phase::Failed));
    assert_ne!(says(Phase::Working), says(Phase::Waiting));
}
