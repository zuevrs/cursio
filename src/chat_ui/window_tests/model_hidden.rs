//! The models that the person left out of an agent's list of models (`[model_hidden]`, `chat_ui::model_hidden`): a hidden model has no row in the list of the Thread, the model in use keeps its row
//! whatever the file says, what is hidden for another agent is not hidden here, and with the table empty the list is the one the agent gave. No agent runs: what the window tells a Thread is
//! given by `set_model_hidden`.

use super::*;
use crate::testkit::chat_options::fixtures;
use serde_json::json;
use std::collections::BTreeMap;

/// An agent that says it has three models of one company, the first in use.
fn three_models() -> Vec<chat::Setting> {
    fixtures::learned(&json!({
        "sessionId": "hidden-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus", "options": [
                {"value": "opus", "name": "Opus 4.5"}, {"value": "sonnet", "name": "Sonnet 4.5"}, {"value": "haiku", "name": "Haiku 4.5"}
            ]},
        ]
    }))
}

/// Tells the Thread which agent it has and what the agent says of its settings, and draws it.
fn tell(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) {
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
}

fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

/// The list of models, open: the chip pressed (an agent with one row has the list at once, and the first menu has its row of models pressed).
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, items: &[chat::Setting]) -> Boxes {
    step(cx, handle, |window, cx| {
        window.click(("setting", chip_of(items, "model")), cx);
        drawn_again(window, cx)
    });
    if !step(cx, handle, drawn_again).contains_key("chat-setting-model-opus") {
        step(cx, handle, |window, cx| click_on(window, cx, "chat-model-row-model"));
    }
    step(cx, handle, drawn_again)
}

fn hide(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, hidden: &[(&str, &[&str])]) {
    let said: BTreeMap<String, Vec<String>> = hidden.iter().map(|(agent, values)| (agent.to_string(), values.iter().map(|value| value.to_string()).collect())).collect();
    step(cx, handle, |_, cx| view.update(cx, |view, _| view.set_model_hidden(&said)));
}

#[gpui_kit::test]
fn a_hidden_model_has_no_row_in_the_list_and_the_one_in_use_keeps_its_row_whatever_the_file_says(cx: &mut TestAppContext) {
    let items = three_models();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        tell(window, cx, &terminal, &view, "Claude", &items);
    });
    // The file says nothing: the list is the one the agent gave.
    let plain = open_list(cx, handle, &items);
    for value in ["opus", "sonnet", "haiku"] {
        assert!(plain.contains_key(&format!("chat-setting-model-{value}")), "{value} is a row: {:?}", names_with(&plain, "chat-setting-model-"));
    }
    step(cx, handle, close_menu);
    step(cx, handle, close_menu);

    // Two are left out for this agent, and one of them is the model in use: the other has no row, and the one in use keeps its own.
    hide(cx, handle, &view, &[("claude", &["sonnet", "opus"])]);
    let after = open_list(cx, handle, &items);
    assert!(!after.contains_key("chat-setting-model-sonnet"), "a hidden model has no row: {:?}", names_with(&after, "chat-setting-model-"));
    assert!(after.contains_key("chat-setting-model-opus"), "the model in use is in its list: {:?}", names_with(&after, "chat-setting-model-"));
    assert!(after.contains_key("chat-setting-model-haiku"), "and what is not hidden stays: {:?}", names_with(&after, "chat-setting-model-"));
    step(cx, handle, close_menu);
    step(cx, handle, close_menu);

    // What another agent hides is none of this agent's business.
    hide(cx, handle, &view, &[("codex", &["sonnet", "haiku"])]);
    let other = open_list(cx, handle, &items);
    assert_eq!(names_with(&other, "chat-setting-model-"), names_with(&plain, "chat-setting-model-"), "the list is the one the agent gave");
    step(cx, handle, close_menu);
    step(cx, handle, close_menu);

    // Shown again: the file has none left out, and every row is back.
    hide(cx, handle, &view, &[("claude", &["sonnet"])]);
    hide(cx, handle, &view, &[]);
    let again = open_list(cx, handle, &items);
    assert_eq!(names_with(&again, "chat-setting-model-"), names_with(&plain, "chat-setting-model-"), "the list is the one the agent gave");
}
