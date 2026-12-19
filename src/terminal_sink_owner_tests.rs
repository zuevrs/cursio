//! What a pane says to its server when it is let go of (`Terminal::drop`): that it is, unless the server that held it is gone: the number that a pane that went with the old server had may be a pane of
//! the server that is there now, and a word about it would reach that one. The windows are of GPUI's test platform and the session is a closed one, where what a pane asks is read as it is asked.

use super::*;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::{Appearance, Theme};
use crate::wire::PaneInfo;
use gpui_kit::{AppContext as _, Entity, TestAppContext};

fn attached_pane(id: u32, cx: &mut TestAppContext) -> (Session, Entity<Terminal>) {
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { scrollback: 1_000, ..pane_info_for_test(id) };
    let palette = Theme::new(Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, palette, cx)));
    session.unregister(id);
    (session, terminal)
}

/// What the pane asked of its session when the last handle of it was let go of.
fn said_when_let_go_of(terminal: Entity<Terminal>, cx: &mut TestAppContext) -> Vec<Request> {
    let _ = Session::take_said_for_test();
    drop(terminal);
    cx.update(|_| {});
    Session::take_said_for_test()
}

#[gpui_kit::test]
fn a_pane_that_went_with_its_server_is_let_go_of_without_a_word_to_the_server_that_is_there_now(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(81, cx);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.handle_events(vec![Incoming::Lost], cx)));
    let said = said_when_let_go_of(terminal, cx);
    assert!(!said.iter().any(|request| matches!(request, Request::Detach { .. })), "a pane that went with the old server said that it was let go of, to the new one ({} words)", said.len());
}

#[gpui_kit::test]
fn a_pane_that_is_there_says_that_it_is_let_go_of(cx: &mut TestAppContext) {
    let (_session, terminal) = attached_pane(82, cx);
    let said = said_when_let_go_of(terminal, cx);
    assert!(said.iter().any(|request| matches!(request, Request::Detach { pane: 82 })), "a pane that is there did not say that it was let go of ({} words)", said.len());
}
