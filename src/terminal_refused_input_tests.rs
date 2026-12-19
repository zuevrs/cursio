//! What a pane does with what a person types or pastes while the window knows that the line to its server is being mended or is gone (`Terminal::input_typed`): nothing is sent and nothing is
//! kept (`Session::input`), so nothing on the screen changes either. The history that the person scrolled back to read and the lines that they selected to copy are where they were, and
//! nothing that was refused is said again when the line is back. What is kept for later (the keys of a pane whose agent sleeps, or whose shell is not asked for yet) still takes the view
//! to the live screen and ends the selection, as it did. The windows are of GPUI's test platform and the session is a closed one that the test tells by hand.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

/// How far back the person scrolled, in rows.
const BACK: usize = 12;

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 1_000, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

fn hear(terminal: &Entity<Terminal>, cx: &mut TestAppContext, incoming: Incoming) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![incoming], cx)));
}

/// The pane has sixty lines of history behind its screen, the person scrolled `BACK` rows up into it and selected the first words of a line there.
fn read_and_selected(terminal: &Entity<Terminal>, cx: &mut TestAppContext) {
    cx.update(|cx| {
        let pane = terminal.read(cx);
        let lines: String = (0..60).map(|n| format!("line {n}\r\n")).collect();
        pane.sink.feed(lines.as_bytes());
        pane.scroll(Scroll::Delta(BACK as i32));
        let mut term = pane.term.lock();
        let line = Line(-(BACK as i32) + 3);
        let mut selection = Selection::new(SelectionType::Simple, Point::new(line, Column(0)), Side::Left);
        selection.update(Point::new(line, Column(5)), Side::Right);
        term.selection = Some(selection);
    });
}

/// How far back the pane is scrolled, and whether anything is selected.
fn view_of(terminal: &Entity<Terminal>, cx: &mut TestAppContext) -> (usize, bool) {
    cx.update(|cx| {
        let term = terminal.read(cx).term.lock();
        (term.grid().display_offset(), term.selection.is_some())
    })
}

#[gpui_kit::test]
fn what_is_typed_or_pasted_while_the_line_is_cut_is_sent_nowhere_and_changes_nothing_on_the_screen(cx: &mut TestAppContext) {
    for (id, cut) in [(71, "mended"), (72, "lost")] {
        let (_session, terminal) = attached_pane(id, cx);
        read_and_selected(&terminal, cx);
        assert_eq!(view_of(&terminal, cx), (BACK, true), "{cut}: the person is reading with a selection");
        hear(&terminal, cx, if cut == "lost" { Incoming::Lost } else { Incoming::Reconnecting });
        assert!(!cx.update(|cx| terminal.read(cx).input_typed(b"x".as_slice())), "{cut}: a key is not sent while the line is cut");
        assert_eq!(view_of(&terminal, cx), (BACK, true), "{cut}: a key that goes nowhere does not take the pane from what the person was reading");
        cx.update(|cx| terminal.read(cx).paste("one\ntwo\n"));
        assert_eq!(view_of(&terminal, cx), (BACK, true), "{cut}: a paste that goes nowhere leaves the history and the selection as they were");
    }
}

#[gpui_kit::test]
fn what_was_refused_while_the_line_was_cut_is_not_said_again_when_it_is_back(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(73, cx);
    hear(&terminal, cx, Incoming::Reconnecting);
    cx.update(|cx| {
        let pane = terminal.read(cx);
        assert!(!pane.input_typed(b"ls\r".as_slice()));
        pane.paste("one\ntwo\n");
        assert_eq!(pane.written_bytes().len(), 2, "the pane was asked to send the two");
        assert!(pane.held_typing().is_empty() && pane.kept_for_wake().is_none(), "and it keeps nothing of them");
    });
    hear(&terminal, cx, Incoming::Reconnected);
    hear(&terminal, cx, Incoming::Reconnecting);
    hear(&terminal, cx, Incoming::Reconnected);
    cx.update(|cx| {
        let pane = terminal.read(cx);
        assert_eq!(pane.written_bytes().len(), 2, "a line that is back, and back again, says nothing that was typed while it was away");
        assert!(pane.held_typing().is_empty() && pane.kept_for_wake().is_none());
    });
}

#[gpui_kit::test]
fn a_paste_that_waits_for_a_word_is_not_sent_by_a_break_or_by_the_end_of_it_and_is_refused_once_when_the_line_is_cut(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(76, cx);
    let theme = Theme::new(Appearance::Dark);
    let (_handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| crate::view::TerminalView::new(terminal.clone(), theme, gpui_kit::px(13.0), window, cx))
        })
        .expect("a window")
    });
    let waiting = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).pending_paste.clone());
    let asked = |cx: &mut TestAppContext| cx.update(|cx| terminal.read(cx).written_bytes().len());
    // Two lines, with bracketed paste off: the card asks before the lines run.
    cx.update(|cx| view.update(cx, |view, cx| view.paste_string("echo one\necho two\n", cx)));
    assert_eq!(waiting(cx).as_deref(), Some("echo one\necho two\n"), "the paste waits for a word");
    assert_eq!(asked(cx), 0, "and the pane was asked for nothing");
    // The line breaks and is mended while it waits: nothing sends it, and it is still the person's to say.
    hear(&terminal, cx, Incoming::Reconnecting);
    hear(&terminal, cx, Incoming::Reconnected);
    assert_eq!(waiting(cx).as_deref(), Some("echo one\necho two\n"));
    assert_eq!(asked(cx), 0, "a break and the end of it send nothing that waits");
    // The person says yes while the line is cut: the pane is asked once, the line refuses it, and nothing is kept for the line that comes back.
    hear(&terminal, cx, Incoming::Reconnecting);
    cx.update(|cx| view.update(cx, |view, cx| view.confirm_paste(cx)));
    assert_eq!(waiting(cx), None);
    assert_eq!(asked(cx), 1, "the pane was asked to send it, once");
    hear(&terminal, cx, Incoming::Reconnected);
    hear(&terminal, cx, Incoming::Reconnecting);
    hear(&terminal, cx, Incoming::Reconnected);
    assert_eq!(asked(cx), 1, "and it is not asked again when the line is back");
    assert!(cx.update(|cx| terminal.read(cx).held_typing().is_empty() && terminal.read(cx).kept_for_wake().is_none()));
}

#[gpui_kit::test]
fn typing_that_is_kept_for_a_wake_still_takes_the_pane_to_the_live_screen_and_ends_the_selection(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(74, cx);
    read_and_selected(&terminal, cx);
    cx.update(|cx| terminal.read(cx).hold_typing_for_wake());
    assert!(!cx.update(|cx| terminal.read(cx).input_typed(b"x".as_slice())), "kept for the agent that is coming back, and not sent now");
    assert_eq!(cx.update(|cx| terminal.read(cx).kept_for_wake()), Some(b"x".to_vec()));
    assert_eq!(view_of(&terminal, cx), (0, false), "a key that is kept is a key that was typed: the pane is at the live screen and nothing is selected");
}

#[gpui_kit::test]
fn typing_that_is_kept_for_the_start_of_a_pane_still_takes_it_to_the_live_screen_and_ends_the_selection(cx: &mut TestAppContext) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, 75, None, None, 1_000, palette, cx)));
    session.unregister(75);
    read_and_selected(&terminal, cx);
    assert!(!cx.update(|cx| terminal.read(cx).input_typed(b"x".as_slice())), "not sent: the shell is not asked for yet");
    assert_eq!(cx.update(|cx| terminal.read(cx).held_typing()), b"x".to_vec(), "it is kept for the start");
    assert_eq!(view_of(&terminal, cx), (0, false));
}
