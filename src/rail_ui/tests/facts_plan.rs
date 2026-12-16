//! The place under the head as ONE quiet line (`build_rail_card_inside_one_look`, his A992a; they were four chips, `design58_rail_modern_look`, way A): which facts stand in a line of a
//! given width. What the card guessed goes first, then the seat and the computer; the age never goes, and nor does the folder, the project the card is about: the line cuts it at its
//! end where it is long. The model and the cost are no part of this line (`rail::details`), so what was said of cutting the model at a word is gone with it.

use super::*;
use crate::rail::{Fact, FactsLine};

fn line(parts: &[(Fact, &str)]) -> FactsLine {
    FactsLine { parts: parts.iter().map(|(_, text)| text.to_string()).collect(), facts: parts.iter().map(|(fact, _)| *fact).collect(), cost: None }
}

fn kinds(parts: &[chips::Part]) -> Vec<Fact> {
    parts.iter().map(|part| part.fact).collect()
}

/// The room that these facts take whole: what `plan` is asked for to keep every one of them.
fn whole(parts: &[chips::Part]) -> f32 {
    parts.iter().map(|part| chips::width(&part.text)).sum::<f32>() + chips::between() * (parts.len() - 1) as f32
}

#[test]
fn the_facts_lose_the_guess_then_the_seat_and_the_computer_and_never_the_age_or_the_folder() {
    let full = line(&[(Fact::Machine, "studio"), (Fact::Folder, "alpha"), (Fact::Seat, "Reviewer"), (Fact::Age, "4h 39m"), (Fact::Guess, "from its screen")]);
    let everything = chips::plan(&full, 10_000.0);
    assert_eq!(kinds(&everything), [Fact::Machine, Fact::Folder, Fact::Seat, Fact::Age, Fact::Guess], "a wide card keeps every part");

    // Then the facts go one at a time, each at the room that the rest need whole: the guess, the seat, the computer.
    let mut left = everything;
    for gone in [Fact::Guess, Fact::Seat, Fact::Machine] {
        let room = whole(&left);
        assert_eq!(kinds(&chips::plan(&full, room + 0.01)), kinds(&left), "{gone:?}: at the room they need the facts stay");
        left.retain(|part| part.fact != gone);
        let next = chips::plan(&full, room - 1.0);
        assert_eq!(kinds(&next), kinds(&left), "{gone:?} is the next to go");
    }
    assert_eq!(kinds(&left), [Fact::Folder, Fact::Age]);
    // The project and the age stay at any width: the line cuts the folder, and it is never dropped for the room.
    for room in [0.0, 60.0] {
        assert_eq!(kinds(&chips::plan(&full, room)), [Fact::Folder, Fact::Age], "at {room} the project and the age are what is left");
    }
    let long = line(&[(Fact::Folder, "a-folder-with-a-very-long-name-for-a-project-that-goes-on"), (Fact::Age, "58m")]);
    let cut = chips::plan(&long, 100.0);
    assert_eq!(kinds(&cut), [Fact::Folder, Fact::Age]);
    assert_eq!(cut[0].text, "a-folder-with-a-very-long-name-for-a-project-that-goes-on", "the words are whole; the line cuts them where they are drawn");

    // The words of the owner's own picture fit a card as it is drawn (the card's inside is `CARD_WIDTH - 2 * (PAD + INSET)`, 324 points).
    let picture = line(&[(Fact::Folder, "Home"), (Fact::Age, "58m")]);
    let inside = (rail::CARD_WIDTH - 2.0 * (rail::PAD + rail::INSET)) as f32;
    assert_eq!(kinds(&chips::plan(&picture, inside)), [Fact::Folder, Fact::Age]);
}
