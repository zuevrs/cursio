//! Whether the foot of a Thread has the row `Agent` (b632, `fix171`): the name of the agent in the head of its pane is a plain label where it has,
//! because the first menu of the model's chip is then the one way to switch the agent, and a dropdown in the head would be a second copy of it. The
//! rule is the foot's own (`ChatView::foot_has_agent_row`), so the window cannot say what the foot does not do: the window says only whether the
//! Thread can be switched from here (`set_agents_source`), and the chip's menu has the row where the chip opens a menu, and not one list or nothing.

use super::menus_and_slash::{chip_of, claude_settings, close_menu, models_of, open_menu, slash_window};
use super::*;
use crate::chat::Event;
use crate::chat_ui::agent_list::AgentList;
use std::rc::Rc;

/// What the window tells of the agents of a Thread that is on this computer.
fn the_list() -> AgentList {
    AgentList { current: "Claude".into(), local: true, ..AgentList::default() }
}

/// The window says where the list of agents is from, as it does for a Thread on this computer.
fn switchable(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    view.update(cx, |view, _| view.set_agents_source(Rc::new(|_: &gpui_kit::App| Some(the_list()))));
}

fn settings_of(event: Event) -> Vec<chat::Setting> {
    match event {
        Event::Settings { items } => items,
        other => panic!("settings were wanted: {other:?}"),
    }
}

/// Three things to choose among (the model, how much it thinks, the mode): the chip opens the first menu.
fn three_things() -> Vec<chat::Setting> {
    settings_of(claude_settings("default"))
}

/// One list and nothing else: the chip opens that list at once, and the first menu is never made.
fn one_list() -> Vec<chat::Setting> {
    vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", ""), ("", "c", "Gamma", "")], "a")]
}

/// Whether the menu that the chip of the model opens draws the row `Agent`, read from what is drawn and not from the rule: the window is `width`
/// points wide, and the menu is shut again.
fn drawn_has_the_row(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, items: &[chat::Setting], width: f32) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
        let boxes = open_menu(window, cx, terminal, view, "Claude", items, chip_of(items, "model"));
        let has = boxes.contains_key("chat-model-row-agent");
        close_menu(window, cx);
        has
    })
    .unwrap()
}

fn rule(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).foot_has_agent_row(cx))
}

#[gpui_kit::test]
fn the_foot_has_the_row_agent_where_the_thread_can_be_switched_and_its_chip_opens_a_menu(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    // The window did not say where a list of agents is from: the Thread is not to be switched from here, so no menu has the row.
    assert!(!drawn_has_the_row(cx, handle, &terminal, &view, &three_things(), 860.0), "no list of agents, no row");
    assert!(!rule(cx, &view), "and the rule says so");
    switchable(cx, &view);
    // A chip that opens a menu has the row at its head, and the rule says what the menu draws.
    assert!(drawn_has_the_row(cx, handle, &terminal, &view, &three_things(), 860.0), "the first menu has the row Agent");
    assert!(rule(cx, &view), "and the rule says that it has");
    // A chip that opens its one list at once has none: the door of its agent is then the name in the head.
    assert!(!drawn_has_the_row(cx, handle, &terminal, &view, &one_list(), 860.0), "a chip of one list has no first menu, so no row");
    assert!(!rule(cx, &view), "and the rule says that it has not");
    // And the first menu is again what it was when the settings are the three.
    assert!(drawn_has_the_row(cx, handle, &terminal, &view, &three_things(), 860.0));
    assert!(rule(cx, &view));
}

#[gpui_kit::test]
fn a_thread_that_the_window_cannot_switch_has_no_row_whatever_its_chip_opens(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    // The source is there but says none: the Thread is on another computer, or is a screen of its own (`agent_list_for`).
    view.update(cx, |view, _| view.set_agents_source(Rc::new(|_: &gpui_kit::App| -> Option<AgentList> { None })));
    assert!(!drawn_has_the_row(cx, handle, &terminal, &view, &three_things(), 860.0), "the menu has no row where the list is none");
    assert!(!rule(cx, &view), "and the rule says so, so the head keeps its door");
}

#[gpui_kit::test]
fn an_agent_that_has_ended_or_has_not_begun_has_no_foot_and_so_no_row(cx: &mut TestAppContext) {
    let (_guard, _handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    switchable(cx, &view);
    assert!(rule(cx, &view), "while it is up the foot has the row");
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Over], cx));
    assert!(!rule(cx, &view), "an agent that has ended has no chip in its foot: the head's door is the way on to another agent");
    terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: false, session: None }], cx));
    assert!(!rule(cx, &view), "an agent that is not ready has none either");
}

#[gpui_kit::test]
fn a_foot_under_410_points_still_has_the_row_as_wide_ones_do(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    switchable(cx, &view);
    for width in [409.0, 360.0, 300.0] {
        assert!(drawn_has_the_row(cx, handle, &terminal, &view, &three_things(), width), "{width} pt: the first menu has the row");
        assert!(rule(cx, &view), "{width} pt: the rule says so, as it does at 860");
    }
}
