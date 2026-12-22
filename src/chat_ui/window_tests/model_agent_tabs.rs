//! The first menu's row of tabs in a window (`design50b_model_menu_agent_tabs`, the owner's A833): which tabs are drawn where more than one agent is ready, what Left, Right,
//! Return and a typed word do in the head, and what a press on a row of another agent asks of the window. No agent runs: the window's list of agents is told by hand and
//! the models another agent listed are put into the store of what the window saw, which the window lock gives back as it found it.

use super::menus_and_slash::{chip_of, claude_settings, close_menu, drawn_again, names_with, open_menu, slash_window};
use super::*;
use crate::chat::Event;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

fn ready(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// The window's list when Claude Code is the Thread's agent and Codex and Gemini CLI are ready too.
pub(super) fn three_ready() -> AgentList {
    AgentList { rows: vec![ready("Claude Code", true), ready("Codex", false), ready("Gemini CLI", false)], current: "Claude Code".into(), ..AgentList::default() }
}

/// The window's list when Claude Code is the only agent that is ready.
fn one_ready() -> AgentList {
    AgentList { rows: vec![ready("Claude Code", true)], current: "Claude Code".into(), ..AgentList::default() }
}

pub(super) fn settings() -> Vec<chat::Setting> {
    match claude_settings("default") {
        Event::Settings { items } => items,
        other => panic!("settings were wanted: {other:?}"),
    }
}

fn key_of(name: &str) -> &'static str {
    crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} is a card")).spec().key
}

/// The window of a Thread with Claude Code, with motion on the step clock, as a scripted run that asks for the steps has it (`CURSIO_MOTION=step`: the library's own animations stand at their
/// end, and `widgets::now()` moves only where a test moves it, here with `settled`). The card of an empty Thread slides to make room for the menu on the wall clock, and a card that slides
/// under a pointer at rest makes the rows hover at whatever moment the frames happen to come: a hover clears the lit row and takes the keys, so the same test passed on a quiet machine and
/// failed on a busy one. The clock is taken before the window opens, so that nothing the window makes was stamped by the wall clock.
pub(super) fn window_of(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Calm) {
    let calm = Calm { _clock: crate::widgets::step_clock_in_test() };
    let (guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    cx.update(|cx| cx.set_reduce_motion(true));
    // The lists that the Threads of other tests told are the process's: a test of the tabs starts from agents that no Thread has said anything about, and tells what it needs.
    for name in ["Codex", "Gemini CLI"] {
        if let Some(card) = crate::vendors::by_name(name) {
            crate::testkit::small_jobs::forget(card.spec().key);
        }
    }
    (guard, handle, terminal, view, calm)
}

/// What a test of this file holds besides the window: the step clock, and the process's flag for motion put back where a process starts it when the test ends, well or not. The app's own flag
/// that `window_of` turns goes with the app, and a `follow_the_system` that runs in the window may copy it into the process's: this gives it back while the window lock is still held,
/// since the guard of the lock is the last of the bindings of a test to be let go.
pub(super) struct Calm {
    _clock: crate::widgets::TestStepClockGuard,
}

impl Drop for Calm {
    fn drop(&mut self) {
        crate::widgets::forget_the_ask_for_less_in_test();
    }
}

pub(super) fn tell(cx: &mut TestAppContext, view: &Entity<ChatView>, list: fn() -> AgentList) {
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list()))));
}

/// What a Thread of Codex said it lists, as the window saw it earlier in the run.
fn codex_lists() {
    crate::small_jobs::seen(key_of("Codex"), vec![("gpt-6.1".to_string(), "GPT-6.1".to_string()), ("gpt-6.1-mini".to_string(), "GPT-6.1 Mini".to_string())]);
}

/// The chip of the model pressed in a window `width` wide, and what is drawn.
fn opened_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32) -> Boxes {
    let items = settings();
    // A menu that is open is shut in an update of its own: the press that opens the next one is then the first of the update, as a hand's is.
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, "Claude Code", &items, chip_of(&items, "model"))
    })
    .unwrap()
}

pub(super) fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    opened_at(cx, handle, terminal, view, 860.0)
}

pub(super) fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// What is drawn once what eases in (about 200 ms of the wall clock) has come to rest.
pub(super) fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    crate::widgets::advance_clock(std::time::Duration::from_millis(400));
    seen(cx, handle)
}

/// What is starred, by agent: the config's own words for it, which the Thread's book is told (`Book::take`); an agent that is not named has none.
fn star(cx: &mut TestAppContext, view: &Entity<ChatView>, starred: &[(&str, &[&str])]) {
    let stars: BTreeMap<String, Vec<String>> =
        starred.iter().map(|(agent, values)| (key_of(agent).to_string(), values.iter().map(|value| value.to_string()).collect())).collect();
    view.update(cx, |view, _| view.stars.take(&stars));
}

pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_on(window, cx, name)).unwrap();
}

/// A click with a modifier held for a preview or a new tab.
fn modified_click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str, modifiers: gpui_kit::Modifiers) {
    cx.update_window(handle, |_, window, cx| {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(crate::scale::raw(x), crate::scale::raw(y));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers, click_count: 1 }), cx);
        // The hand lets the alt key go: the window keeps the modifiers of the last event it had, and a key pressed later is not an alt key.
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
}

/// What the menu asked of the window to switch, as short words, in the order it asked.
pub(super) fn watch_picks(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<String>>>, impl Sized + use<>) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::PickAgent { id, alt } => kept.borrow_mut().push(format!("agent {id} alt={alt}")),
            ChatEvent::HandoffPreview { switch, .. } if switch.from_tabs => {
                kept.borrow_mut().push(format!("preview {} {}", switch.id, switch.model.as_deref().unwrap_or("default")));
            }
            ChatEvent::PickAgentModel { id, model: Some(model), alt } => kept.borrow_mut().push(format!("agent {id} model {model} alt={alt}")),
            ChatEvent::PickAgentModel { id, model: None, alt } => kept.borrow_mut().push(format!("agent {id} alt={alt}")),
            _ => {}
        })
    });
    (asked, listening)
}

/// The tab that is lit, by the name of its agent: the star is `star`.
pub(super) fn lit_tab(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-model-tab-").into_iter().filter(|name| name.ends_with("-lit")).map(|name| name["chat-model-tab-".len()..name.len() - "-lit".len()].to_string()).collect()
}

/// The rows of another agent's models that the list draws (`chat-setting-model-codex-...`).
fn rows_of(boxes: &Boxes, agent: &str) -> Vec<String> {
    names_with(boxes, &format!("chat-setting-model-{agent}-"))
}

#[gpui_kit::test]
fn the_first_menu_has_a_row_of_tabs_where_two_agents_are_ready_and_none_where_one_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    // The window gives no list of agents: the menu is what it was, the row of the models and no tabs.
    let alone = opened(cx, handle, &terminal, &view);
    assert!(!alone.contains_key("chat-model-tabs"), "no list of agents, no tabs: {alone:?}");
    assert!(alone.contains_key("chat-setting-model-opus"), "the list of the models is as it was: {alone:?}");
    // One agent that is ready: there is nobody to go on with, and the menu is the same.
    tell(cx, &view, one_ready);
    let one = opened(cx, handle, &terminal, &view);
    assert!(!one.contains_key("chat-model-tabs"), "one ready agent has no tab row: {one:?}");
    assert!(one.contains_key("chat-setting-model-opus"), "{one:?}");
    // Three: the star first, then the Thread's own agent, then the others in the order of the list.
    tell(cx, &view, three_ready);
    let boxes = opened(cx, handle, &terminal, &view);
    let order = ["star", "claude-code", "codex", "gemini-cli"];
    let lefts: Vec<f32> = order.iter().map(|slug| boxes.get(&format!("chat-model-tab-{slug}")).unwrap_or_else(|| panic!("tab {slug} is drawn: {boxes:?}")).0).collect();
    assert!(lefts.windows(2).all(|pair| pair[0] < pair[1]), "the tabs stand in that order from the left: {lefts:?}");
    assert_eq!(lit_tab(&boxes), ["claude-code"], "the Thread's own agent is lit: {boxes:?}");
    assert!(boxes.contains_key("chat-model-search"), "the search stands under the tabs: {boxes:?}");
    assert!(boxes["chat-model-search"].1 > boxes["chat-model-tabs"].1, "under, not over: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-row-model"), "the Model row is the lit tab's list now: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-row-agent"), "the row `All agents` said the tab row again and is gone (the owner's A871): {boxes:?}");
    assert!(boxes.contains_key("chat-model-tab-more"), "the way to Terminal, to sign in and to add an agent is the `+` after the tabs: {boxes:?}");
    assert_eq!(names_with(&boxes, "chat-setting-model-").len(), 3, "the lit agent's three models: {boxes:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn left_and_right_walk_the_tabs_round_and_the_words_in_the_search_keep_the_keys(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    opened(cx, handle, &terminal, &view);
    for (key, lit) in [("right", "codex"), ("right", "gemini-cli"), ("right", "more"), ("right", "star"), ("left", "more"), ("left", "gemini-cli"), ("left", "codex"), ("left", "claude-code")] {
        let boxes = press(cx, handle, key);
        assert_eq!(lit_tab(&boxes), [lit], "{key}: {boxes:?}");
    }
    // A tab of an agent that told no models has the one row that goes on with it, and none of the Thread's own agent's.
    let boxes = press(cx, handle, "right");
    assert!(boxes.contains_key("chat-model-continue-codex"), "the row that goes on with Codex: {boxes:?}");
    assert!(names_with(&boxes, "chat-setting-model-").is_empty(), "no model of Claude is on Codex's tab: {boxes:?}");
    press(cx, handle, "left");
    // With words in the search the keys are the caret's: the tab stays.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("son", window, cx))).unwrap();
    let typed = seen(cx, handle);
    assert_eq!(names_with(&typed, "chat-setting-model-").len(), 1, "the words went into the search of the lit tab: {typed:?}");
    assert_eq!(lit_tab(&typed), ["claude-code"]);
    let after = press(cx, handle, "right");
    assert_eq!(lit_tab(&after), ["claude-code"], "Right moves the caret while words stand in the search: {after:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_search_looks_in_the_lit_tab_only_and_a_tab_that_knows_no_models_has_one_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    opened(cx, handle, &terminal, &view);
    let codex = press(cx, handle, "right");
    assert_eq!(rows_of(&codex, "codex").len(), 2, "what Codex listed, and nothing of Claude's: {codex:?}");
    assert!(!codex.contains_key("chat-model-continue-codex"), "an agent with a list has no row that goes on without a model: {codex:?}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("mini", window, cx))).unwrap();
    let narrowed = seen(cx, handle);
    assert_eq!(rows_of(&narrowed, "codex").len(), 1, "one of the two is left for `mini`: {narrowed:?}");
    // Words that stand in the search do not go to another tab: the tab that is pressed starts with an empty search and its own list.
    click(cx, handle, "chat-model-tab-gemini-cli");
    let gemini = seen(cx, handle);
    assert_eq!(lit_tab(&gemini), ["gemini-cli"], "{gemini:?}");
    assert!(gemini.contains_key("chat-model-continue-gemini-cli"), "{gemini:?}");
    click(cx, handle, "chat-model-tab-codex");
    let again = seen(cx, handle);
    assert_eq!(rows_of(&again, "codex").len(), 2, "the words of the other tab are not kept: {again:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_star_tab_lists_the_starred_models_of_every_agent_with_the_mark_of_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    star(cx, &view, &[("Claude Code", &["opus"]), ("Codex", &["gpt-6.1-mini"])]);
    opened(cx, handle, &terminal, &view);
    // The star is the first tab: press it.
    click(cx, handle, "chat-model-tab-star");
    let boxes = seen(cx, handle);
    assert_eq!(lit_tab(&boxes), ["star"], "{boxes:?}");
    assert!(boxes.contains_key("chat-setting-model-opus"), "the model of Claude that is starred: {boxes:?}");
    assert_eq!(rows_of(&boxes, "codex").len(), 1, "the one of Codex that is starred: {boxes:?}");
    assert!(!boxes.contains_key("chat-setting-model-sonnet") && !boxes.contains_key("chat-setting-model-haiku"), "and none that is not: {boxes:?}");
    assert!(boxes.contains_key("chat-model-row-agent-mark"), "each row is told by the mark of its agent: {boxes:?}");
    // Both rows carry their stars as the rows of a list do.
    assert!(boxes.keys().any(|name| name.starts_with("chat-model-star-on-")), "a starred row says so: {boxes:?}");
    // With nothing starred anywhere, the tab says how a model is starred and offers no row.
    star(cx, &view, &[]);
    let bare = seen(cx, handle);
    assert!(bare.contains_key("chat-model-quiet"), "the words that say how to star a model: {bare:?}");
    assert!(names_with(&bare, "chat-setting-model-").is_empty(), "{bare:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_press_under_another_tab_asks_the_window_to_switch_and_carries_the_model_where_the_tab_listed_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    let (asked, _listening) = watch_picks(&view, cx);
    forget_told();
    opened(cx, handle, &terminal, &view);
    press(cx, handle, "right");
    let boxes = seen(cx, handle);
    let rows = rows_of(&boxes, "codex");
    let mini = rows.iter().find(|name| name.contains("mini")).unwrap_or_else(|| panic!("the row of the small model is drawn: {boxes:?}")).clone();
    click(cx, handle, &mini);
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent codex model gpt-6.1-mini alt=false"], "the Thread goes on with Codex, with the model of the row");
    assert!(said_so().is_empty(), "nothing is said to the Thread's own agent: {:?}", said_so());
    let gone = seen(cx, handle);
    assert!(!gone.contains_key("chat-model-tabs"), "the menu is done: {gone:?}");
    // The row that goes on with an agent that told nothing asks for the agent alone.
    asked.borrow_mut().clear();
    opened(cx, handle, &terminal, &view);
    press(cx, handle, "right");
    press(cx, handle, "right");
    click(cx, handle, "chat-model-continue-gemini-cli");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent gemini-cli alt=false"]);
}

#[gpui_kit::test]
fn shift_previews_another_agent_before_switching_with_or_without_a_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    let (asked, _listening) = watch_picks(&view, cx);
    let shift = gpui_kit::Modifiers { shift: true, ..gpui_kit::Modifiers::none() };
    opened(cx, handle, &terminal, &view);
    press(cx, handle, "right");
    let rows = rows_of(&seen(cx, handle), "codex");
    let mini = rows.iter().find(|row| row.contains("mini")).expect("the small model");
    modified_click(cx, handle, mini, shift);
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["preview codex gpt-6.1-mini"]);
    opened(cx, handle, &terminal, &view);
    press(cx, handle, "right");
    press(cx, handle, "right");
    seen(cx, handle);
    modified_click(cx, handle, "chat-model-continue-gemini-cli", shift);
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["preview codex gpt-6.1-mini", "preview gemini-cli default"]);
}

#[gpui_kit::test]
fn with_alt_the_press_asks_for_a_new_tab_and_return_takes_the_lit_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    let (asked, _listening) = watch_picks(&view, cx);
    opened(cx, handle, &terminal, &view);
    press(cx, handle, "right");
    let boxes = seen(cx, handle);
    let rows = rows_of(&boxes, "codex");
    modified_click(cx, handle, &rows[0], gpui_kit::Modifiers { alt: true, ..gpui_kit::Modifiers::none() });
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent codex model gpt-6.1 alt=true"], "alt is told to the window, which makes the tab");
    // Return takes the row that a typed word lit.
    asked.borrow_mut().clear();
    opened(cx, handle, &terminal, &view);
    press(cx, handle, "right");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("mini", window, cx))).unwrap();
    press(cx, handle, "enter");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), ["agent codex model gpt-6.1-mini alt=false"]);
}

#[gpui_kit::test]
fn a_press_under_the_own_tab_chooses_the_model_as_the_list_always_did(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let (asked, _listening) = watch_picks(&view, cx);
    forget_told();
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-setting-model-opus");
    cx.run_until_parked();
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }], "the agent is asked to use the model");
    assert!(asked.borrow().is_empty(), "and the Thread is not switched: {:?}", asked.borrow());
    let gone = seen(cx, handle);
    assert!(!gone.contains_key("chat-model-tabs"), "the menu is done: {gone:?}");
}

#[gpui_kit::test]
fn the_head_stays_inside_the_pane_at_every_width_a_menu_is_made_for(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    for width in [300.0, 420.0, 700.0, 1200.0] {
        let boxes = opened_at(cx, handle, &terminal, &view, width);
        for name in ["chat-model-tabs", "chat-model-search", "chat-model-head-rule"] {
            let Some(at) = boxes.get(name) else { continue };
            assert!(at.0 >= -0.5 && at.0 + at.2 <= width + 0.5, "{width} pt: {name} stays inside the window: {at:?}");
        }
        let drawn = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{width} pt: {name} is drawn: {:?}", boxes.keys().filter(|key| key.starts_with("chat-model")).collect::<Vec<_>>()));
        let tabs = drawn("chat-model-tabs");
        let last = drawn("chat-model-tab-gemini-cli");
        assert!(last.0 + last.2 <= tabs.0 + tabs.2 + 0.5, "{width} pt: the last tab is inside the row: {tabs:?} {last:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    }
}

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// The window at `width` by `height`, drawn until it settles, and the boxes of what is named in it.
fn drawn_at(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(px(width), px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// How far the first menu reaches in what is drawn: its top and its foot.
fn reach(boxes: &Boxes) -> (f32, f32) {
    let menu = boxes.get("chat-model-menu").unwrap_or_else(|| panic!("the first menu is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
    (menu.1, menu.1 + menu.3)
}

#[gpui_kit::test]
fn the_plan_of_the_tabbed_menu_is_never_shorter_than_the_menu_that_is_drawn_and_every_tab_keeps_the_foot_at_the_chip_and_is_no_taller_than_the_plan(cx: &mut TestAppContext) {
    use crate::testkit::chat_options::fixtures;
    let agents: Vec<(&str, serde_json::Value)> = vec![
        ("Claude Code", fixtures::claude_code()),
        ("Codex", fixtures::codex()),
        ("Codex", fixtures::codex_new()),
        ("Cursor Agent", fixtures::cursor_select()),
        ("OpenCode", fixtures::opencode()),
        ("Pi", fixtures::pi()),
        ("dsh", fixtures::dsh()),
        ("Gemini CLI", fixtures::gemini()),
    ];
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    codex_lists();
    tell(cx, &view, three_ready);
    let mut measured = 0;
    for (who, payload) in agents {
        let items = fixtures::learned(&payload);
        cx.update_window(handle, |_, window, cx| {
            close_menu(window, cx);
            terminal.update(cx, |terminal, cx| terminal.hears(&[hello(who), Event::Settings { items: items.clone() }], cx));
            view.update(cx, |_, cx| cx.notify());
        })
        .unwrap();
        // A pane so tall that no menu has to bring the field down: the menu is drawn over its chip, as tall as it is.
        let closed = cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0, 1100.0)).unwrap();
        if !closed.contains_key("chat-setting-model") {
            continue;
        }
        cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-setting-model")).unwrap();
        cx.run_until_parked();
        let Some((_, tall)) = cx.update_window(handle, |_, _, cx| view.read(cx).open_menu()).unwrap() else { continue };
        cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0, 1100.0)).unwrap();
        let open = settled(cx, handle);
        if !open.contains_key("chat-model-tabs") {
            // The chip of an agent with one row opens that row's list at once, and the list has no tabs.
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
            continue;
        }
        let (top, foot) = reach(&open);
        assert!(foot - top <= tall + 0.5, "{who}: the plan says {tall} points, the menu is {} tall", foot - top);
        // DELETED (the owner's A1196; a pin of look, a gap, rule 8): the pin that the plan stands within 40 points of the menu that is drawn. The plan is now made for the TALLEST tab (a tab of another agent has a
        // foot of its own), so the Thread's own tab, when it is a short one (Gemini CLI: one row and no levels), stands well under it, and that room is what the menu never draws.
        // Every tab is as tall as its rows (`AgentTabs::list`) and its foot (the Thread's own under its tab, what the agent said last under another: `model_menu::next_foot`), and the plan is made for the
        // tallest of them (`ChatView::other_feet`): the menu opens upward from its chip, so its foot stays where it is and only its top edge follows the rows (a list that is blank at the foot to keep the
        // strip put was the fault of `83_models_rows`).
        let tabs: Vec<String> = names_with(&open, "chat-model-tab-").into_iter().filter(|name| !name.ends_with("-lit") && !name.starts_with("chat-model-tab-named-")).collect();
        assert!(tabs.len() >= 3, "{who}: the star and two agents at least: {tabs:?}");
        for name in &tabs {
            click(cx, handle, name);
            let walked = settled(cx, handle);
            assert_eq!(lit_tab(&walked), [name["chat-model-tab-".len()..].to_string()], "{who}: the tab that was pressed is lit: {walked:?}");
            let (walked_top, walked_foot) = reach(&walked);
            assert!((walked_foot - foot).abs() <= 0.5, "{who}: {name} keeps its foot at the chip: {foot} against {walked_foot}");
            // MENDED to the new fact (the owner's A1196: the tab of another agent has a foot of its own): the pin said that no tab is taller than the first, the Thread's own, which the plan was made for; the
            // plan is now made for the tallest tab, so a tab is held to the plan.
            assert!(walked_foot - walked_top <= tall + 0.5, "{who}: {name} is no taller than the plan, which is made for the tallest tab: {} against {tall}", walked_foot - walked_top);
        }
        measured += 1;
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    }
    assert!(measured >= 5, "a tabbed menu of each agent was held to its plan: {measured}");
}

/// The chip drawn with what the agent says of its settings, and no menu open.
fn chip_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    let items = settings();
    cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        drawn_again(window, cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_menu_that_the_window_wished_open_opens_once_at_the_first_draw_and_stays_shut_once_it_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let before = chip_drawn(cx, handle, &terminal, &view);
    assert!(!before.contains_key("chat-model-menu"), "the chip is drawn and no menu is open: {before:?}");
    view.update(cx, |view, _| view.want_model_menu());
    let after = seen(cx, handle);
    assert!(after.contains_key("chat-model-menu"), "the first draw after the wish opens the menu: {after:?}");
    assert!(after.contains_key("chat-model-tabs"), "it is the first menu, with its row of tabs: {after:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    let shut = seen(cx, handle);
    assert!(!shut.contains_key("chat-model-menu"), "Escape shuts it: {shut:?}");
    let later = seen(cx, handle);
    assert!(!later.contains_key("chat-model-menu"), "the wish was served once: the menu does not open again: {later:?}");
    assert_eq!(view.read_with(cx, |view, _| view.model_menu_wish()), crate::chat_ui::agent_tabs::Wish::Idle, "nothing is wished of the menu any more");
}

#[gpui_kit::test]
fn a_menu_that_the_window_wished_open_does_not_open_over_words_that_are_being_written(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    chip_drawn(cx, handle, &terminal, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("fix the tests", window, cx)))).unwrap();
    view.update(cx, |view, _| view.want_model_menu());
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("chat-model-menu"), "words in the field: the menu does not open and take them: {boxes:?}");
    assert_eq!(view.read_with(cx, |view, _| view.model_menu_wish()), crate::chat_ui::agent_tabs::Wish::Idle, "...and the wish is gone, so that it does not come when the words are sent");
}
