//! The words of the card of what a turn did in git (`b2072`, N17, `git_turn_card.rs`): the title for one commit and for several, the count of files, the word and
//! the colours of a pull request's state. (The card is not in the search of the Thread: it is what the window made of git's log, not words that were said.) What the window makes of a press is in `workspace/ship/git_card_window_tests.rs`.

use super::*;
use crate::chat::{GitCard, PullState};
use crate::gitops::turn::{Made, Turn};

fn made(short: &str, subject: &str) -> Made {
    Made { oid: short.repeat(6), short: short.to_string(), subject: subject.to_string(), files: 2, added: 4, removed: 1 }
}

fn sample(commits: Vec<Made>, more: usize) -> GitCard {
    GitCard {
        root: "/work/app".into(),
        branch: Some("alpha".into()),
        turn: Turn { branch: Some("alpha".into()), commits, more, files: 4, added: 133, removed: 1 },
        pull: None,
        pushing: false,
        rejected: None,
    }
}

#[test]
fn one_commit_is_committed_and_several_are_counted() {
    assert_eq!(title(&sample(vec![made("3f9a2c1", "Fix the parser")], 0)), "Committed");
    assert_eq!(title(&sample(vec![made("3f9a2c1", "Fix"), made("8d5f74b", "Test")], 0)), "Committed 2 commits");
    assert_eq!(title(&sample(vec![made("3f9a2c1", "Fix"); 6], 3)), "Committed 9 commits", "the commits that were not read are commits too");
}

#[test]
fn a_file_is_counted_in_the_singular_and_the_state_of_a_pull_request_has_its_own_word_and_ring() {
    assert_eq!((files_words(1), files_words(2)), ("1 file".to_string(), "2 files".to_string()));
    let words: Vec<&str> = [PullState::Open, PullState::Draft, PullState::Merged, PullState::Closed].map(pull_word).to_vec();
    assert_eq!(words, ["open", "draft", "merged", "closed"]);
    let theme = Theme::new(crate::theme::Appearance::Dark);
    assert_eq!(pull_ring(PullState::Open, theme), theme.done, "a pull request that stands is the green of a dot");
    assert_eq!(pull_ring(PullState::Draft, theme), theme.text_faint, "a draft is the quiet grey (his decision)");
    assert_eq!(pull_ring(PullState::Closed, theme), theme.text_faint);
    // The rings are the tokens of dots, and the words are never: a word of a state takes `ok` fitted to the card.
    assert_ne!(pull_ink(PullState::Open, Seat::Thread, theme), theme.done, "the word is not the dot's token");
}
