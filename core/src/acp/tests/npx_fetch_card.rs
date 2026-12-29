//! The card of a Thread whose adapter `npx` fetches (`pack_adapter_first_start_offline_1203`): the Thread says that it is a download, how big it is, and lets the person stop it
//! (`chat::Event::Fetching`, `Input::Cancel`); a download that is being said is not given up on at the two minutes of a launcher that says nothing (`launcher_start`), so a slow link
//! that needs ten minutes for a big package is not told every time that it failed; and a Stop on the card ends the start in the words of a start that was stopped, never of one that failed.
//! The clock is `Talk::later`: nothing here waits and no program is run.

use super::*;
use crate::adapters::{self, Reason};

/// The Thread of Claude Code as the window starts it through `npx`: the card's own line, which pins a version (an unpinned line follows the newest and says nothing, `npx_first_start`).
fn claude_by_npx() -> Talk {
    let adapter = adapters::known().into_iter().find(|adapter| adapter.name == "claude").expect("the card of Claude Code");
    let line = crate::vendors::VendorId::ALL
        .iter()
        .map(|id| id.spec())
        .find(|spec| spec.key == adapter.name)
        .and_then(|spec| spec.default_acp_command)
        .expect("a card that has a line");
    let command = line.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, name: Some(adapter.display.to_string()), cwd: std::env::temp_dir(), ..chatty() });
    talk.engine.starts_by_npx();
    talk.ev(Ev::Start);
    talk
}

/// What the Thread was told about the size of what is fetched, in the order it was told.
fn fetching_told(talk: &Talk) -> Vec<(u32, bool)> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Fetching { mb, whole } = event { Some((*mb, *whole)) } else { None }).collect()
}

/// The red notes of the Thread, in the order they came.
fn red(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

fn overs(talk: &Talk) -> usize {
    talk.chat.iter().filter(|event| matches!(event, chat::Event::Over)).count()
}

#[test]
fn a_fetch_is_said_once_with_its_size_from_the_third_second_and_not_before() {
    let mut talk = claude_by_npx();
    talk.later(Duration::from_millis(2500));
    talk.ev(Ev::Tick);
    assert!(fetching_told(&talk).is_empty(), "a start that takes two seconds shows no card: {:?}", talk.chat);
    talk.later(Duration::from_secs(1));
    talk.ev(Ev::Tick);
    let told = fetching_told(&talk);
    assert_eq!(told.len(), 1, "{:?}", talk.chat);
    assert!(told[0].0 > 0, "the card of Claude Code knows how big its package is: {told:?}");
    for _ in 0..3 {
        talk.later(Duration::from_secs(1));
        talk.ev(Ev::Tick);
    }
    assert_eq!(fetching_told(&talk).len(), 1, "the size is told with the first count and not again: {:?}", talk.chat);
}

#[test]
fn a_fetch_that_is_being_said_is_not_given_up_on_at_two_minutes_and_is_at_fifteen_in_words_that_name_them() {
    let mut talk = claude_by_npx();
    talk.later(Duration::from_secs(3));
    talk.ev(Ev::Tick);
    assert_eq!(fetching_told(&talk).len(), 1, "{:?}", talk.chat);
    // Past the two minutes that a launcher that says nothing has: the card has been saying that it downloads, and the person can stop it.
    talk.later(Duration::from_secs(122));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(red(&talk).is_empty(), "a download that is going on is not a failure: {:?}", talk.chat);
    // At fifteen minutes it is given up on, and the words say how long it was waited for.
    talk.later(Duration::from_secs(14 * 60));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    let said = red(&talk);
    assert_eq!(said.len(), 1, "{:?}", talk.chat);
    assert!(said[0].starts_with("`npx` did not start the agent in 15m: "), "{said:?}");
    assert_eq!(overs(&talk), 1, "{:?}", talk.chat);
}

#[test]
fn stop_on_the_card_ends_the_start_and_says_it_was_stopped_and_not_that_it_failed() {
    let mut talk = claude_by_npx();
    talk.later(Duration::from_secs(4));
    talk.ev(Ev::Tick);
    assert_eq!(fetching_told(&talk).len(), 1, "{:?}", talk.chat);
    talk.says(chat::Input::Cancel);
    // The window reads this note back and says it in its own words (`adapters::Reason::Stopped`); it is the same note as of a download that Cursio's own install made and that was stopped.
    assert_eq!(red(&talk), [adapters::not_put_in_place_note(Reason::Stopped)], "{:?}", talk.chat);
    assert_eq!(talk.exit, Some(1), "{}", talk.plain());
    assert_eq!(overs(&talk), 1, "{:?}", talk.chat);
}

#[test]
fn a_cancel_before_any_card_was_shown_ends_nothing_for_there_was_no_stop_to_press() {
    let mut talk = claude_by_npx();
    talk.later(Duration::from_secs(1));
    talk.ev(Ev::Tick);
    talk.says(chat::Input::Cancel);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(red(&talk).is_empty(), "{:?}", talk.chat);
}
