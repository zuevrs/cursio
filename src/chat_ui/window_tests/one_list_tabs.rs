//! The model's chip of an agent that has one list to show or nothing to choose, in a window where more than one agent is ready (his A994 on b2224, b2257 and b2320): the chip is the first menu with
//! its row of tabs, as every other agent's is, and the one list at once where the agent is the only one that is ready; an agent with nothing to choose has the first menu while the window wishes
//! it opened and is a label again once it is shut. No agent runs: the window's list of agents is told by hand, as `model_agent_tabs` does.

use super::menus_and_slash::{close_menu, drawn_again, names_with};
use super::model_agent_tabs::{click, seen, tell, window_of};
use super::*;
use crate::chat::{Choose, Event, Setting};
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::chat_ui::agent_tabs::Wish;

fn ready(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// The window's list when Gemini CLI is the Thread's agent and Claude Code and Codex are ready too.
fn three_ready() -> AgentList {
    AgentList { rows: vec![ready("Gemini CLI", true), ready("Claude Code", false), ready("Codex", false)], current: "Gemini CLI".into(), ..AgentList::default() }
}

/// The window's list when Gemini CLI is the only agent that is ready.
fn one_ready() -> AgentList {
    AgentList { rows: vec![ready("Gemini CLI", true)], current: "Gemini CLI".into(), ..AgentList::default() }
}

/// What an agent that lists two models and nothing else says of itself: the one list of Gemini CLI (the order of `fork_carry_window_tests::comes_up`).
fn one_list() -> Vec<Event> {
    let choose = |value: &str, name: &str| Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() };
    let model = Setting { id: "model".into(), name: "Model".into(), category: "model".into(), current: "auto".into(), choices: vec![choose("auto", "Auto"), choose("pro", "Pro")], note: String::new() };
    vec![Event::Reset, Event::Settings { items: vec![model] }, hello()]
}

/// What an agent that says nothing of what it can be set to says of itself: it is up, and that is all.
fn nothing_to_choose() -> Vec<Event> {
    vec![Event::Reset, hello()]
}

fn hello() -> Event {
    Event::Hello { who: "Gemini CLI".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The agent says what it says, no menu is open, and what is drawn is read twice more: the answer to whether there are tabs comes after the first draw of a chip that is not the first menu
/// (the Thread's own draw cannot ask the list of agents), and the chip is drawn again with it.
fn up(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, said: &[Event]) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        terminal.update(cx, |terminal, cx| terminal.hears(said, cx));
        view.update(cx, |_, cx| cx.notify());
        drawn_again(window, cx)
    })
    .unwrap();
    seen(cx, handle);
    seen(cx, handle)
}

#[gpui_kit::test]
fn an_agent_with_one_list_has_the_first_menu_with_its_tabs_where_two_agents_are_ready(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let drawn = up(cx, handle, &terminal, &view, &one_list());
    assert!(drawn.contains_key("chat-model-picker"), "the chip is drawn: {drawn:?}");
    assert!(!drawn.contains_key("chat-model-menu"), "and nothing opens by itself: {drawn:?}");
    click(cx, handle, "chat-model-picker");
    let pressed = seen(cx, handle);
    assert!(pressed.contains_key("chat-model-menu"), "a press on the chip opens the first menu, as every agent's chip does: {pressed:?}");
    assert!(pressed.contains_key("chat-model-tabs"), "with its row of tabs: {pressed:?}");
}

#[gpui_kit::test]
fn an_agent_with_one_list_that_is_the_only_one_ready_keeps_the_chip_that_opens_the_list_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, one_ready);
    up(cx, handle, &terminal, &view, &one_list());
    click(cx, handle, "chat-model-picker");
    let pressed = seen(cx, handle);
    assert!(!pressed.contains_key("chat-model-tabs") && !pressed.contains_key("chat-model-menu"), "no tabs where one agent is ready: {pressed:?}");
    assert!(!names_with(&pressed, "chat-setting-model-").is_empty(), "the list of its models is what opens: {pressed:?}");
}

#[gpui_kit::test]
fn the_first_menu_that_the_window_wished_opens_over_a_chip_with_nothing_to_choose_and_is_a_label_again_once_it_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let before = up(cx, handle, &terminal, &view, &nothing_to_choose());
    assert!(before.contains_key("chat-model-picker") && !before.contains_key("chat-model-menu"), "a label, and no menu: {before:?}");
    view.update(cx, |view, _| view.want_model_menu());
    let after = seen(cx, handle);
    let after = if after.contains_key("chat-model-menu") { after } else { seen(cx, handle) };
    assert!(after.contains_key("chat-model-menu") && after.contains_key("chat-model-tabs"), "the wish opens the first menu with its tabs for every agent: {after:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    let shut = seen(cx, handle);
    assert!(!shut.contains_key("chat-model-menu"), "Escape shuts it: {shut:?}");
    let later = seen(cx, handle);
    assert!(!later.contains_key("chat-model-menu"), "it was served once: {later:?}");
    assert_eq!(view.read_with(cx, |view, _| view.model_menu_wish()), Wish::Idle, "nothing is wished of the menu any more");
    click(cx, handle, "chat-model-picker");
    let pressed = seen(cx, handle);
    assert!(!pressed.contains_key("chat-model-menu"), "a label opens nothing: {pressed:?}");
}

#[gpui_kit::test]
fn a_wish_does_not_open_a_menu_over_words_that_are_being_written_on_a_chip_with_nothing_to_choose(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    up(cx, handle, &terminal, &view, &nothing_to_choose());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("fix the tests", window, cx)))).unwrap();
    view.update(cx, |view, _| view.want_model_menu());
    seen(cx, handle);
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("chat-model-menu"), "words in the field: the menu does not open and take them: {boxes:?}");
    assert_eq!(view.read_with(cx, |view, _| view.model_menu_wish()), Wish::Idle, "...and the wish is gone, so that it does not come when the words are sent");
}
