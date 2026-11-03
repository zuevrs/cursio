//! The Answer of a card of the Board and of a lane of the Timeline, and the Open of a card or a pill that asks, bring the thread up with the
//! keyboard on the card that asks, so that Enter or Tab works at once (T2-7). A thread that is opened any other way keeps the keyboard in
//! its field. A real window of GPUI's test platform, tabs that are a shell and a thread whose program told what an agent tells.

use super::*;
use crate::chat::{AskKind, Detail, Event, Input};
use crate::chat_ui::ChatView;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, KeyBinding, NoAction, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// What the program of a thread tells when it is up and has been asked to run the tests: the window makes the thread's view of it.
/// What a thread has written is kept under its session, its pane and its folder (and by the whole test process), so each pane has its own:
/// the tests do not read each other's words.
pub(in crate::workspace::overview) fn told(pane: PaneId) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/answer/{pane}"), ready: true, session: Some(format!("answer-test-{pane}")) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// What the agent tells next when it asks leave to run a command.
pub(in crate::workspace::overview) fn asks() -> Vec<Event> {
    vec![
        Event::ToolBegan { id: "call-1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "cargo test".into(),
            details: vec![Detail::Output("$ cargo test --release".into())],
            offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
            shape: crate::chat::Shape::default(),
        },
    ]
}

/// A window of two tabs: a shell in front, and the thread of `pane` behind it, which asks leave to run a command when `asks_leave`.
fn window_with_thread(cx: &mut TestAppContext, pane: PaneId, asks_leave: bool) -> Opened {
    // What the app binds after the library's keys (`app.rs`): a chat with a permission waiting keeps Tab for itself.
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", NoAction, Some("Permit")), KeyBinding::new("shift-tab", NoAction, Some("Permit"))]));
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[pane - 1], "shell", window, cx);
        tab_of(&mut ws, &[pane], "thread", window, cx);
        ws.active = 0;
        ws
    });
    // The thread begins, in the tab that is behind, where the keyboard is not: it is the shell's. The window makes the view of the thread;
    // then the agent asks, and the thread's view learns that where it is.
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&told(pane), cx)));
    cx.run_until_parked();
    if asks_leave {
        // The pane says that it changed, as it does when output has come in: the view of the thread learns of the ask.
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&asks(), cx);
                cx.notify();
            })
        });
        cx.run_until_parked();
    }
    ChatView::forget_told();
    opened
}

/// Where the keyboard is in the thread of `pane`: on its card, the card's keys in use, in its field.
fn place_of(cx: &mut TestAppContext, (_, handle, workspace): &Opened, pane: PaneId) -> (bool, bool, bool) {
    handle
        .update(cx, |_, window, cx| {
            window.render_frame(cx);
            let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a thread");
            chat.read(cx).keyboard_place(window)
        })
        .expect("the window is open")
}

/// The keyboard on the card, with its keys in use, and not in the field.
const ON_THE_CARD: (bool, bool, bool) = (true, true, false);
/// The keyboard in the field, as it is when a thread is opened: the card is not used by the keyboard.
const IN_THE_FIELD: (bool, bool, bool) = (false, false, true);

/// Enter in the window, and whether the permission was answered `Allow once` by it.
fn enter_allows(cx: &mut TestAppContext, (_, handle, _): &Opened) -> bool {
    ChatView::forget_told();
    handle
        .update(cx, |_, window, cx| {
            window.press("enter", cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    ChatView::said_so().iter().any(|said| matches!(said, Input::Answer { ask: 1, choice: Some(0) }))
}

#[gpui_kit::test]
fn the_answer_of_a_card_of_the_board_puts_the_keyboard_on_the_card_and_enter_answers_at_once(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 42, true);
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Board, window, cx);
                // The card of the tab that holds the thread.
                ws.board_do(Act::Answer, 1, window, cx);
                assert_eq!(ws.active, 1, "the thread is in front");
            });
        })
        .unwrap();
    assert_eq!(place_of(cx, &opened, 42), ON_THE_CARD, "the keyboard is on the card, not in the field");
    assert!(enter_allows(cx, &opened), "Enter answers the permission, with no click and no Tab before");
}

#[gpui_kit::test]
fn the_answer_of_a_lane_of_the_timeline_does_the_same_through_the_same_function(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 44, true);
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                ws.timeline_answer(44, window, cx);
                assert_eq!(ws.active, 1);
            });
        })
        .unwrap();
    assert_eq!(place_of(cx, &opened, 44), ON_THE_CARD);
    assert!(enter_allows(cx, &opened));
}

#[gpui_kit::test]
fn the_open_of_a_card_that_asks_brings_the_thread_up_with_the_keyboard_on_the_card_too(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 46, true);
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Board, window, cx);
                ws.board_do(Act::Resume, 1, window, cx);
                assert_eq!(ws.active, 1);
            });
        })
        .unwrap();
    assert_eq!(place_of(cx, &opened, 46), ON_THE_CARD, "Open on the card of the Board");
    assert!(enter_allows(cx, &opened));
}

#[gpui_kit::test]
fn the_open_of_a_pill_that_asks_does_the_same(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 48, true);
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Timeline, window, cx);
                ws.timeline_open(48, window, cx);
                assert_eq!(ws.active, 1);
            });
        })
        .unwrap();
    assert_eq!(place_of(cx, &opened, 48), ON_THE_CARD, "Open on a pill of the Timeline");
    assert!(enter_allows(cx, &opened));
}

#[gpui_kit::test]
fn a_thread_that_is_brought_up_any_other_way_keeps_the_keyboard_in_its_field(cx: &mut TestAppContext) {
    // The pane is brought to the front by what is not an answer: the field has the keyboard, the card has it not, and an Enter there answers
    // nothing.
    let opened = window_with_thread(cx, 50, true);
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.reveal(50, window, cx);
                assert_eq!(ws.active, 1);
            });
        })
        .unwrap();
    assert_eq!(place_of(cx, &opened, 50), IN_THE_FIELD);
    assert!(!enter_allows(cx, &opened), "the Enter of a field is for the field");
}

#[gpui_kit::test]
fn the_open_of_a_card_that_asks_nothing_opens_its_thread_as_ever(cx: &mut TestAppContext) {
    // Nothing is there to hand the keyboard to.
    let opened = window_with_thread(cx, 52, false);
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.open_overview_in(ViewMode::Board, window, cx);
                ws.board_do(Act::Resume, 1, window, cx);
                assert_eq!(ws.active, 1);
            });
        })
        .unwrap();
    assert_eq!(place_of(cx, &opened, 52), IN_THE_FIELD);
}

#[gpui_kit::test]
fn the_open_of_an_asking_child_in_the_sessions_panel_puts_the_keyboard_on_the_card(cx: &mut TestAppContext) {
    // The Sessions panel slides open over about 200 ms of the motion clock, and until it has its rows are cut off by its edge: the click
    // at the open button's spot lands beside the panel. That clock is the wall's, so a machine that draws a frame in a millisecond (an
    // optimised build on a runner) clicks while the panel is still sliding, and the keyboard stays where it was (`(false, false, false)`
    // in the CI log). The clock is pinned here and moved by hand once the panel is open, so how fast the machine is changes nothing.
    let _clock = crate::widgets::step_clock_in_test();
    let opened = window_with_thread(cx, 54, true);
    let (parent, child) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.panes[&53].terminal.clone(), ws.panes[&54].terminal.clone())
    });
    cx.update(|cx| {
        parent.update(cx, |terminal, cx| terminal.hears(&told(53), cx));
        child.update(cx, |terminal, _| {
            terminal.status = Some(crate::wire::PaneStatus {
                state: crate::wire::AgentState::Waiting,
                message: Some("cargo test".into()),
                serial: 1,
                task: Some("run the tests".into()),
                activity: None,
                agent: Some("Claude".into()),
                subagents: Vec::new(),
                session: Some("answer-test-54".into()),
                doing: None,
            });
        });
    });
    cx.run_until_parked();
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, cx| {
                ws.session.set_parent_pane(54, 53);
                ws.card_open(crate::workspace::card::View::Sessions, window, cx);
            });
            window.render_frame(cx);
        })
        .unwrap();
    cx.executor().advance_clock(std::time::Duration::from_millis(300));
    crate::widgets::advance_clock(std::time::Duration::from_millis(300));
    popover_kit::click(cx, opened.1, "session-", "session-kid-open-1");
    assert_eq!(place_of(cx, &opened, 54), ON_THE_CARD, "clicking the asking child in Sessions puts the keyboard on the Ask card");
    assert!(enter_allows(cx, &opened), "Enter answers the permission at once");
}

#[gpui_kit::test]
fn stop_on_a_child_with_an_open_ask_in_the_subagent_bar_cancels_the_turn(cx: &mut TestAppContext) {
    let opened = window_with_thread(cx, 56, true);
    let (parent, child) = cx.update(|cx| {
        let ws = opened.2.read(cx);
        (ws.panes[&55].terminal.clone(), ws.panes[&56].terminal.clone())
    });
    cx.update(|cx| {
        parent.update(cx, |terminal, cx| terminal.hears(&told(55), cx));
        child.update(cx, |terminal, _| {
            terminal.status = Some(crate::wire::PaneStatus {
                state: crate::wire::AgentState::Waiting,
                message: Some("cargo test".into()),
                serial: 1,
                task: Some("run the tests".into()),
                activity: None,
                agent: Some("Claude".into()),
                subagents: Vec::new(),
                session: Some("answer-test-56".into()),
                doing: None,
            });
        });
    });
    cx.run_until_parked();
    opened
        .1
        .update(cx, |_, window, cx| {
            opened.2.update(cx, |ws, _| {
                ws.session.set_parent_pane(56, 55);
            });
            window.render_frame(cx);
        })
        .unwrap();
    // The bar of the helpers is the card of the chip `Agents` over the Manager's field (build125): it is opened first, unless the helper that asks has opened it
    // already (fix177 t1: a press on the chip would shut it).
    popover_kit::open_chip(cx, opened.1, "chat-foot-chip-agents", "chat-family-card");
    let _ = crate::workspace::rail_agents::take_interrupted_bytes();
    popover_kit::click(cx, opened.1, "chat-family-", "chat-family-stop-56");
    let sent = crate::workspace::rail_agents::take_interrupted_bytes();
    assert_eq!(sent.len(), 1, "one stop command sent to the child pane");
    assert_eq!(sent[0].0, 56);
    let mut decoder = crate::ttyio::Decoder::default();
    let mut keys = decoder.feed(&sent[0].1);
    keys.extend(decoder.quiet());
    let cancelled = keys
        .iter()
        .any(|key| matches!(key, crate::ttyio::Key::Chat(json) if serde_json::from_str::<Input>(json).ok() == Some(Input::Cancel)));
    assert!(
        cancelled,
        "Stop on a Thread child with an open ask must send Input::Cancel (not Escape, which only dismisses the ask): {keys:?}"
    );
}

