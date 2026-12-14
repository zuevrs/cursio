//! The law of the buttons of a card: whatever a card of the Board offers can be done without the pointer, by Return (which takes the card) or by a word of the palette, and where it
//! cannot the gap is named here, so that it is owed and not lost. A card that offers what only a click can do sends a person at the keyboard out of the Board for it.

use super::Column;
use super::board::{Act, Standing, offer};
use super::merge::Merge;
use crate::palette::Command;

/// How an act can be done from the keyboard.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// A key of the Board itself: Return takes the card (`overview_key`), which is what Open does.
    Key,
    /// A word of the palette that does the same for the tab in front.
    Word(Command),
    /// Nothing yet: the act has no key and no word, and is listed in `OWED`.
    Owed,
}

/// How each act is reached. A new act cannot be left out: the match must name it, and say how a person at the keyboard does it.
fn way(act: Act) -> Way {
    match act {
        Act::Resume => Way::Key,
        Act::Answer => Way::Word(Command::AnswerAgents),
        Act::Diff => Way::Word(Command::Changes),
        // The first step of Ship; the later one, the pull request, is `Create pull request` of the same palette.
        Act::Ship => Way::Word(Command::Commit),
        Act::Archive => Way::Word(Command::ArchiveTask),
        Act::FixReview => Way::Word(Command::AskFixComments),
        Act::Stop => Way::Word(Command::StopAgent),
        // No word of the palette sends what failed in CI to the agent, merges a pull request, or brings back a helper that is over (the palette has `Ask the agent to fix the comments`
        // for a review, and `Reopen closed tab` for a tab, which is no helper's session).
        Act::FixCi | Act::Merge | Act::BringBack => Way::Owed,
    }
}

/// The acts that have no key and no word, by their names as a script knows them. Mended to the new fact when a word is made for one: take its slug off this list and give `way` the word.
const OWED: [&str; 3] = ["board-bring-back", "board-fix-ci", "board-merge"];

/// Every act that some card offers: the cards of each column, for every standing that a tab can have (`offer` is a function of the two), and the one that only the rows under a
/// Manager's card have (`BringBack`, which `offer` never gives), in the order of their names.
fn offered() -> Vec<Act> {
    let mut acts = vec![Act::BringBack];
    for column in Column::ALL {
        for merge in [Merge::Unknown, Merge::Ready, Merge::Waiting, Merge::Blocked, Merge::Merged] {
            for bits in 0u32..(1 << 7) {
                let on = |bit: u32| bits & (1 << bit) != 0;
                let standing = Standing {
                    ci_failed: on(0),
                    sent_back: on(1),
                    task: on(2),
                    no_repo: on(3),
                    asking: on(4),
                    can_stop: on(5),
                    uncommitted: on(6),
                    merge,
                };
                for act in offer(column, standing).acts() {
                    if !acts.contains(&act) {
                        acts.push(act);
                    }
                }
            }
        }
    }
    acts.sort_by_key(|act| act.slug());
    acts
}

#[test]
fn every_button_of_a_card_can_be_done_from_the_keyboard_or_is_owed_a_word() {
    let acts = offered();
    // The enumeration really is every standing: the buttons that the Board is known to offer are all in it.
    for act in [Act::Resume, Act::Answer, Act::Diff, Act::Ship, Act::Archive, Act::FixReview, Act::Stop] {
        assert!(acts.contains(&act), "no card offers {}: the walk over the standings is short", act.slug());
    }
    let owed: Vec<&str> = acts.iter().filter(|act| matches!(way(**act), Way::Owed)).map(|act| act.slug()).collect();
    assert_eq!(owed, OWED, "a button that has a key or a word of the palette is no longer owed one (take it off `OWED` and name its word in `way`), or a new button has neither");
}

#[test]
fn the_word_that_does_what_a_button_does_is_in_the_palette_and_has_a_title() {
    for act in offered() {
        if let Way::Word(command) = way(act) {
            assert!(Command::ALL.contains(&command), "the palette does not list the word for {}: {command:?}", act.slug());
            assert!(!command.title().trim().is_empty(), "the word for {} has no title", act.slug());
        }
    }
}

#[test]
fn the_key_of_the_board_that_takes_a_card_is_the_button_that_opens_it() {
    // Return is `Open` and nothing else: no other button of a card is a key of the Board.
    let by_key: Vec<&str> = offered().into_iter().filter(|act| matches!(way(*act), Way::Key)).map(|act| act.slug()).collect();
    assert_eq!(by_key, ["board-open"]);
}
