//! What a pane's pump does with a burst of events that came at once, such as a saved Thread told again from its first row (`Terminal::flush_incoming_within`): the events are applied in
//! the order they came, a slice at a time, what is left waits in the pane ahead of whatever comes in between, and a sender that is faster than the window is held back to a named size of
//! chat text that nobody has applied yet (`Proxy::wait_for_room`). The rule is pinned by what is applied after each slice and never by how long it took.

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

/// How many events wait to be applied: the rest of the burst that the pane holds, and what the reader put into the inbox after it. MENDED to the new fact that what is left of a burst waits in
/// the pane and is no longer put back at the front of the inbox: the count is of both, and the rule that is pinned (nothing is lost, the order is kept) is the same.
fn waiting(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    cx.update(|cx| {
        let terminal = terminal.read(cx);
        terminal.rest.len() + terminal.inbox.lock().expect("the inbox").len()
    })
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

/// A sender that is faster than the window: it asks the reader's question for room before each event, as the reader does before each frame, and puts the event in at once. It says the most
/// that was waiting unapplied after any event, which is what a Thread told again fills the inbox with where nobody asks.
fn fast_sender(proxy: Proxy, events: usize, most: usize, padding: usize) -> std::thread::JoinHandle<usize> {
    std::thread::spawn(move || {
        let mut peak = 0;
        for at in 0..events {
            proxy.wait_for_room(most, Duration::from_secs(60));
            let event = Event::User { text: format!("fast {at}{}", " ".repeat(padding)), queued: false, files: Vec::new() };
            proxy.send(Incoming::Chat(serde_json::to_string(&event).expect("an event is JSON")));
            peak = peak.max(proxy.unapplied());
        }
        peak
    })
}

#[gpui_kit::test]
fn a_sender_that_is_faster_than_the_window_is_held_to_a_named_size_and_none_of_what_it_says_is_lost(cx: &mut TestAppContext) {
    let (_session, terminal) = pane(94, cx);
    begin(cx, &terminal);
    let proxy = cx.update(|cx| terminal.read(cx).sink.proxy_for_test());
    let (events, padding, most) = (2_000, 1_000, 64 * 1024);
    let sender = fast_sender(proxy.clone(), events, most, padding);
    // The window takes one chunk a slice, and the sender has no work between its events: left alone it has said all of the two megabytes before the window has applied a tenth of them.
    while !sender.is_finished() {
        slice(cx, &terminal, Duration::ZERO);
    }
    let peak = sender.join().expect("the sender ran to its end");
    while slice(cx, &terminal, Duration::ZERO) {}

    let one_event = padding + 200;
    assert!(peak <= most + one_event, "{peak} bytes of chat text waited at once: the size that the reader holds to is {most}, and one event more");
    let said = said(cx, &terminal);
    assert_eq!(said.len(), events, "every event is heard");
    assert!(said.iter().enumerate().all(|(at, text)| text.trim_end() == format!("fast {at}")), "once, and in the order that it was said");
    assert_eq!(proxy.unapplied(), 0, "and nothing is left counted when the window has taken up all of it");
}

#[test]
fn the_reader_holds_back_only_while_more_is_unapplied_than_the_named_size_and_ends_the_wait_at_its_patience() {
    let (tx, _rx) = unbounded();
    let proxy = Proxy::buffered(tx, Arc::default(), Arc::default());
    assert!(proxy.wait_for_room(100, Duration::from_secs(60)), "nothing waits: the reader does not wait either");

    proxy.send(Incoming::Chat("x".repeat(101)));
    proxy.send(Incoming::Pty(PtyEvent::Title("a title weighs nothing".into())));
    assert_eq!(proxy.unapplied(), 101, "the text of a chat event is counted, and no other event");
    let began = Instant::now();
    assert!(!proxy.wait_for_room(100, Duration::from_millis(30)), "over the size, and nobody takes it up: the patience ends the wait, and the reader goes on");
    assert!(began.elapsed() >= Duration::from_millis(30), "and it waited for as long as it was to");

    proxy.took(2);
    assert!(proxy.wait_for_room(100, Duration::from_secs(60)), "a window that took up a little has made room: no wait");
    proxy.took(1_000_000);
    assert_eq!(proxy.unapplied(), 0, "what was never counted (a test fills the inbox by hand) does not take the count below nothing");
}
