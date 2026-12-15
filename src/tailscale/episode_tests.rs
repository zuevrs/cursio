//! The episode of a failure that `ask_once` asks the status of Tailscale for (`end_episode`, `clear_episode`, `note_for`): what the answer of a query that comes back
//! after the connection did is kept for. The map is one for the whole process, so each test names a computer of its own.

use super::*;
use std::sync::Arc;

type Told = Arc<std::sync::Mutex<Vec<Option<String>>>>;

/// A waiter that writes down what it is told.
fn waiter(told: &Told) -> Waiter {
    let told = told.clone();
    Box::new(move |note| told.lock().unwrap().push(note))
}

/// The episode of `name` as `ask_once` leaves it while its query is on the way: running, with one that waits for the answer.
fn running(name: &str) -> Told {
    let told = Told::default();
    episodes().lock().unwrap().insert(name.to_string(), Episode::Running(vec![waiter(&told)]));
    told
}

/// The query comes back with `note`: what the thread of `ask_once` does with it.
fn comes_back(name: &str, note: &str) {
    let note = Some(note.to_string());
    for one in end_episode(name, note.clone()) {
        one(note.clone());
    }
}

#[test]
fn an_answer_that_comes_back_after_the_connection_did_is_not_kept_for_the_next_failure() {
    let name = "episode-after-the-connection";
    let told = running(name);
    // The connection comes up while the query is still on the way: that failure is over (`clear_episode`).
    clear_episode(name);
    comes_back(name, "devbox is asleep or off (Tailscale lists it as offline)");
    assert_eq!(note_for(name), None, "the answer is about a failure that is over, and a note that is said of the next one is wrong");
    assert!(!episodes().lock().unwrap().contains_key(name), "so the next failure asks for itself (`ask_once` asks where there is no episode)");
    assert!(told.lock().unwrap().is_empty(), "nobody is told of a failure that was over");
}

#[test]
fn an_answer_that_comes_back_in_its_own_episode_is_kept_and_told_to_every_one_that_waited() {
    let name = "episode-in-its-own";
    let first = running(name);
    // A second asker of the same failure waits for the same query: `ask_once` adds it to the episode that runs.
    let second = Told::default();
    match episodes().lock().unwrap().get_mut(name) {
        Some(Episode::Running(waiters)) => waiters.push(waiter(&second)),
        _ => panic!("the episode is running"),
    }
    comes_back(name, "box is asleep or off");
    let said = Some("box is asleep or off".to_string());
    assert_eq!(*first.lock().unwrap(), std::slice::from_ref(&said));
    assert_eq!(*second.lock().unwrap(), std::slice::from_ref(&said));
    assert_eq!(note_for(name), said, "the note stays for the rest of the episode");
    clear_episode(name);
    assert_eq!(note_for(name), None, "and goes with the connection");
}

#[test]
fn an_episode_that_has_its_answer_keeps_the_one_that_its_waiters_were_told() {
    let name = "episode-two-queries";
    // A failure was cleared and the next one asked while the first query was still on the way: two queries ask for the one name. The one that is back first answers the episode,
    // and what the other says is not written over it, so that the note that is read is the one that was told.
    let told = running(name);
    comes_back(name, "first");
    comes_back(name, "second");
    assert_eq!(note_for(name).as_deref(), Some("first"));
    assert_eq!(*told.lock().unwrap(), [Some("first".to_string())]);
    clear_episode(name);
}

#[test]
fn an_episode_whose_query_cannot_be_started_is_taken_back_so_that_the_next_ask_starts_it_again() {
    let name = "episode-no-thread";
    {
        // The system has no thread to give.
        let _refused = crate::testkit::server::threads::refuse("tailscale");
        ask_once(name, "me@devbox", |_| {});
    }
    assert!(!episodes().lock().unwrap().contains_key(name), "an episode that no thread is at would run for ever, and every later ask would only join it");
}

#[test]
fn a_running_episode_is_taken_back_without_telling_those_that_waited_and_one_with_its_answer_is_kept() {
    let (lost, answered) = ("episode-taken-back", "episode-kept");
    let told = running(lost);
    forget_running(lost);
    assert!(!episodes().lock().unwrap().contains_key(lost));
    assert!(told.lock().unwrap().is_empty(), "those that waited are let go of and not told");
    running(answered);
    comes_back(answered, "box is asleep or off");
    forget_running(answered);
    assert_eq!(note_for(answered).as_deref(), Some("box is asleep or off"), "an episode that has its answer is not a lost one");
    clear_episode(answered);
}
