//! What a query asks of a Thread (`rank`): a query of one word is settled by the words that the Thread holds, with no look at its messages, and says of a Thread what a look at
//! every message of it says. The work is counted in messages looked at, never timed.

use super::*;

/// The word `con` is 10 in this vocabulary, `config` 11 and `context` 12: the range 10..13 is the beginning `con`.
fn beginning(exact: bool) -> Span {
    Span { lo: if exact { 10 } else { 11 }, hi: 13, exact }
}

fn message(words: &[u32]) -> Box<[u32]> {
    let mut words = words.to_vec();
    words.sort_unstable();
    words.dedup();
    words.into_boxed_slice()
}

fn held_by(messages: &[Box<[u32]>]) -> Box<[u32]> {
    let mut all: Vec<u32> = messages.iter().flat_map(|message| message.iter().copied()).collect();
    all.sort_unstable();
    all.dedup();
    all.into_boxed_slice()
}

/// A Thread of three messages: `context` in the second, and in the third either the word `con` itself or `config`.
fn thread(itself: bool) -> Vec<Box<[u32]>> {
    vec![message(&[0, 1, 2]), message(&[3, 12]), message(&[4, if itself { 10 } else { 11 }])]
}

#[test]
fn a_common_beginning_is_settled_for_twenty_thousand_threads_without_a_look_at_a_message() {
    let spans = [beginning(true)];
    let mut looked = 0;
    let mut found = Vec::new();
    for at in 0..20_000usize {
        let messages = thread(at % 7 == 0);
        let held = held_by(&messages);
        let standing = standing(&held, &messages, 0, &spans, &mut looked).expect("every Thread says the beginning");
        found.push((at, standing));
    }
    assert_eq!(looked, 0, "no message was looked at, whatever the number of Threads");
    assert_eq!(found.len(), 20_000);
    assert!(found.iter().all(|(at, (exact, place))| *exact == usize::from(at % 7 == 0) && place.is_none()), "the word itself is what ranks a Thread, and no place is known yet");
}

#[test]
fn what_is_settled_by_the_words_a_thread_holds_is_what_a_look_at_every_message_says() {
    for spans in [[beginning(true)], [beginning(false)], [Span { lo: 12, hi: 13, exact: true }], [Span { lo: 10, hi: 11, exact: true }]] {
        for itself in [false, true] {
            let messages = thread(itself);
            let held = held_by(&messages);
            let mut counted = 0;
            let settled = standing(&held, &messages, 0, &spans, &mut counted);
            let mut looked = 0;
            let read = best_message(&messages, 0, &spans, &mut looked, &|_| true);
            assert_eq!(settled.map(|(exact, _)| exact), read.map(|(exact, _)| exact), "{itself}: {:?}", (spans[0].lo, spans[0].exact));
            assert_eq!(settled.is_some(), read.is_some());
            assert_eq!(looked, messages.len(), "a Thread that is read is read through, to find the best message of it");
        }
    }
}

#[test]
fn the_message_that_is_shown_is_the_first_with_the_word_itself_or_else_the_first_with_the_beginning() {
    let spans = [beginning(true)];
    let mut looked = 0;
    assert_eq!(best_message(&thread(true), 0, &spans, &mut looked, &|_| true), Some((1, 2)), "the word itself in the third, though `context` came before");
    assert_eq!(best_message(&thread(false), 0, &spans, &mut looked, &|_| true), Some((0, 1)), "no message has the word itself: the first that begins with it");
    assert_eq!(looked, 6);
}

#[test]
fn words_said_apart_are_no_hit_and_a_query_of_two_words_looks_at_the_messages() {
    let spans = [Span { lo: 10, hi: 11, exact: true }, Span { lo: 12, hi: 13, exact: true }];
    let apart = vec![message(&[1, 10]), message(&[2, 12])];
    let together = vec![message(&[1]), message(&[2, 10, 12])];
    let mut looked = 0;
    assert_eq!(standing(&held_by(&apart), &apart, 0, &spans, &mut looked), None, "the words were said in two messages, and no message says both");
    assert_eq!(looked, 2, "the Thread holds both words, so its messages are looked at");
    assert_eq!(standing(&held_by(&together), &together, 0, &spans, &mut looked), Some((2, Some(1))));
}

#[test]
fn a_thread_that_lacks_a_word_is_passed_over_before_its_messages() {
    let messages = vec![message(&[1, 10]), message(&[2, 3])];
    let spans = [Span { lo: 10, hi: 11, exact: true }, Span { lo: 12, hi: 13, exact: true }];
    let mut looked = 0;
    assert!(!passes(&held_by(&messages), &spans));
    assert_eq!(standing(&held_by(&messages), &messages, 0, &spans, &mut looked), None);
    assert_eq!(looked, 0);
}

#[test]
fn a_thread_whose_first_message_is_left_out_is_read_for_the_rest() {
    // The first ask of a Thread that the list has by its title does not find it (`search_beyond`): the word is in that message only, or in a later one too.
    let spans = [beginning(true)];
    let only_first = vec![message(&[10]), message(&[1])];
    let later_too = vec![message(&[10]), message(&[1, 12])];
    let mut looked = 0;
    assert_eq!(standing(&held_by(&only_first), &only_first, 1, &spans, &mut looked), None);
    assert_eq!(looked, 1, "the rest of it was looked at, since the words it holds are not enough to say");
    assert_eq!(standing(&held_by(&later_too), &later_too, 1, &spans, &mut looked), Some((0, Some(1))));
    assert_eq!(standing(&held_by(&later_too), &later_too, 0, &spans, &mut looked), Some((1, None)), "with nothing left out the words it holds say it, and the word itself is in the first");
}
