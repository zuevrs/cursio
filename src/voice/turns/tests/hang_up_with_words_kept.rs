//! A person who asks to hang up while words wait for them (`machine.rs`: `finished`; `machine/editing.rs`: `unsent`): first words that came to nothing (`KeptWhy::Partial`), or a message that the
//! Thread refused (`KeptWhy::NotSent`). The call ends as the person asked and nothing is handed to the Thread for it, as a request to hang up is no message for an agent; the words that waited are
//! still the person's, and the window, which asks what the end takes away only after the engine has ended itself, is given them to keep over the field of the Thread (`Shell::finish_call`). Run with
//! no devices and a clock that only moves when the test says. The words are made up for the tests, and nothing here says what a recognizer does with a real voice.

use super::super::*;
use super::fixtures::*;
use super::heard_in_a_loss::{HEARD, opened_by, partly};
use super::kept_in_a_loss::opened;
use super::next_phrase::{listening, waiting};

/// What the person says to end the call.
const HANG_UP: &str = "End the call.";
/// A message that the Thread refused, and that waits for the person.
const REFUSED: &str = "Open the settings.";

/// The beats go on, a second apart, while a phrase that was said in full waits out its grace period and after it.
fn beats_from(b: &mut Bench, from: u64) {
    for ms in [from, from + 1000, from + 2000, from + 3000, from + 20_000] {
        b.at(ms, Input::Tick);
    }
}

/// The beats go on, half a second apart, until the phrase that waits has gone to the Thread: the turn that it was handed over as, and when.
fn goes_from(b: &mut Bench, from: u64) -> (TurnId, u64) {
    for step in 0..40 {
        let at = from + step * 500;
        for effect in b.at(at, Input::Tick) {
            if let Effect::Submit { turn, .. } = effect {
                return (turn, at);
            }
        }
    }
    panic!("the phrase did not go: {:?}", b.snap(from + 20_000));
}

#[test]
fn a_hang_up_said_after_first_words_that_came_to_nothing_ends_the_call_and_sends_nothing_and_they_are_handed_over() {
    let (mut b, first) = listening();
    b.at(300, words(first, HEARD));
    // The recognizer ends by itself with nothing to say: the first words are kept to write over, and the call listens again.
    b.at(16_000, said(first, ""));
    assert_eq!(b.snap(16_000).kept, partly(HEARD));
    let second = opened_by(&b.at(16_100, Input::Tick));
    b.at(16_400, words(second, "end the call"));
    b.at(16_700, said(second, HANG_UP));
    beats_from(&mut b, 17_000);
    assert_eq!(b.phase(), Phase::Ended(End::Person), "the person asked for the end, and the first words that wait do not hold it back");
    assert!(b.submitted().is_empty(), "the request is no message for the agent, and the first words are never sent: {:?}", b.submitted());
    assert_eq!(b.m.unsent().as_deref(), Some(HEARD), "the end is asked what it takes away after the engine ended itself, and the first words are the person's still");
    assert_eq!(opened(&b), 2, "and no microphone was opened for anything after it");
}

#[test]
fn a_hang_up_said_while_a_message_that_the_thread_refused_waits_ends_the_call_and_hands_it_over_without_sending_it_again() {
    let (mut b, _, _) = waiting();
    let (turn, at) = goes_from(&mut b, 2000);
    b.at(at + 100, Input::Sent { turn, outcome: Submitted::Refused(Refusal::Busy) });
    assert_eq!(b.snap(at + 100).kept, Some(Kept { text: REFUSED.into(), why: KeptWhy::NotSent(Refusal::Busy) }));
    // The call does not listen again by itself after words that did not go: the person asks it to, and says what they came to say.
    let id = opened_by(&b.at(at + 200, Input::Listen));
    b.at(at + 500, words(id, "end the call"));
    b.at(at + 800, said(id, HANG_UP));
    beats_from(&mut b, at + 1000);
    assert_eq!(b.phase(), Phase::Ended(End::Person));
    assert_eq!(b.submitted().len(), 1, "nothing was sent for the request, and what was refused was not sent again: {:?}", b.submitted());
    assert_eq!(b.m.unsent().as_deref(), Some(REFUSED), "the refused message is the person's to have over the field of the Thread");
}
