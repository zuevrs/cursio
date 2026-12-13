//! What the one quiet `Always allow` says on its button and in its tip (`always_words`): where the window's own is the one, the button says what it
//! covers, `` Always allow `cargo test` this session `` and `Always allow edits inside the project this session`, when the three buttons are in one line
//! of the card; where they are not it says how long it lasts, `Always allow this session`, if that fits, and its tip says what it covers; where not even that
//! fits, or the card has not been measured, it is the plain button and its tip says all of it, as it did; the agent's own `Always allow` is never given words
//! that it did not say.

use super::always_words::{PLAIN, RUN_SESSION, SESSION, words, words_as};
use super::*;

/// What a card has beside the `Always allow`: the two buttons that every permission has.
const OTHERS: [&str; 2] = ["Reject", "Allow"];

/// The tip that says the whole sentence, as the button had it before it said what it covers.
fn sentence(covers: &str) -> String {
    format!("Allow this and every later {covers} for this session, without asking")
}

/// The window's own `Always allow`, for a kind of call that it names in `covers`.
fn own(covers: &str) -> Always {
    Always { scope: sentence(covers), offer: None, covers: Some(covers.to_string()) }
}

/// The agent's own offer: its words are all there are.
fn agents() -> Always {
    Always { scope: "Allow always in this project".to_string(), offer: Some(1), covers: None }
}

#[test]
fn an_edit_and_a_command_say_what_they_cover_in_a_card_that_has_the_room_for_it() {
    // A pane of 700 points is a card of about 616 and an inside of 592.
    let edit = words(&own("edits inside the project"), &OTHERS, Some(592.0));
    assert_eq!(edit.label, "Always allow edits inside the project this session");
    assert_eq!(edit.tip, "Press Allowing under the field to be asked again.", "the tip says what the label does not, and not the label again");
    let command = words(&own("`cargo test`"), &OTHERS, Some(592.0));
    assert_eq!(command.label, "Always allow `cargo test` this session");
    assert_eq!(command.tip, edit.tip);
    // The other kinds of call are said in the words that the chip says them in.
    for (covers, label) in [("reads", "Always allow reads this session"), ("page fetches", "Always allow page fetches this session")] {
        assert_eq!(words(&own(covers), &OTHERS, Some(592.0)).label, label);
    }
}

#[test]
fn in_a_narrow_card_it_is_the_plain_button_and_the_tip_says_all_of_it() {
    // Panes of 300, 360 and 410 points: cards of about 216, 276 and 326 and insides of 192, 252 and 302.
    for across in [192.0, 252.0, 302.0] {
        for covers in ["edits inside the project", "`cargo test`"] {
            let said = words(&own(covers), &OTHERS, Some(across));
            assert_eq!(said.label, PLAIN, "{covers} in {across} points");
            assert_eq!(said.tip, sentence(covers), "the tip carries what the label does not: {covers} in {across} points");
        }
    }
}

#[test]
fn a_card_that_has_not_been_measured_yet_says_the_plain_button() {
    let said = words(&own("`cargo test`"), &OTHERS, None);
    assert_eq!((said.label.as_str(), said.tip.as_str()), (PLAIN, sentence("`cargo test`").as_str()));
}

#[test]
fn what_the_agent_offered_keeps_its_own_words_in_a_card_of_any_width() {
    for across in [None, Some(192.0), Some(592.0), Some(756.0)] {
        let said = words(&agents(), &OTHERS, across);
        assert_eq!((said.label.as_str(), said.tip.as_str()), (PLAIN, "Allow always in this project"), "{across:?}");
    }
}

#[test]
fn the_words_come_with_the_room_and_never_go_again_as_the_card_grows() {
    // From the narrowest card to the widest the column holds, the button that said what it covers never goes back to the plain one.
    for covers in ["edits inside the project", "`cargo test`", "reads"] {
        let mut said_it = false;
        for across in (100..=760).step_by(4) {
            let label = words(&own(covers), &OTHERS, Some(across as f32)).label;
            let long = label != PLAIN;
            assert!(!said_it || long, "{covers}: said what it covers and then did not at {across} points");
            said_it |= long;
        }
        assert!(said_it, "{covers}: a card as wide as the column has the room for it");
    }
}

#[test]
fn a_long_name_is_cut_at_a_whole_letter_inside_the_backquotes_and_still_says_it_is_for_this_session() {
    let long = format!("`{}`", "x".repeat(60));
    let said = words(&own(&long), &OTHERS, Some(756.0));
    assert_eq!(said.label, format!("Always allow `{}\u{2026}` this session", "x".repeat(30)));
    // A family of emoji and a letter with its accent are cut whole, never in the middle.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let said = words(&own(&format!("`{}`", family.repeat(20))), &OTHERS, Some(756.0));
    let kept = said.label.strip_prefix("Always allow `").and_then(|rest| rest.strip_suffix("\u{2026}` this session")).expect("cut, in backquotes");
    assert!(!kept.is_empty() && kept.chars().count() <= 30 && kept == family.repeat(kept.chars().count() / 7), "whole families only: {kept:?}");
    let accents = "e\u{301}".repeat(40);
    let said = words(&own(&format!("`{accents}`")), &OTHERS, Some(756.0));
    let kept = said.label.strip_prefix("Always allow `").and_then(|rest| rest.strip_suffix("\u{2026}` this session")).expect("cut, in backquotes");
    assert!(kept.chars().count() <= 30 && kept == "e\u{301}".repeat(kept.chars().count() / 2), "the accent goes with its letter: {kept:?}");
}

#[test]
fn a_short_name_is_not_cut() {
    let said = words(&own("`git`"), &OTHERS, Some(592.0));
    assert_eq!(said.label, "Always allow `git` this session");
}

#[test]
fn where_what_it_covers_does_not_fit_the_button_says_how_long_it_lasts_and_the_tip_says_what_it_covers() {
    // The inside of a card of a pane of about 450 points is 340: room for the three buttons with `Always allow this session` (326 points) and not for the words of what it covers
    // (411 for `cargo test`). (The case, whether it is the ask of a shell command, the inside of the card in points, the words of the button.)
    let cases: [(&str, bool, Option<f32>, &str); 6] = [
        ("room for how long it lasts only", false, Some(340.0), SESSION),
        ("the same for the ask of a command, whose buttons are shorter", true, Some(340.0), RUN_SESSION),
        ("room for what it covers too", false, Some(592.0), "Always allow `cargo test` this session"),
        ("room for what a command covers too", true, Some(592.0), "Always run `cargo test` this session"),
        ("no room for even that", false, Some(300.0), PLAIN),
        ("a card that was not measured", false, None, PLAIN),
    ];
    for (name, run, across, label) in cases {
        let others: &[&str] = if run { &["Skip", "Run"] } else { &OTHERS };
        let said = words_as(run, &own("`cargo test`"), others, across);
        assert_eq!(said.label, label, "{name}");
        if label == SESSION || label == RUN_SESSION {
            assert_eq!(said.tip, sentence("`cargo test`"), "{name}: the tip says what the label does not");
        }
    }
    // The agent's own is never given how long it lasts: its scope is its own word.
    let said = words_as(false, &agents(), &OTHERS, Some(340.0));
    assert_eq!((said.label.as_str(), said.tip.as_str()), (PLAIN, "Allow always in this project"));
}
