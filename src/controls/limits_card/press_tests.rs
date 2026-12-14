//! What the card and its tips say of an agent that is read only by a press (`Tells::ByPress`): the press starts the agent's program, and the words say so before it is pressed. The other states
//! keep the sentence they had. These tests compare what the words name and how they stand to each other; the words themselves are the table's.

use super::*;

const WHO: &str = "Cursor Agent";

#[test]
fn the_card_of_an_agent_that_is_read_by_a_press_says_that_the_press_starts_it_and_no_other_state_says_so() {
    let line = |kind| state_line(WHO, kind, None);
    let pressed = line(Kind::PressToRead);
    assert!(pressed.contains(WHO), "the line names the agent that the press starts: {pressed}");
    for kind in [Kind::Reading, Kind::NotRead, Kind::SignIn, Kind::CouldNot, Kind::NothingCounted] {
        assert_ne!(line(kind), pressed, "only the state that is pressed for starts something: {kind:?}");
    }
}

#[test]
fn the_tip_of_an_agent_that_is_read_by_a_press_says_more_than_its_line_and_the_tip_of_another_state_is_its_line() {
    let hint = |kind| state_hint(WHO, kind);
    let pressed = hint(Kind::PressToRead);
    assert!(pressed.contains(WHO), "the tip names the agent that the press starts: {pressed}");
    assert!(pressed.len() > state_line(WHO, Kind::PressToRead, None).len(), "the tip has room for what the press costs: {pressed}");
    assert!(pressed.contains(&state_line(WHO, Kind::NotRead, None)), "and it still says what the sign is for: {pressed}");
    for kind in [Kind::Reading, Kind::NotRead, Kind::SignIn, Kind::CouldNot, Kind::NothingCounted] {
        assert_eq!(hint(kind), state_line(WHO, kind, None), "{kind:?}");
    }
}
