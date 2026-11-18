//! The facts under the head as ONE quiet line (`build_rail_card_inside_one_look`, his A992a; they were four chips, `design58_rail_modern_look`, way A): which facts stand in a
//! line of a given width. The effort of the model goes first, then what the card guessed, the seat, the computer and the folder; the age and the cost never go and the cost is
//! never cut; the model is the one fact that is cut, at a word and never in the middle of one, and under the fewest letters that are worth a place it goes. One test for each rule.

use super::*;
use crate::rail::{Fact, FactsLine};

fn line(parts: &[(Fact, &str)], cost: Option<&str>) -> FactsLine {
    FactsLine { parts: parts.iter().map(|(_, text)| text.to_string()).collect(), facts: parts.iter().map(|(fact, _)| *fact).collect(), cost: cost.map(str::to_string) }
}

fn kinds(parts: &[chips::Part]) -> Vec<Fact> {
    parts.iter().map(|part| part.fact).collect()
}

/// The room that these facts take whole: what `plan` is asked for to keep every one of them.
fn whole(parts: &[chips::Part]) -> f32 {
    parts.iter().map(|part| chips::width(&part.text)).sum::<f32>() + chips::between() * (parts.len() - 1) as f32
}

#[test]
fn the_facts_lose_the_effort_first_then_the_guess_the_seat_the_computer_and_the_folder_and_never_the_age_or_the_cost() {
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
    assert_eq!(kinds(&short), kinds(&everything), "no fact goes before the effort does");
    assert_eq!(short[5].text, "deepseek-official", "the effort is the first to go");

    // Then the facts go one at a time, each at the room that the rest need whole: the guess, the seat, the computer, the folder.
    let mut left = short;
    for gone in [Fact::Guess, Fact::Seat, Fact::Machine, Fact::Folder] {
        let room = whole(&left);
        assert_eq!(kinds(&chips::plan(&full, room + 0.01)), kinds(&left), "{gone:?}: at the room they need the facts stay");
        left.retain(|part| part.fact != gone);
        let next = chips::plan(&full, room - 1.0);
        assert_eq!(kinds(&next), kinds(&left), "{gone:?} is the next to go");
        assert_eq!(next.iter().find(|part| part.fact == Fact::Cost).map(|part| part.text.as_str()), Some("$12.34"), "the cost is whole");
    }
    assert_eq!(kinds(&left), [Fact::Age, Fact::Model, Fact::Cost]);
    // The age and the cost stay at any width.
    for room in [0.0, 60.0] {
        let row = chips::plan(&full, room);
        assert!(kinds(&row).contains(&Fact::Age) && kinds(&row).contains(&Fact::Cost), "at {room} the age and the cost are what is left: {row:?}");
        assert_eq!(row.last().map(|part| part.text.as_str()), Some("$12.34"), "the cost is last and never cut");
    }

    // The words of the owner's own picture fit a card as it is drawn (the card's inside is `CARD_WIDTH - 2 * (PAD + INSET)`, 324 points).
    let picture = line(&[(Fact::Folder, "Home"), (Fact::Age, "58m"), (Fact::Model, "OpenCode Go/MiMo-V2.6 Pro")], Some("<$0.01"));
    let inside = (rail::CARD_WIDTH - 2.0 * (rail::PAD + rail::INSET)) as f32;
    assert_eq!(kinds(&chips::plan(&picture, inside)), [Fact::Folder, Fact::Age, Fact::Model, Fact::Cost]);
}

#[test]
fn the_model_is_cut_at_a_word_and_never_in_the_middle_of_one() {
    // `chat_options::short` cuts a long name at 22 letters in the middle of a word (`OpenCode Go/Qwen3.7 P…`, his picture of 2026-11-17): the line takes it back to the last whole word.
    assert_eq!(chips::whole_words("OpenCode Go/Qwen3.7 P\u{2026}"), "OpenCode Go/Qwen3.7\u{2026}");
    assert_eq!(chips::whole_words("claude-sonnet-5-5-thin\u{2026}"), "claude-sonnet-5-5\u{2026}");
    // A name that was not cut is whole, and one cut with no break in it has no word to stop at.
    assert_eq!(chips::whole_words("deepseek-official"), "deepseek-official");
    assert_eq!(chips::whole_words("averyveryverylongmodelna\u{2026}"), "averyveryverylongmodelna\u{2026}");
    // It is done in the line the card draws, before anything is measured: the effort that stands after it is kept.
    let cut = line(&[(Fact::Folder, "Home"), (Fact::Model, "OpenCode Go/Qwen3.7 P\u{2026} \u{b7} high")], Some("$0.02"));
    let wide = chips::plan(&cut, 10_000.0);
    assert_eq!(wide[1].text, "OpenCode Go/Qwen3.7\u{2026} \u{b7} high");
    // Where the room is short the name is cut again, to the whole words that fit and an ellipsis; each cut is a head of the name that ends where the next letter is a break.
    let name = "OpenCode Go/Qwen3.7 Plus Preview";
    for letters in 0..=name.chars().count() {
        match chips::fit_words(name, letters) {
            Some(fit) => {
                let body = fit.strip_suffix('\u{2026}').unwrap_or(&fit);
                assert!(name.starts_with(body), "{letters}: {fit:?} is a head of the name");
                let after = name[body.len()..].chars().next();
                assert!(after.is_none() || matches!(after, Some(' ' | '-')), "{letters}: {fit:?} stops in the middle of a word");
                assert!(fit.chars().count() <= letters, "{letters}: {fit:?} is wider than its room");
                assert!(fit == name || body.chars().count() >= chips::MODEL_LEAST, "{letters}: {fit:?} keeps fewer than {} letters", chips::MODEL_LEAST);
            }
            None => assert!(letters < name.chars().count(), "{letters}: the whole name fits and is not given"),
        }
    }
    // In a line that is short of room the model is the fact that is cut, with the age and the cost whole, and it is cut at a word.
    let model = line(&[(Fact::Age, "4h 39m"), (Fact::Model, "OpenCode Go/Qwen3.7 Plus")], Some("$12.34"));
    let others = chips::width("4h 39m") + chips::width("$12.34") + chips::between() * 2.0;
    // Half a point over the room of 15 letters, so that the estimate's rounding cannot take a letter away.
    let seen = chips::plan(&model, others + chips::width_of(15) + 0.5);
    assert_eq!(kinds(&seen), [Fact::Age, Fact::Model, Fact::Cost]);
    assert_eq!(seen[1].text, "OpenCode\u{2026}", "the whole words that fit 15 letters: {seen:?}");
    // Under the fewest letters that are worth a place the model goes, and the age and the cost stay.
    let none = chips::plan(&model, others + chips::width_of(chips::MODEL_LEAST - 1));
    assert_eq!(kinds(&none), [Fact::Age, Fact::Cost], "{none:?}");
}

#[test]
fn a_name_of_wide_letters_and_joined_emoji_is_cut_between_letters_and_never_inside_one() {
    // The family of four is ONE grapheme of seven code points; the cut asks `graphemes` and so cannot land inside it, and every cut is a valid string.
    let name = "Coder \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}-pro Extra Maxim\u{e9}";
    for letters in 0..=name.chars().count() + 2 {
        if let Some(fit) = chips::fit_words(name, letters) {
            let body = fit.strip_suffix('\u{2026}').unwrap_or(&fit);
            assert!(name.starts_with(body), "{letters}: {fit:?}");
            assert!(!body.ends_with('\u{200D}'), "{letters}: {fit:?} ends inside a joined emoji");
        }
    }
    let cut = format!("{}\u{2026}", crate::graphemes::head(name, 12));
    let taken = chips::whole_words(&cut);
    assert!(name.starts_with(taken.strip_suffix('\u{2026}').unwrap_or(&taken)), "{taken:?}");
}
