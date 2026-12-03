//! The foot under the tab of another agent in the first menu (the owner's A1196: the model menu of any ready agent shows, under its models, what a Thread of that agent would show). The foot is made by
//! the same functions as the Thread's own, from what the agent said of its levels the last time (`small_jobs::heard`, told here by hand): its slider, a choice on it that is the word its NEXT Thread
//! starts with (`ChatEvent::StartWith`) and never a setting of the Thread that is open, the Thread's own foot back with its own tab, and one quiet line where nothing is known. No agent runs.

use super::menus_and_slash::{names_with, slash_setting};
use super::model_agent_tabs::{click, lit_tab, opened, press, seen, tell, three_ready, window_of};
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

fn codex() -> &'static str {
    crate::vendors::by_name("Codex").expect("Codex is a card").spec().key
}

/// What Codex said of its levels: four, the second one on.
fn codex_levels(current: &str) -> chat::Setting {
    slash_setting("reasoning_effort", "Reasoning Effort", "thought_level", current, &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Extra High")])
}

/// What Codex listed, so that its tab has models and the foot is not the only thing under it.
fn codex_lists() {
    crate::small_jobs::seen(codex(), vec![("gpt-6.1".to_string(), "GPT-6.1".to_string()), ("gpt-6.1-mini".to_string(), "GPT-6.1 Mini".to_string())]);
}

/// What the Thread told the window to write: the agent, the word and the value, in the order of the choices.
fn watch_starts(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<String>>>, impl Sized + use<>) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let kept = told.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::StartWith { agent, word, value } = event {
                kept.borrow_mut().push(format!("{agent} {} {value:?}", word.key()));
            }
        })
    });
    (told, listening)
}

fn stops(boxes: &Boxes) -> usize {
    names_with(boxes, "chat-effort-stop-").len()
}

/// The level that the foot of the tab of Codex has on, as the plan of the foot says it.
fn level_on(view: &Entity<ChatView>, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| view.read(cx).next_foot(codex(), "Codex", cx).control.levels.iter().find(|level| level.current).map(|level| level.value.clone()))
}

#[gpui_kit::test]
fn the_tab_of_another_agent_has_the_slider_of_the_levels_it_said_and_a_choice_is_the_word_of_its_next_thread(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    crate::small_jobs::heard(codex(), Some(codex_levels("medium")));
    tell(cx, &view, three_ready);
    let (told, _listening) = watch_starts(&view, cx);
    let own = opened(cx, handle, &terminal, &view);
    assert_eq!(stops(&own), 3, "the Thread's own foot: the three levels that Claude says: {own:?}");

    click(cx, handle, "chat-model-tab-codex");
    let boxes = seen(cx, handle);
    assert_eq!(stops(&boxes), 4, "the foot of Codex's tab is Codex's four levels, in the block that a Thread's own has: {boxes:?}");
    assert!(boxes.contains_key("chat-effort-card") && boxes.contains_key("chat-model-head-rule"), "the block stands under the hairline of the head: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-foot-unknown"), "nothing is unknown of an agent that said its levels: {boxes:?}");
    assert_eq!(level_on(&view, cx).as_deref(), Some("medium"), "what the agent last had is on until a word of a start says another");

    // A choice on the slider is the word of the next Thread of Codex and nothing else.
    let before = terminal.read_with(cx, |terminal, _| terminal.chat().expect("a conversation").settings.clone());
    click(cx, handle, "chat-effort-stop-3");
    assert_eq!(*told.borrow(), ["codex effort Some(\"xhigh\")"], "the window is told the word, by the key of Codex's card");
    let after = terminal.read_with(cx, |terminal, _| terminal.chat().expect("a conversation").settings.clone());
    assert_eq!(before, after, "the Thread that is open is not asked for anything");
    assert_eq!(level_on(&view, cx).as_deref(), Some("xhigh"), "and the foot says it is chosen");

    // The Thread's own foot comes back with its tab, with its own three levels, and the choice is on again when the tab of Codex is lit.
    click(cx, handle, "chat-model-tab-claude-code");
    let back = seen(cx, handle);
    assert_eq!(stops(&back), 3, "{back:?}");
    click(cx, handle, "chat-model-tab-codex");
    let again = seen(cx, handle);
    assert_eq!(stops(&again), 4, "{again:?}");
    assert_eq!(lit_tab(&again), ["codex"]);
    assert_eq!(level_on(&view, cx).as_deref(), Some("xhigh"));
}

#[gpui_kit::test]
fn an_agent_that_never_said_its_levels_has_no_foot_and_one_quiet_line_that_says_when_they_come(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    let boxes = seen(cx, handle);
    assert_eq!(stops(&boxes), 0, "no slider is made up: {boxes:?}");
    assert!(boxes.contains_key("chat-model-foot-unknown"), "one line says that its settings appear when a Thread opens: {boxes:?}");
    assert!(boxes.contains_key("chat-model-head-rule"), "the line stands under the head's hairline: {boxes:?}");
    // The arrows go through a foot with nothing in it: the keys that walk the rows have nowhere to go, and the menu is still there.
    for keys in ["down", "down", "up"] {
        let after = press(cx, handle, keys);
        assert!(after.contains_key("chat-model-menu"), "{keys}: {after:?}");
    }
    // The Thread's own foot is the one that comes back.
    click(cx, handle, "chat-model-tab-claude-code");
    let back = seen(cx, handle);
    assert_eq!(stops(&back), 3, "{back:?}");
    assert!(!back.contains_key("chat-model-foot-unknown"), "{back:?}");
}

/// An agent that said it has no levels has no slider, and its tab that shows models and no Effort row says that it offered none: it said nothing of it before, and a person was left to wonder whether
/// the row was lost (b4955).
#[gpui_kit::test]
fn an_agent_that_said_it_has_no_levels_has_no_foot_and_says_that_it_offered_none(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    crate::small_jobs::heard(codex(), None);
    tell(cx, &view, three_ready);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    let boxes = seen(cx, handle);
    assert_eq!(stops(&boxes), 0, "{boxes:?}");
    assert!(boxes.contains_key("chat-model-foot-unknown") && !boxes.contains_key("chat-effort-card"), "no slider is drawn, and the one quiet line says why there is none: {boxes:?}");
}

#[gpui_kit::test]
fn levels_that_have_no_order_are_a_row_with_a_list_and_a_choice_in_it_is_the_same_word(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    // Two levels are no track: the row `Effort` has them as a list, as it has for the Thread's own agent.
    crate::small_jobs::heard(codex(), Some(slash_setting("reasoning_effort", "Reasoning Effort", "thought_level", "low", &[("low", "Low"), ("high", "High")])));
    tell(cx, &view, three_ready);
    let (told, _listening) = watch_starts(&view, cx);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    let boxes = seen(cx, handle);
    assert!(boxes.contains_key("chat-model-row-effort") && !boxes.contains_key("chat-effort-card"), "a row and no slider: {boxes:?}");
    click(cx, handle, "chat-model-row-effort");
    let list = seen(cx, handle);
    assert!(list.contains_key("chat-setting-reasoning_effort-high"), "the list of the two: {list:?}");
    click(cx, handle, "chat-setting-reasoning_effort-high");
    assert_eq!(*told.borrow(), ["codex effort Some(\"high\")"]);
    assert_eq!(level_on(&view, cx).as_deref(), Some("high"));
}

#[gpui_kit::test]
fn the_word_the_config_says_is_what_the_foot_has_on_and_a_word_the_agent_does_not_list_is_left_alone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    crate::small_jobs::heard(codex(), Some(codex_levels("low")));
    tell(cx, &view, three_ready);
    let table = |effort: &str| {
        let mut starts = std::collections::BTreeMap::new();
        starts.insert(codex().to_string(), crate::config::AgentStart { effort: Some(effort.to_string()), ..Default::default() });
        starts
    };
    view.update(cx, |view, _| view.set_agent_starts(&table("high")));
    assert_eq!(level_on(&view, cx).as_deref(), Some("high"), "the person's word for the next Thread of Codex");
    view.update(cx, |view, _| view.set_agent_starts(&table("turbo")));
    assert_eq!(level_on(&view, cx).as_deref(), Some("low"), "a word that Codex does not list is none of its levels: what it last had is on");
    let _ = (handle, terminal);
}

#[gpui_kit::test]
fn a_tab_with_no_list_says_its_own_sentence_once_and_no_second_line_about_its_settings(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    // Nothing is said of Codex, no models and no levels, and a window test reads nothing by itself.
    tell(cx, &view, three_ready);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    let boxes = seen(cx, handle);
    assert!(boxes.contains_key("chat-model-nolist"), "the tab says that no models are known: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-foot-unknown"), "and says it once: the line about the settings is for a tab that has models: {boxes:?}");
    assert_eq!(stops(&boxes), 0, "{boxes:?}");
}
