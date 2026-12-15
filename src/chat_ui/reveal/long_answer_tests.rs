//! A wall of words that is more than the pace takes in (`MOST_WALL`) is in view as soon as it comes: the rows are made
//! again of what is in view at each step of the pace, and for a wall of megabytes each of the steps held the window.

use super::super::code_blocks::{SaidCache, SaidStore};
use super::tests::{at, done, log_of, running, said, user, words};
use super::*;
use crate::chat::Event;

/// A wall of more words than the pace takes in, and one of fewer.
fn wall() -> String {
    words(MOST_WALL / 6 + 1_000)
}

fn paced() -> String {
    words(MOST_WALL / 12)
}

#[test]
fn a_wall_that_is_more_than_the_pace_takes_in_is_not_paced_and_a_shorter_one_is() {
    let (long, short) = (wall(), paced());
    assert!(long.len() > MOST_WALL && short.len() <= MOST_WALL && short.len() > WHOLE_AT_END);

    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    let outcome = pace.advance(&running(&long), &cache, false, true, at(0));
    assert!(pace.is_idle(), "a wall of {} characters is not paced", long.len());
    assert!(!outcome.changed && outcome.next.is_none(), "nothing is asked of a frame for it");
    assert_eq!(cache.cut(), None, "the rows are made of all that came");

    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&short), &cache, false, true, at(0));
    assert!(!pace.is_idle(), "a wall of {} characters is paced", short.len());
}

#[test]
fn a_wall_that_comes_while_the_answer_is_paced_is_in_view_at_once_and_the_words_after_it_are_paced() {
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&words(300)), &cache, false, true, at(0));
    assert!(!pace.is_idle(), "the first words are paced");
    let long = wall();
    assert!(cache.cut().is_some_and(|(_, bytes)| bytes < long.len()));

    let outcome = pace.advance(&running(&long), &cache, false, true, at(16));
    assert!(pace.is_idle(), "the pace lets go of a wall");
    assert_eq!(cache.cut(), None, "all that came is in view");
    assert!(outcome.changed && outcome.next.is_none(), "the rows are made again of all of it, and no step is left to come");

    let more = format!("{long}{}", words(400));
    pace.advance(&running(&more), &cache, false, true, at(100));
    assert!(!pace.is_idle(), "the words that come after the wall are paced from where it ends");
}

#[test]
fn a_wall_that_comes_with_the_end_of_its_turn_is_in_view_whole_and_a_shorter_one_comes_in_as_an_end_does() {
    let before = || log_of(vec![user(), Event::Started]);
    let ended = |text: &str| log_of(vec![user(), Event::Started, said(text, true), done()]);

    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&before(), &cache, false, true, at(0));
    let outcome = pace.advance(&ended(&wall()), &cache, false, true, at(100));
    assert!(pace.is_idle() && !outcome.changed && cache.cut().is_none(), "the end of a wall is not a pace of steps");

    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&before(), &cache, false, true, at(0));
    pace.advance(&ended(&paced()), &cache, false, true, at(100));
    assert!(!pace.is_idle(), "the end of a shorter answer comes in as an end does");
}
