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
