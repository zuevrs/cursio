//! What the bar over a Manager's field does with the ask of a helper that is a Thread (`b180`, `build26_family_bar_buttons`). A real window of
//! GPUI's test platform: the Manager's Thread in front, and behind it the Thread of a helper that it started, whose stand-in program tells
//! what an agent tells when it asks leave to run a command with three offers. No agent runs.

use super::*;
use crate::chat::AskKind;
use crate::chat_ui::{ChatEvent, ChatView};
use crate::wire::AgentState;
use crate::workspace::overview::answer_tests::{asks, told};
use crate::workspace::overview::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The panes of one test are its own: what a Thread has written is kept by the whole test process under its pane, so no other test of the
/// window group reads these words.
const MANAGER: PaneId = 1200;
const HELPER: PaneId = 1201;

/// A window with the Manager's Thread in front and, in a tab behind it, the Thread of the helper it started, which asks leave to run
/// `cargo test` with the offers `Allow once`, `Allow always` and `Reject`.
fn window_with_an_asking_helper(cx: &mut TestAppContext) -> Opened {
    let opened = popover_kit::window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let manager = pane_info(MANAGER, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", 1)));
        attach_seen_tab(&mut ws, &manager, Some("manager"), window, cx);
        let helper = pane_info(HELPER, "claude", Some(status_of(AgentState::Waiting, "Needs approval: Run cargo test", "run the tests", 2)));
        attach_seen_tab(&mut ws, &helper, Some("helper"), window, cx);
        ws.session.set_manager(MANAGER, true);
        ws.session.set_parent_pane(HELPER, MANAGER);
        ws.active = 0;
        ws
    });
    for pane in [MANAGER, HELPER] {
        let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told(pane), cx)));
        cx.run_until_parked();
    }
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&HELPER].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&asks(), cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
    ChatView::forget_told();
    opened
}

/// Whether the Thread of `pane` still waits for the person's leave.
fn still_asks(cx: &mut TestAppContext, (_, _, workspace): &Opened, pane: PaneId) -> bool {
    cx.update(|cx| workspace.read(cx).panes[&pane].terminal.read(cx).chat().is_some_and(|log| log.asked().is_some_and(|ask| ask.what == AskKind::Permission)))
}

/// What the window made of the bar's one `yes` today (`FamilyAnswer`, which types the words into the pane): the Manager's Thread said it was
/// an answer in words for the helper; the helper's Thread told its agent nothing, and its ask is open as it was.
#[gpui_kit::test]
fn a_yes_typed_in_the_bar_settles_nothing_for_the_permission_of_a_thread(cx: &mut TestAppContext) {
    let opened = window_with_an_asking_helper(cx);
    assert!(still_asks(cx, &opened, HELPER), "the helper's Thread asks leave to run a command");
    let heard: Rc<RefCell<Vec<(u32, String)>>> = Rc::default();
    let chat = cx.update(|cx| opened.2.read(cx).panes[&MANAGER].chat.clone().expect("the Manager's pane shows its Thread"));
    let log = heard.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&chat, move |_, event: &ChatEvent, _| {
            if let ChatEvent::FamilyAnswer(pane, words) = event {
                log.borrow_mut().push((*pane, words.clone()));
            }
        })
    });
    let field = format!("chat-family-field-{HELPER}");
    let spots = popover_kit::spots(cx, opened.1, "chat-family-");
    assert!(spots.contains_key(&field), "the row of the helper that asks has a well to answer in: {:?}", spots.keys());
    popover_kit::click(cx, opened.1, "chat-family-", &field);
    opened
        .1
        .update(cx, |_, window, cx| {
            window.input("yes", cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    popover_kit::click(cx, opened.1, "chat-family-", &format!("chat-family-answer-{HELPER}"));
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [(HELPER, "yes".to_string())], "the bar gave the window the words, for the keyboard of the helper's pane");
    assert!(ChatView::said_so().is_empty(), "the helper's Thread told its agent nothing: {:?}", ChatView::said_so());
    assert!(still_asks(cx, &opened, HELPER), "and its ask is open as it was");
}
