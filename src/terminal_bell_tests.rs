//! How often a pane tells its window that a program rang the bell (`Terminal::handle_events`): once for what the window takes in one look, however many
//! rings it holds, and again for the rings of the next look. The window answers each tell by looking at the pane, marking its tab and, when the window is
//! away, asking the system for a banner, so a program that prints a binary file made the thread that draws do that for each of thousands of rings a second.

use super::*;
use crate::theme::{Appearance, Theme};
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::{AppContext as _, Entity, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;

/// A terminal that is attached to nothing, and how many times it has told its window of a bell.
fn pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>, Rc<Cell<u32>>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), palette, cx)));
    session.unregister(id);
    let told = Rc::new(Cell::new(0));
    cx.update(|cx| {
        let told = told.clone();
        cx.subscribe(&terminal, move |_, event: &TerminalEvent, _| {
            if matches!(event, TerminalEvent::Bell) {
                told.set(told.get() + 1);
            }
        })
        .detach();
    });
    (session, terminal, told)
}

fn tell(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(events, cx)));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_rings_that_a_look_takes_are_one_bell_and_the_next_look_has_its_own(cx: &mut TestAppContext) {
    let (_session, terminal, told) = pane(71, cx);
    assert!(cx.update(|cx| terminal.read(cx).bell.is_none()), "a pane that was not rung has no bell");
    let ring = || Incoming::Pty(PtyEvent::Bell);

    tell(cx, &terminal, vec![ring(), ring(), Incoming::Pty(PtyEvent::Title("a title".to_string())), ring(), ring()]);
    assert_eq!(told.get(), 1, "four rings in one look, with a title between them, are one bell for the window");
    assert!(cx.update(|cx| terminal.read(cx).bell.is_some()), "and the pane remembers that it rang");

    tell(cx, &terminal, vec![ring()]);
    assert_eq!(told.get(), 2, "a ring in the next look is a bell again");
}

#[gpui_kit::test]
fn the_bytes_of_a_program_that_rings_thousands_of_times_reach_the_window_as_one_bell(cx: &mut TestAppContext) {
    let (_session, terminal, told) = pane(72, cx);
    // What a person gets from `cat` of a binary file: a ring in every few bytes, with words between.
    let mut bytes = Vec::new();
    for line in 0..2_000 {
        bytes.extend_from_slice(format!("line {line:05}\x07\x07\x07\x07\r\n\x07").as_bytes());
    }
    cx.update(|cx| {
        for piece in bytes.chunks(4096) {
            terminal.read(cx).sink.feed(piece);
        }
        terminal.update(cx, |terminal, cx| terminal.flush_incoming(cx));
    });
    cx.run_until_parked();
    assert_eq!(told.get(), 1, "ten thousand rings came in, and the window heard one");
}
