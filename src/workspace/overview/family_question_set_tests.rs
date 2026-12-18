//! What the bar over a Manager's field and the Board's card do with a helper that asks a SET of questions. The offers that the queue has of
//! a set are those of its first question, and no press of one of them answers the set (`ChatView::answer_from_board`: the Thread's card
//! pages through the questions and sends them together), so the bar does not draw them as buttons that look like the answer and only open
//! the Thread: its row has one door, `Open all questions`, which opens the Thread and sends nothing, and the Board's card keeps its `Open`.
//! A question that is asked alone keeps its buttons on both, and a press is the answer. Real windows of GPUI's test platform: the Manager's
//! Thread in front and its helper's Thread in a tab behind it, which tells what an agent tells when it asks a question (no program starts).

use super::super::says::Asked;
use super::*;
use crate::chat::{AskKind, Event, Input};
use crate::chat_ui::{ChatEvent, ChatView};
use crate::wire::AgentState;
use crate::workspace::overview::answer_tests::told;
use crate::workspace::overview::trays::names_tests::{attach_seen_tab, pane_info, quiet_workspace, status_of};
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// The choices of the first question, as the helper offers them.
const CHOICES: [&str; 3] = ["Clean", "Review", "Ship it"];

/// What the agent of a Thread tells when it asks a question with `CHOICES`: the question `at` of `of` questions of a set when that is given, else one question alone.
fn asks(set: Option<(usize, usize)>) -> Vec<Event> {
    vec![Event::Ask {
        id: 31,
        what: AskKind::Question,
        title: "What to work on?".into(),
        details: Vec::new(),
        offers: CHOICES.iter().map(|offer| offer.to_string()).collect(),
        shape: crate::chat::Shape { free: Some("Other (type your own)".into()), kept: set.is_some(), step: set, ..crate::chat::Shape::default() },
    }]
}

/// A window with the Manager's Thread in tab 0, in front, and the Thread of its helper in tab 1, which says it waits and has asked `asked`. What a Thread has written is kept by
/// the whole test process under its pane, so each test has panes of its own (`manager`).
fn window_with(cx: &mut TestAppContext, manager: PaneId, asked: Vec<Event>) -> Opened {
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        let lead = pane_info(manager, "claude", Some(status_of(AgentState::Working, "Working", "lead the family", manager as u64)));
        attach_seen_tab(&mut ws, &lead, Some("manager"), window, cx);
        ws.session.set_manager(manager, true);
        let pane = manager + 1;
        let waits = pane_info(pane, "claude", Some(status_of(AgentState::Waiting, "Question: What to work on?", "Tidy the notes", pane as u64)));
        attach_seen_tab(&mut ws, &waits, Some("helper"), window, cx);
        ws.session.set_parent_pane(pane, manager);
        ws.active = 0;
        ws
    });
    for (pane, events) in [(manager, Vec::new()), (manager + 1, asked)] {
        let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| {
            terminal.update(cx, |terminal, cx| {
                terminal.hears(&told(pane), cx);
                if !events.is_empty() {
                    terminal.hears(&events, cx);
                }
                cx.notify();
            })
        });
        cx.run_until_parked();
    }
    ChatView::forget_told();
    popover_kit::open_chip(cx, opened.1, "chat-foot-chip-agents", "chat-family-card");
    opened
}

/// What the Manager's Thread said to the window of what was pressed in its bar, in order: the doors and the answers.
fn listen_to_the_bar(cx: &mut TestAppContext, (_, _, workspace): &Opened, manager: PaneId) -> Rc<RefCell<Vec<String>>> {
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = heard.clone();
    let chat = cx.update(|cx| workspace.read(cx).panes[&manager].chat.clone().expect("the Manager's pane shows its Thread"));
    cx.update(|cx| {
        cx.subscribe(&chat, move |_, event: &ChatEvent, _| match event {
            ChatEvent::FamilyOpen(pane) => log.borrow_mut().push(format!("open {pane}")),
            ChatEvent::FamilyChoose(pane, press) => log.borrow_mut().push(format!("choose {pane} {}", press.option)),
            ChatEvent::FamilyAnswer(pane, words) => log.borrow_mut().push(format!("answer {pane} {words}")),
            _ => {}
        })
        .detach()
    });
    heard
}

/// The names that the bar drew for `pane`, the door and the choices among them.
fn drawn_for(cx: &mut TestAppContext, (_, handle, _): &Opened, pane: PaneId) -> Vec<String> {
    popover_kit::spots(cx, *handle, "chat-family-").into_keys().filter(|name| name.ends_with(&format!("-{pane}")) || name.contains(&format!("-{pane}-"))).collect()
}

#[gpui_kit::test]
fn a_helper_that_asks_a_set_has_the_door_to_its_thread_and_no_choices_in_the_bar_or_on_the_card(cx: &mut TestAppContext) {
    let manager = 1400;
    let opened = window_with(cx, manager, asks(Some((0, 2))));
    let helper = manager + 1;
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let bar = ws.chat_family(manager, cx);
        assert_eq!(bar.kids.len(), 1, "the Manager started one helper");
        let offers = bar.kids[0].offers.as_ref().expect("the row of a set has its door");
        assert_eq!(offers.questions(), Some(2), "a set of two questions");
        assert!(offers.options().is_empty() && offers.press(0).is_none(), "and no choice of its first question to press");
        let card = ws.card_ask_of(helper, &agents, cx).expect("the card of the helper asks");
        assert!(!card.decides(), "the card has no button of an answer either: it keeps its Open, as for an ask that offers nothing");
    });
    let drawn = drawn_for(cx, &opened, helper);
    assert!(drawn.contains(&format!("chat-family-questions-{helper}")), "the door is drawn: {drawn:?}");
    assert!(!drawn.iter().any(|name| name.starts_with("chat-family-choose-") || name.starts_with("chat-family-field-") || name.starts_with("chat-family-answer-")), "no choice, no well and no Send: {drawn:?}");
}

#[gpui_kit::test]
fn a_press_on_the_door_opens_the_helpers_thread_and_sends_nothing_and_keeps_the_managers_draft(cx: &mut TestAppContext) {
    let manager = 1420;
    let opened = window_with(cx, manager, asks(Some((0, 2))));
    let helper = manager + 1;
    let heard = listen_to_the_bar(cx, &opened, manager);
    let chat = opened.2.read_with(cx, |ws, _| ws.panes[&manager].chat.clone().expect("the Manager's Thread"));
    opened.1.update(cx, |_, window, cx| chat.update(cx, |view, cx| view.type_text("and then the second one", window, cx))).expect("the window is open");
    popover_kit::click(cx, opened.1, "chat-family-", &format!("chat-family-questions-{helper}"));
    assert_eq!(&*heard.borrow(), &[format!("open {helper}")], "the door of the row and nothing said as an answer");
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 1, "the person is taken to the helper's tab, as the Open of its row takes them");
    assert!(ChatView::said_so().is_empty(), "nothing was told to either agent: {:?}", ChatView::said_so());
    let asks_still = opened.2.read_with(cx, |ws, cx| ws.panes[&helper].terminal.read(cx).chat().is_some_and(|log| log.asked().is_some_and(|ask| ask.id == 31)));
    assert!(asks_still, "the set is still asked, whole, in the helper's own card");
    let draft = opened.2.read_with(cx, |ws, cx| ws.panes[&manager].chat.clone().map(|chat| chat.read(cx).draft(cx)));
    assert_eq!(draft.as_deref(), Some("and then the second one"), "what the person had written for the Manager is where it was");
}

#[gpui_kit::test]
fn a_question_that_is_asked_alone_has_the_same_choices_in_the_bar_and_on_the_card_and_a_press_is_its_answer(cx: &mut TestAppContext) {
    let manager = 1440;
    let opened = window_with(cx, manager, asks(None));
    let helper = manager + 1;
    opened.2.update(cx, |ws, cx| {
        let agents = ws.agents(cx);
        let bar = ws.chat_family(manager, cx);
        let offers = bar.kids[0].offers.clone().expect("the row of a question has its choices");
        assert_eq!(offers.questions(), None, "one question is no set");
        assert_eq!(offers.options().iter().map(|choice| choice.label.as_str()).collect::<Vec<_>>(), CHOICES, "in the agent's order");
        let card = ws.card_ask_of(helper, &agents, cx).filter(Asked::decides).expect("the card has them too");
        assert_eq!(card.options, offers.options(), "the same choices on the card as in the bar");
    });
    let drawn = drawn_for(cx, &opened, helper);
    assert!(!drawn.contains(&format!("chat-family-questions-{helper}")), "a question that is asked alone has no door of a set: {drawn:?}");
    let heard = listen_to_the_bar(cx, &opened, manager);
    popover_kit::click(cx, opened.1, "chat-family-choose-", &format!("chat-family-choose-{helper}-1"));
    assert_eq!(&*heard.borrow(), &[format!("choose {helper} 1")], "the press on a choice");
    assert!(ChatView::said_so().iter().any(|said| matches!(said, Input::Answer { ask: 31, choice: Some(1) })), "is the answer, told to the agent: {:?}", ChatView::said_so());
    assert_eq!(opened.2.read_with(cx, |ws, _| ws.active), 0, "and it does not take the person to the helper's tab");
}

#[gpui_kit::test]
fn a_set_of_one_is_a_question_asked_alone(cx: &mut TestAppContext) {
    let manager = 1460;
    let opened = window_with(cx, manager, asks(Some((0, 1))));
    opened.2.update(cx, |ws, cx| {
        let bar = ws.chat_family(manager, cx);
        let offers = bar.kids[0].offers.as_ref().expect("the row of a question has its choices");
        assert_eq!((offers.questions(), offers.options().len()), (None, 3), "a question that the agent called a set of one has its buttons");
    });
}
