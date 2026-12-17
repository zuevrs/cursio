//! How a list is asked for and what a failure costs it: one question at a time, none for a picture that was asked, none sooner than the gap, nothing from an answer that is old, and a failure that
//! stands until it is mended.

use std::time::{Duration, Instant};

use super::document::Doc;
use super::provider::{Fault, GAP, Kind, Next, PATIENCE, Provider};
use super::snapshot::Known;

fn doc() -> Doc {
    Doc::default()
}

fn error(words: &str) -> Fault {
    Fault { kind: Kind::Error, why: words.to_string() }
}

/// The question with this token is sent for the picture, which must be due.
fn ask(provider: &mut Provider, token: u64, fingerprint: u64, now: Instant) -> u64 {
    assert_eq!(provider.next(fingerprint, now), Next::Ask, "a question is due");
    provider.sent(token, fingerprint, Known::default(), now);
    token
}

#[test]
fn a_picture_is_asked_once_and_not_again_until_it_changes() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    let token = ask(&mut provider, 1, 1, start);
    assert!(provider.answered(token, Ok(doc())));
    assert_eq!(provider.next(1, start + Duration::from_secs(60)), Next::Nothing, "the same picture is not asked again, however often the window is drawn");
    assert!(matches!(provider.next(2, start + Duration::from_secs(60)), Next::Ask), "another picture is");
}

#[test]
fn there_is_one_question_out_and_a_change_waits_for_its_answer() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    let token = ask(&mut provider, 2, 1, start);
    assert!(matches!(provider.next(2, start + Duration::from_millis(10)), Next::Later(_)), "the picture changed while a question is out: wait");
    assert!(provider.answered(token, Ok(doc())));
    assert_eq!(provider.next(2, start + Duration::from_millis(10)), Next::Later(start + GAP), "and the next question is not sooner than the gap");
    assert!(matches!(provider.next(2, start + GAP), Next::Ask));
}

#[test]
fn an_answer_that_is_not_to_the_question_that_is_out_counts_for_nothing() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    let first = ask(&mut provider, 3, 1, start);
    assert!(!provider.answered(first + 7, Ok(doc())), "a token that was never sent");
    assert!(provider.out().is_some() && provider.active().is_none());
    assert!(provider.expire(start + PATIENCE));
    assert!(!provider.answered(first, Ok(doc())), "an answer that comes after the window gave up changes nothing");
    assert!(provider.active().is_none() && provider.fault().is_some_and(|fault| fault.kind == Kind::Slow));
}

#[test]
fn a_question_that_is_not_answered_in_time_is_a_failure_and_one_that_is_answered_is_not() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    ask(&mut provider, 4, 1, start);
    assert!(!provider.expire(start + PATIENCE - Duration::from_millis(1)));
    assert_eq!(provider.next(1, start), Next::Later(start + PATIENCE), "the window looks again when patience is out");
    assert!(provider.expire(start + PATIENCE));
    assert_eq!(provider.fault().map(|fault| fault.why.as_str()), Some("it did not answer in time"));
}

#[test]
fn a_failure_takes_the_list_with_it_and_nothing_is_asked_again_by_itself() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    let token = ask(&mut provider, 5, 1, start);
    assert!(provider.answered(token, Ok(doc())));
    assert!(provider.active().is_some(), "a list that stands");
    let token = ask(&mut provider, 6, 2, start + GAP);
    assert!(provider.active().is_some(), "while a question is out the list that stands is drawn, so that nothing flickers");
    assert!(provider.answered(token, Err(error("boom"))));
    assert!(provider.active().is_none(), "a plugin that failed has no list: the window's own is drawn at once");
    assert_eq!(provider.fault().map(|fault| fault.why.as_str()), Some("boom"));
    assert_eq!(provider.next(3, start + Duration::from_secs(600)), Next::Nothing, "and it is not asked again by itself, whatever changes");
}

#[test]
fn try_again_and_a_restart_forget_the_failure_and_ask_the_picture_as_it_is() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    let token = ask(&mut provider, 7, 1, start);
    assert!(provider.answered(token, Err(error("boom"))));
    provider.retry();
    assert!(provider.fault().is_none() && matches!(provider.next(1, start + Duration::from_secs(1)), Next::Ask), "the same picture is asked again after Try again");
    let token = ask(&mut provider, 8, 1, start + Duration::from_secs(1));
    assert!(provider.answered(token, Ok(doc())));
    provider.restarted();
    assert!(provider.active().is_none(), "what stood is not trusted for new code");
    assert!(matches!(provider.next(1, start + Duration::from_secs(2)), Next::Ask));
}

#[test]
fn retry_does_nothing_where_nothing_failed() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    let token = ask(&mut provider, 9, 1, start);
    provider.retry();
    assert!(provider.is_out(), "a question that is out stays out");
    assert!(provider.answered(token, Ok(doc())));
    provider.retry();
    assert_eq!(provider.next(1, start + GAP), Next::Nothing, "and a list that stands is not asked for again");
}

#[test]
fn what_a_document_was_made_for_stays_with_it() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    provider.sent(1, 9, Known::of(&[("t1", &[])]), start);
    assert!(provider.answered(1, Ok(doc())));
    let standing = provider.active().expect("a list");
    assert!(standing.known.has_thread("t1") && !standing.known.has_thread("t2"), "the Threads that it was told of, and so the ones that are new since");
}

#[test]
fn the_question_that_is_out_can_say_what_it_told() {
    let (mut provider, start) = (Provider::new(), Instant::now());
    provider.sent(5, 9, Known::of(&[("t1", &["p1"])]), start);
    assert!(provider.known_of(5).is_some_and(|known| known.has_pane("t1", "p1")));
    assert!(provider.known_of(6).is_none(), "an answer to another question is held to nothing");
    assert!(provider.answered(5, Ok(doc())));
    assert!(provider.known_of(5).is_none(), "and one that was answered is not out");
}
