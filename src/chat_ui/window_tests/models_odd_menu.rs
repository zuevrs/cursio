//! The first menu of the model's chip and the lists beside it against the shapes of what an agent reports: a list of sixty models (a press asks for the row that was
//! pressed, a search finds the one in use), and what the menu does while the agent says another list under it (an account that is switched, a list that comes late or
//! twice, a model that has no effort after the one that had) with the keys of a hand in it, with and without the row of tabs. No agent runs: it is told by hand, as an
//! engine tells it, and what a pick asks for is what `said_so` has. The same shapes as data are `tests/models_odd_shapes.rs`.

use super::mentions_and_drafts::click_on;
use super::menus_and_slash::{close_menu, drawn_again, levels_of, menu_boxes, models_of, names_with, open_menu};
use super::model_agent_tabs::{tell as tell_agents, window_of};
use super::*;
use crate::chat_options::{self, fixtures};
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use serde_json::Value;

/// The eleven dialects of `chat_options::fixtures`: the fixture, who the agent says it is, and what it says of its session.
pub(super) fn dialects() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("omp_non_reasoning", "omp", fixtures::omp_non_reasoning()),
        ("omp_reasoning", "omp", fixtures::omp_reasoning()),
        ("claude_code", "Claude Code", fixtures::claude_code()),
        ("codex", "Codex", fixtures::codex()),
        ("codex_new", "Codex", fixtures::codex_new()),
        ("cursor_select", "Cursor Agent", fixtures::cursor_select()),
        ("cursor_boolean", "Cursor Agent", fixtures::cursor_boolean()),
        ("opencode", "OpenCode", fixtures::opencode()),
        ("pi", "Pi", fixtures::pi()),
        ("dsh", "dsh", fixtures::dsh()),
        ("gemini", "Gemini CLI", fixtures::gemini()),
    ]
}

/// Which of the settings the chip of the model is for (`("setting", at)`), as the window finds it: the setting the footer's control is made of, and past the last
/// where the agent lists no model.
pub(super) fn chip_at(who: &str, items: &[chat::Setting]) -> usize {
    let id = chat_options::footer(who, items).model.map(|control| control.id).unwrap_or_default();
    items.iter().position(|setting| setting.id == id).unwrap_or(items.len())
}

/// The id of the setting that lists the models.
pub(super) fn model_id(who: &str, items: &[chat::Setting]) -> String {
    chat_options::footer(who, items).model.map(|control| control.id).unwrap_or_default()
}

/// What `open_menu` does without its last step: the chip is pressed and what opens is the first menu (or the one list that a chip with one row opens), with no list
/// beside a row of it. None where the chip cannot be pressed in a pane this wide (the bar leaves it out, or the pane clips it).
pub(super) fn first_menu(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) -> Option<Boxes> {
    close_menu(window, cx);
    tell(window, cx, terminal, view, who, items);
    crate::probe::forget();
    window.render_frame(cx);
    let at = chip_at(who, items);
    let pressed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| window.click(("setting", at), cx))).is_ok();
    if !pressed {
        return None;
    }
    Some(drawn_again(window, cx))
}

/// Tells the chat which agent it has and what that agent says of its settings, and draws it.
pub(super) fn tell(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) {
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
}

/// One step of a hand, in an update of the window of its own (a menu does what it is asked for after the update that asked).
pub(super) fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

pub(super) fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    step(cx, handle, drawn_again)
}

pub(super) fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    step(cx, handle, |window, cx| window.press(name, cx));
}

pub(super) fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    step(cx, handle, |window, cx| click_on(window, cx, name));
}

pub(super) fn shut(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    step(cx, handle, close_menu);
}

/// The values of all that the agent lists, of every setting.
pub(super) fn listed(items: &[chat::Setting]) -> Vec<String> {
    items.iter().flat_map(|setting| setting.choices.iter().map(|choice| choice.value.clone())).collect()
}

/// What the window asked the agent to set since `forget_told`, as (setting, value).
pub(super) fn asked() -> Vec<(String, String)> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            chat::Input::Set { id, value } => Some((id, value)),
            _ => None,
        })
        .collect()
}

/// Every pick asks for a value that the agent lists in `items`: a value that it does not list is a pick that does nothing (the engine leaves a value that is none of the
/// setting's alone).
fn asks_only_what_is_listed(case: &str, items: &[chat::Setting]) {
    let listed = listed(items);
    for (id, value) in asked() {
        assert!(listed.contains(&value), "{case}: a pick asked for `{value}` of `{id}`, which the agent does not list (it lists {listed:?})");
    }
}

/// The models of an account: `n` of them named for it, the one at `current` in use, and how much it thinks as three levels (a block in the menu).
fn account(name: &str, n: usize, current: usize) -> Vec<chat::Setting> {
    let rows: Vec<(String, String)> = (0..n).map(|at| (format!("{name}-{at}"), format!("{name} model {at}"))).collect();
    let list: Vec<(&str, &str, &str, &str)> = rows.iter().map(|(value, title)| ("", value.as_str(), title.as_str(), "")).collect();
    vec![models_of(&list, &rows[current].0), levels_of("medium")]
}

/// The agent's settings with sixty models more in its list, the 46th in use.
pub(super) fn with_sixty(items: Vec<chat::Setting>) -> Vec<chat::Setting> {
    items
        .into_iter()
        .map(|mut setting| {
            if setting.id == "model" || setting.category == "model" {
                setting.choices.extend((0..60).map(|at| chat::Choose { value: format!("vendor/model-{at}"), name: format!("Model {at}"), note: String::new(), group: String::new() }));
                setting.current = "vendor/model-45".into();
            }
            setting
        })
        .collect()
}

fn ready(name: &str, in_use: bool) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// The window's list when Claude Code is the Thread's agent and Codex is ready too: the first menu has the row of tabs.
fn two_ready() -> AgentList {
    AgentList { rows: vec![ready("Claude Code", true), ready("Codex", false)], current: "Claude Code".into(), ..AgentList::default() }
}

/// Whether `row` stands inside the frame `(top, bottom)`, as far as it is drawn.
fn in_sight(row: (f32, f32, f32, f32), top: f32, bottom: f32) -> bool {
    row.1 >= top - 0.5 && row.1 + row.3 <= bottom + 0.5
}

// ---- sixty rows -----------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn with_sixty_models_every_dialect_has_a_field_and_a_press_asks_for_the_row_that_was_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (mut opened, mut out_of_sight) = (0, Vec::new());
    for (label, who, said) in dialects() {
        // omp's row of the models opens omp's own window of models (`omp_model_sheet`), which is no list of the menu.
        if who == "omp" {
            continue;
        }
        let items = with_sixty(fixtures::learned(&said));
        let id = model_id(who, &items);
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_at(who, &items));
        assert!(boxes.contains_key("chat-model-search"), "{label}: sixty models have a field to search in: {:?}", names_with(&boxes, "chat-"));
        opened += 1;
        // Where the model in use stands: in the list's frame (`chat-model-side` beside a menu, the window where the agent has the one list) or out of it.
        let in_use = format!("chat-setting-{id}-vendor-model-45");
        let (top, bottom) = boxes.get("chat-model-side").map_or((0.0, 760.0), |frame| (frame.1, frame.1 + frame.3));
        match boxes.get(&in_use).copied() {
            None => out_of_sight.push(format!("{label}: not drawn")),
            Some(row) if !in_sight(row, top, bottom) => out_of_sight.push(format!("{label}: at {row:?} of a list from {top} to {bottom}")),
            Some(_) => {}
        }
        // A press on a row asks for the model of that row, and no other.
        let wanted = format!("chat-setting-{id}-vendor-model-3");
        if boxes.contains_key(&wanted) {
            forget_told();
            click(cx, handle, &wanted);
            assert_eq!(asked(), [(id.clone(), "vendor/model-3".to_string())], "{label}: the row that was pressed is the model that is asked for");
        }
        shut(cx, handle);
    }
    eprintln!("sixty models, the model in use out of the list's sight: {out_of_sight:#?}");
    assert!(opened >= 8, "the lists were opened ({opened})");
}

#[gpui_kit::test]
fn with_the_row_of_tabs_sixty_models_are_found_by_a_word_and_a_press_asks_for_the_row_that_was_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell_agents(cx, &view, two_ready);
    let items = with_sixty(fixtures::learned(&fixtures::claude_code()));
    let (id, at) = (model_id("Claude Code", &items), chip_at("Claude Code", &items));
    step(cx, handle, close_menu);
    let boxes = step(cx, handle, |window, cx| open_menu(window, cx, &terminal, &view, "Claude Code", &items, at));
    assert!(boxes.contains_key("chat-model-tabs") && boxes.contains_key("chat-model-search"), "the row of tabs and the field: {:?}", names_with(&boxes, "chat-model-"));
    let in_use = format!("chat-setting-{id}-vendor-model-45");
    let frame = boxes.get("chat-model-inline-list").copied().expect("the list under the field");
    eprintln!("tabs, sixty models: the one in use {:?} in a list at {frame:?}", boxes.get(&in_use));
    // A word finds the model in use, and a press on it asks for it.
    step(cx, handle, |window, cx| view.update(cx, |view, cx| view.type_text("model 45", window, cx)));
    let found = seen(cx, handle);
    let rows = names_with(&found, &format!("chat-setting-{id}-"));
    assert_eq!(rows, std::slice::from_ref(&in_use), "the word finds the one model: {rows:?}");
    let frame = found.get("chat-model-inline-list").copied().expect("the list");
    assert!(in_sight(found[&in_use], frame.1, frame.1 + frame.3), "the row that was found is in sight: {:?} in {frame:?}", found[&in_use]);
    forget_told();
    click(cx, handle, &in_use);
    assert_eq!(asked(), [(id, "vendor/model-45".to_string())], "a press asks for the model of the row");
}

// ---- the agent says another list under an open menu ---------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_list_that_is_open_when_the_account_is_switched_asks_only_for_the_models_the_new_account_lists(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let (first, second) = (account("alpha", 3, 0), account("beta", 2, 0));
    let at = chip_at("OpenCode", &first);
    let before = menu_boxes(cx, handle, &terminal, &view, "OpenCode", &first, at);
    assert_eq!(names_with(&before, "chat-setting-model-"), ["chat-setting-model-alpha-0", "chat-setting-model-alpha-1", "chat-setting-model-alpha-2"]);
    // The account is switched: the agent says its other models, one of them in use.
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "OpenCode", &second));
    let after = seen(cx, handle);
    let rows = names_with(&after, "chat-setting-model-");
    eprintln!("account switched under an open list: menu {} rows {rows:?}", after.contains_key("chat-model-menu"));
    // The list is either gone with the menu or says what the agent says now, and a row of it that is pressed is a model of the new account.
    assert!(rows.is_empty() || rows == ["chat-setting-model-beta-0", "chat-setting-model-beta-1"], "the list is the old account's: {rows:?}");
    forget_told();
    if let Some(last) = rows.last() {
        click(cx, handle, last);
    }
    asks_only_what_is_listed("account switched, a press", &second);
    shut(cx, handle);
}

#[gpui_kit::test]
fn the_keys_in_a_list_that_is_open_when_the_account_is_switched_choose_only_what_the_new_account_lists(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let first = with_sixty(account("alpha", 3, 0));
    let second = account("beta", 2, 0);
    let before = menu_boxes(cx, handle, &terminal, &view, "OpenCode", &first, chip_at("OpenCode", &first));
    assert!(before.contains_key("chat-model-search"), "sixty models have a field: {:?}", names_with(&before, "chat-model-"));
    // A word is typed, the account is switched, and the keys go on: down to a row and Return.
    step(cx, handle, |window, cx| view.update(cx, |view, cx| view.type_text("model 4", window, cx)));
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "OpenCode", &second));
    forget_told();
    key(cx, handle, "down");
    key(cx, handle, "down");
    key(cx, handle, "enter");
    asks_only_what_is_listed("account switched, the keys", &second);
    // Whatever is left open is shut by Escape, a list first and then the menu: three presses at most, and nothing stays.
    shut(cx, handle);
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("chat-model-menu") && names_with(&boxes, "chat-setting-model-").is_empty(), "Escape shuts what is open: {:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn with_the_row_of_tabs_the_list_says_the_new_account_s_models_and_asks_only_for_them(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell_agents(cx, &view, two_ready);
    let (first, second) = (account("alpha", 3, 0), account("beta", 2, 0));
    step(cx, handle, close_menu);
    let before = step(cx, handle, |window, cx| open_menu(window, cx, &terminal, &view, "Claude Code", &first, chip_at("Claude Code", &first)));
    assert_eq!(names_with(&before, "chat-setting-model-").len(), 3, "the three models of the first account: {:?}", names_with(&before, "chat-"));
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "Claude Code", &second));
    let after = seen(cx, handle);
    let rows = names_with(&after, "chat-setting-model-");
    eprintln!("tabs, account switched: menu {} rows {rows:?}", after.contains_key("chat-model-menu"));
    assert!(rows.is_empty() || rows == ["chat-setting-model-beta-0", "chat-setting-model-beta-1"], "the list is the old account's: {rows:?}");
    forget_told();
    if let Some(last) = rows.last() {
        click(cx, handle, last);
    }
    asks_only_what_is_listed("tabs, account switched", &second);
    shut(cx, handle);
}

#[gpui_kit::test]
fn with_the_row_of_tabs_the_keys_choose_only_what_the_new_account_lists_though_a_row_was_lit_far_down_the_old_list(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell_agents(cx, &view, two_ready);
    let first = with_sixty(account("alpha", 3, 0));
    let second = account("beta", 2, 0);
    step(cx, handle, close_menu);
    let before = step(cx, handle, |window, cx| open_menu(window, cx, &terminal, &view, "Claude Code", &first, chip_at("Claude Code", &first)));
    assert!(before.contains_key("chat-model-tabs") && before.contains_key("chat-model-search"), "the row of tabs and the field: {:?}", names_with(&before, "chat-model-"));
    // A word that every model of both accounts has is typed and the keys walk down the list: a row far down it is lit when the account is switched.
    step(cx, handle, |window, cx| view.update(cx, |view, cx| view.type_text("model", window, cx)));
    for _ in 0..6 {
        key(cx, handle, "down");
    }
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "Claude Code", &second));
    let after = seen(cx, handle);
    eprintln!("tabs, account switched under a lit row: {:?}", names_with(&after, "chat-setting-model-"));
    forget_told();
    key(cx, handle, "enter");
    asks_only_what_is_listed("tabs, account switched, the keys", &second);
    shut(cx, handle);
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("chat-model-menu") && names_with(&boxes, "chat-setting-model-").is_empty(), "Escape shuts what is open: {:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn a_menu_that_is_open_while_the_models_load_has_them_when_they_come_and_the_same_list_twice_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let loaded = fixtures::learned(&fixtures::codex_new());
    let loading: Vec<chat::Setting> = loaded.iter().filter(|setting| setting.id != "model" && setting.category != "model").cloned().collect();
    // The agent has said its levels and its Fast mode and not yet its models: the menu has a row of Model that holds Fast mode.
    let first = menu_boxes(cx, handle, &terminal, &view, "Codex", &loading, chip_at("Codex", &loading));
    assert!(first.contains_key("chat-model-menu"), "the menu is open while the models load: {:?}", names_with(&first, "chat-"));
    assert!(names_with(&first, "chat-setting-model-").is_empty(), "no model yet: {:?}", names_with(&first, "chat-setting-model-"));
    // The models come, and then the same list again.
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "Codex", &loaded));
    let once = seen(cx, handle);
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "Codex", &loaded));
    let twice = seen(cx, handle);
    let (a, b) = (names_with(&once, "chat-"), names_with(&twice, "chat-"));
    eprintln!("the models came late: menu {} drawn {a:?}", once.contains_key("chat-model-menu"));
    assert_eq!(a, b, "the same list twice changes nothing that is drawn");
    // What is open says the models that came, or is shut; a press on one of them asks for it, and Escape shuts the rest.
    let id = model_id("Codex", &loaded);
    let models: Vec<String> = names_with(&twice, &format!("chat-setting-{id}-")).into_iter().filter(|name| !name.ends_with("-switch")).collect();
    if twice.contains_key("chat-model-menu") && twice.contains_key("chat-model-side") {
        assert!(!models.is_empty(), "the menu is open and the models came, so its list has them: {:?}", names_with(&twice, "chat-"));
    }
    forget_told();
    if let Some(last) = models.last() {
        click(cx, handle, last);
    }
    asks_only_what_is_listed("the models came late", &loaded);
    shut(cx, handle);
    let boxes = seen(cx, handle);
    assert!(!boxes.contains_key("chat-model-menu"), "Escape shuts the menu: {:?}", names_with(&boxes, "chat-"));
}

#[gpui_kit::test]
fn a_menu_that_is_open_when_the_model_changes_to_one_with_no_effort_has_no_block_left_without_a_track(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let with_effort = account("alpha", 3, 0);
    let without: Vec<chat::Setting> = with_effort.iter().filter(|setting| setting.category != "thought_level").cloned().collect();
    let before = menu_boxes(cx, handle, &terminal, &view, "OpenCode", &with_effort, chip_at("OpenCode", &with_effort));
    assert!(before.contains_key("chat-effort-card"), "three levels are a block in the menu: {:?}", names_with(&before, "chat-"));
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "OpenCode", &without));
    let after = seen(cx, handle);
    eprintln!("the effort is gone under an open menu: {:?}", names_with(&after, "chat-"));
    // The hairline over the block is where the block is: a menu does not keep a rule over nothing.
    assert_eq!(after.contains_key("chat-effort-rule"), after.contains_key("chat-effort-card"), "a hairline over a block that is gone: {:?}", names_with(&after, "chat-"));
    shut(cx, handle);
}

#[gpui_kit::test]
fn a_list_that_is_the_whole_menu_of_the_chip_shuts_when_the_account_is_switched_and_the_next_one_is_the_new_account_s(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // An agent that has models and nothing else to choose: the chip opens the one list.
    let only_models = |name: &str, n: usize| vec![account(name, n, 0).remove(0)];
    let (first, second) = (only_models("alpha", 3), only_models("beta", 2));
    let before = menu_boxes(cx, handle, &terminal, &view, "Gemini CLI", &first, chip_at("Gemini CLI", &first));
    assert!(!before.contains_key("chat-model-menu"), "one row is a list and no menu: {:?}", names_with(&before, "chat-"));
    assert_eq!(names_with(&before, "chat-setting-model-").len(), 3, "the list of the first account: {:?}", names_with(&before, "chat-"));
    step(cx, handle, |window, cx| tell(window, cx, &terminal, &view, "Gemini CLI", &second));
    let after = seen(cx, handle);
    let rows = names_with(&after, "chat-setting-model-");
    assert!(rows.is_empty() || rows == ["chat-setting-model-beta-0", "chat-setting-model-beta-1"], "the list is the old account's: {rows:?}");
    forget_told();
    if let Some(last) = rows.last() {
        click(cx, handle, last);
    }
    asks_only_what_is_listed("the one list, account switched", &second);
    // The next list that a hand opens is the new account's.
    let next = menu_boxes(cx, handle, &terminal, &view, "Gemini CLI", &second, chip_at("Gemini CLI", &second));
    assert_eq!(names_with(&next, "chat-setting-model-"), ["chat-setting-model-beta-0", "chat-setting-model-beta-1"]);
    shut(cx, handle);
}