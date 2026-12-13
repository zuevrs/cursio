//! What a pane's pump does with a burst of events that came at once, such as a saved Thread told again from its first row (`Terminal::flush_incoming_within`): the events are applied in
//! the order they came, a slice at a time, what is left waits at the front of the inbox, and what comes in between stands behind it. The rule is pinned by what is applied after each slice
//! and never by how long it took.

use super::*;
use crate::chat::{Event, Item};
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// A terminal that is attached to nothing: its inbox is filled by hand.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn begin(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    let begin = [Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&begin, cx)));
    cx.run_until_parked();
}

/// The program says these messages of the person, as a burst: they are in the inbox together.
fn put_in_inbox(cx: &mut TestAppContext, terminal: &Entity<Terminal>, names: impl IntoIterator<Item = String>) {
    cx.update(|cx| {
        let inbox = terminal.read(cx).inbox.clone();
        let mut inbox = inbox.lock().expect("the inbox");
        for name in names {
            let event = Event::User { text: name, queued: false, files: Vec::new() };
            inbox.push(Incoming::Chat(serde_json::to_string(&event).expect("an event is JSON")));
        }
    });
}

fn waiting(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| terminal.read(cx).inbox.lock().expect("the inbox").len())
}

/// The words of the messages that the Thread holds, in order.
fn said(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a Thread");
        log.items
            .iter()
            .filter_map(|item| match item {
                Item::User { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

fn slice(cx: &mut TestAppContext, terminal: &Entity<Terminal>, budget: Duration) -> bool {
    let more = cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.flush_incoming_within(budget, cx)));
    cx.run_until_parked();
    more
}

fn names(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|at| format!("{prefix} {at}")).collect()
}

#[gpui_kit::test]
fn a_burst_is_applied_a_slice_at_a_time_in_order_and_what_comes_between_stands_behind_it(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(91, cx);
    begin(cx, &terminal);
    let burst = INBOX_CHUNK * 3 + 5;
    put_in_inbox(cx, &terminal, names("early", burst));

    // A slice of no time still makes way: it applies one chunk and leaves the rest where it was.
    assert!(slice(cx, &terminal, Duration::ZERO), "events are left");
    assert_eq!(said(cx, &terminal), names("early", INBOX_CHUNK), "the first chunk is in, in the order it came");
    assert_eq!(waiting(cx, &terminal), burst - INBOX_CHUNK, "and the rest of the burst waits");

    // What comes while the burst is taken stands behind the burst, not in front of it.
    put_in_inbox(cx, &terminal, names("late", 2));
    let mut slices = 1;
    while slice(cx, &terminal, Duration::ZERO) {
        slices += 1;
    }
    slices += 1;
    assert_eq!(slices, 4, "three full chunks, and one of the five that were left of the burst and the two that came between");
    let mut want = names("early", burst);
    want.extend(names("late", 2));
    assert_eq!(said(cx, &terminal), want, "every event is in, once and in order");
    assert_eq!(waiting(cx, &terminal), 0, "and the inbox is empty");
    assert!(!slice(cx, &terminal, Duration::ZERO), "a look at an empty inbox has nothing left");
}

#[gpui_kit::test]
fn a_burst_that_fits_the_budget_is_one_slice_and_the_full_flush_takes_all_of_it_at_once(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(92, cx);
    begin(cx, &terminal);
    let burst = INBOX_CHUNK * 4;
    put_in_inbox(cx, &terminal, names("fits", burst));
    assert!(!slice(cx, &terminal, Duration::from_secs(3600)), "an hour is room for all of it: nothing is left");
    assert_eq!(said(cx, &terminal), names("fits", burst));

    put_in_inbox(cx, &terminal, names("whole", burst));
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx)));
    cx.run_until_parked();
    assert_eq!(waiting(cx, &terminal), 0, "`flush_incoming` is the whole of the inbox, as the callers that read what the pane holds expect");
    assert_eq!(said(cx, &terminal).len(), burst * 2);
}

#[test]
fn a_chunk_is_bounded_by_its_events_and_by_the_bytes_of_their_text_and_always_takes_the_first_event() {
    assert_eq!(chunk_length([]), 0, "no events, no chunk");
    assert_eq!(chunk_length(std::iter::repeat_n(100, 100)), INBOX_CHUNK, "small events: their number is the bound");
    assert_eq!(chunk_length(std::iter::repeat_n(0, 100)), INBOX_CHUNK, "events of no weight (a title, a bell) are bound by their number too");
    assert_eq!(chunk_length(std::iter::repeat_n(100, 5)), 5, "fewer events than the bound are all of the chunk");

    let sixty = 60 * 1024;
    let fit = INBOX_CHUNK_BYTES / sixty;
    assert!((2..INBOX_CHUNK).contains(&fit), "events of sixty kilobytes are a few to a chunk and not all {INBOX_CHUNK} of them");
    assert_eq!(chunk_length(std::iter::repeat_n(sixty, 100)), fit, "as many as the bytes hold");

    let half = INBOX_CHUNK_BYTES / 2;
    assert_eq!(chunk_length([half, half, 1]), 2, "a chunk that fills the bytes to the last one is whole, and the next event is not in it");
    assert_eq!(chunk_length([half, half + 1]), 1, "one byte over leaves the event out, and does not cut it");
    assert_eq!(chunk_length([10, 10, INBOX_CHUNK_BYTES, 10]), 2, "an event that no room is left for begins the next chunk");
    assert_eq!(chunk_length([INBOX_CHUNK_BYTES * 40, 1, 1]), 1, "the first event is taken however large, and so the pump never stops at one");
    assert_eq!(chunk_length([usize::MAX, usize::MAX]), 1, "the weights are added without overflow");
}

#[test]
fn a_told_thread_of_three_thousand_turns_is_taken_in_chunks_that_hold_every_event_once_and_none_past_the_bounds() {
    // What one turn tells: the person's words, an answer in pieces, a command and what it printed, a long reply.
    let turn = [120, 60, 80, 2_000, 150, 40_000, 90, 300, 60 * 1024, 70];
    let weights: Vec<usize> = (0..3000).flat_map(|_| turn).collect();
    assert_eq!(weights.len(), 30_000, "thirty thousand events");
    let (mut at, mut chunks) = (0, 0);
    while at < weights.len() {
        let length = chunk_length(weights[at..].iter().copied());
        assert!(length >= 1, "a chunk takes at least one event, or the pump never gets to the end");
        assert!(length <= INBOX_CHUNK, "a chunk of {length} events is over the bound of {INBOX_CHUNK}");
        let bytes: usize = weights[at..at + length].iter().sum();
        assert!(length == 1 || bytes <= INBOX_CHUNK_BYTES, "a chunk of {length} events holds {bytes} bytes, over {INBOX_CHUNK_BYTES}");
        at += length;
        chunks += 1;
    }
    assert_eq!(at, weights.len(), "every event is in a chunk, once and in order");
    assert!(chunks >= weights.len().div_ceil(INBOX_CHUNK), "no chunk is larger than the bound, so there are at least {} of them", weights.len().div_ceil(INBOX_CHUNK));
}

#[gpui_kit::test]
fn a_burst_of_long_events_is_applied_a_chunk_of_bytes_at_a_time_in_order(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(93, cx);
    begin(cx, &terminal);
    let burst: Vec<String> = (0..10).map(|at| format!("{at:02} {}", "x".repeat(60 * 1024))).collect();
    put_in_inbox(cx, &terminal, burst.clone());

    // Sixty kilobytes of text and a little more for each event: four of them are under the bytes of a chunk and five are over.
    assert!(slice(cx, &terminal, Duration::ZERO), "events are left");
    assert_eq!(said(cx, &terminal), burst[..4], "the first chunk is four events, though the bound of events is {INBOX_CHUNK}");
    assert_eq!(waiting(cx, &terminal), 6);
    assert!(slice(cx, &terminal, Duration::ZERO));
    assert_eq!(said(cx, &terminal), burst[..8], "the next four follow the first four");
    assert!(!slice(cx, &terminal, Duration::ZERO), "the last two make the last chunk, and nothing is left");
    assert_eq!(said(cx, &terminal), burst, "every event is in, once and in order");
    assert_eq!(waiting(cx, &terminal), 0);
}
