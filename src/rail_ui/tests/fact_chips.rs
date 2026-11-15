//! The facts under the head as chips (`design58_rail_modern_look`, way A): which chips stand in a row of a given width. The effort of the model goes first, then what the
//! card guessed, the seat, the computer and the folder, then the model; the age and the cost never go and the cost is never cut. One test for the rule.

use super::*;
use crate::rail::{Fact, FactsLine};

fn line(parts: &[(Fact, &str)], cost: Option<&str>) -> FactsLine {
    FactsLine { parts: parts.iter().map(|(_, text)| text.to_string()).collect(), facts: parts.iter().map(|(fact, _)| *fact).collect(), cost: cost.map(str::to_string) }
}

fn kinds(chips: &[chips::Chip]) -> Vec<Fact> {
    chips.iter().map(|chip| chip.fact).collect()
}

/// The room that these chips take whole: what `plan` is asked for to keep every one of them.
fn whole(chips: &[chips::Chip]) -> f32 {
    chips.iter().map(|chip| chips::width(&chip.text)).sum::<f32>() + chips::GAP * (chips.len() - 1) as f32
}

#[test]
fn the_chips_lose_the_effort_first_then_the_guess_the_seat_the_computer_and_the_folder_and_never_the_age_or_the_cost() {
    let full = line(
        &[
            (Fact::Machine, "studio"),
            (Fact::Folder, "alpha"),
            (Fact::Seat, "Reviewer"),
            (Fact::Age, "4h 39m"),
            (Fact::Guess, "from its screen"),
            (Fact::Model, "deepseek-official \u{b7} high"),
        ],
        Some("$12.34"),
    );
    let everything = chips::plan(&full, 10_000.0);
    assert_eq!(kinds(&everything), [Fact::Machine, Fact::Folder, Fact::Seat, Fact::Age, Fact::Guess, Fact::Model, Fact::Cost], "a wide card keeps every part, the cost last");
    assert_eq!(everything[5].text, "deepseek-official \u{b7} high");

    // One point short of everything: the model gives up its effort and nothing else changes.
    let room = whole(&everything);
    let short = chips::plan(&full, room - 1.0);
    assert_eq!(kinds(&short), kinds(&everything), "no chip goes before the effort does");
    assert_eq!(short[5].text, "deepseek-official", "the effort is the first to go");

    // Then the chips go one at a time, each at the room that the rest need whole: the guess, the seat, the computer, the folder.
    let mut left = short;
    for gone in [Fact::Guess, Fact::Seat, Fact::Machine, Fact::Folder] {
        let room = whole(&left);
        assert_eq!(kinds(&chips::plan(&full, room + 0.01)), kinds(&left), "{gone:?}: at the room they need the chips stay");
        left.retain(|chip| chip.fact != gone);
        let next = chips::plan(&full, room - 1.0);
        assert_eq!(kinds(&next), kinds(&left), "{gone:?} is the next to go");
        assert_eq!(next.iter().find(|chip| chip.fact == Fact::Cost).map(|chip| chip.text.as_str()), Some("$12.34"), "the cost is whole");
    }
    assert_eq!(kinds(&left), [Fact::Age, Fact::Model, Fact::Cost]);

    // The model is the one chip that is clipped, to the fewest letters that are worth a chip; under that it goes. The age and the cost stay at any width.
    let least = chips::width(&"m".repeat(chips::MODEL_LEAST)) + chips::width("4h 39m") + chips::width("$12.34") + chips::GAP * 2.0;
    assert_eq!(kinds(&chips::plan(&full, least + 0.01)), [Fact::Age, Fact::Model, Fact::Cost], "the model is clipped by the row, not dropped, while it keeps its few letters");
    for room in [least - 1.0, 120.0, 0.0] {
        let row = chips::plan(&full, room);
        assert_eq!(kinds(&row), [Fact::Age, Fact::Cost], "at {room} the age and the cost are what is left");
        assert_eq!(row[1].text, "$12.34", "the cost is never cut");
    }

    // The words of the owner's own picture fit a card as it is drawn (the card's inside is `CARD_WIDTH - 2 * (PAD + INSET)`, 324 points).
    let picture = line(&[(Fact::Folder, "Home"), (Fact::Age, "58m"), (Fact::Model, "OpenCode Go/MiMo-V2.6 Pro")], Some("<$0.01"));
    let inside = (rail::CARD_WIDTH - 2.0 * (rail::PAD + rail::INSET)) as f32;
    assert_eq!(kinds(&chips::plan(&picture, inside)), [Fact::Folder, Fact::Age, Fact::Model, Fact::Cost]);
}
