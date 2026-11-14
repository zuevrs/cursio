//! What the person's hand made of the card of `Ask on the side` (`build279_side_card_moves_and_resizes`) is the window's: it is read from the layout when the window
//! begins, every Thread of the window is given the one cell that holds it, and the layout is written with it. The card's own drag is in `chat_ui::window_tests::side::hand`.

use crate::config::SideCardState;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

const FIRST: PaneId = 71;
const SECOND: PaneId = 72;

fn remembered() -> SideCardState {
    SideCardState { dx: -120.0, dy: 36.0, width: Some(520.0), height: Some(420.0) }
}

/// What a program that began a conversation would have told.
fn a_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("side-card-{pane}")) },
        crate::chat::Event::User { text: "What does main do?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: "It starts the app.".into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

fn begun_with(cx: &mut TestAppContext, state: crate::config::State) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(crate::theme::Appearance::Dark);
        Workspace::new(scheme, Config::default(), session, state, None, machines, window, cx)
    })
}

#[gpui_kit::test]
fn a_window_begins_with_the_place_the_hand_left_the_side_card_in_and_writes_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = begun_with(cx, crate::config::State { side_card: Some(remembered()), ..crate::config::State::default() });
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).files.side_card.get(), Some(remembered()), "the layout's record is the window's memory");
        assert_eq!(view.read(cx).state(cx).side_card, Some(remembered()), "and the layout the window writes has it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_window_that_was_given_nothing_writes_no_record_and_one_that_was_put_back_writes_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = begun_with(cx, crate::config::State::default());
    cx.update_window(handle, |_, _, cx| {
        let ws = view.read(cx);
        assert_eq!(ws.files.side_card.get(), None);
        assert_eq!(ws.state(cx).side_card, None);
        ws.files.side_card.set(Some(remembered()));
        assert_eq!(ws.state(cx).side_card, Some(remembered()), "what the hand made is written");
        ws.files.side_card.set(None);
        let written = serde_json::to_string(&ws.state(cx)).unwrap();
        assert!(!written.contains("\"side_card\""), "put back, the layout keeps no trace of it: {written}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn every_thread_of_the_window_is_given_the_windows_memory_of_the_side_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[FIRST, SECOND], "side-card", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1500.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for pane in [FIRST, SECOND] {
        cx.update(|cx| {
            let terminal = workspace.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, cx| terminal.hears(&a_thread(pane), cx));
        });
    }
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    cx.update(|cx| {
        let ws = workspace.read(cx);
        for pane in [FIRST, SECOND] {
            let chat = ws.panes[&pane].chat.clone().expect("the pane is a Thread now");
            assert!(chat.read(cx).side_memory_is(&ws.files.side_card), "pane {pane} has the window's one cell: a card carried in one is where the next opens, in any");
        }
    });
}
