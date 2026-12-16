//! What a Thread draws of the options that no card names, as the adapters of 2026-10-29 offer them (fix130, g4): `ultracode` of `claude-agent-acp 0.99.0` (a
//! boolean), and `fast-mode` (a boolean) and `collaboration_mode` (a select of a category of its own) of `codex-acp 2.3.0`. The answer, found by reading `calm`,
//! `calm_rows` and `chat_options`, then pinned here: NONE is dropped. A switch is a row below the second hairline of the first menu of the model's chip, whose list
//! is one row with the switch on it (a click on the row sends the other value), and a chip of the bar only while it is on; a select is a row with its values and a chip
//! only while it is not the agent's own default. Fast mode is the one that has a place of its own, a button of the fixed row of that menu (`fast_mode_home.rs`). No agent
//! runs: the settings are what `learn_settings` made of a `session/new` shaped as the canary's facts (ids and names only), and what the window said to the agent
//! is read from `said_so`.

use super::*;
use crate::testkit::chat_options::fixtures;
use serde_json::{Value, json};

/// `claude-agent-acp 0.99.0`, as to its options.
fn claude(ultracode: bool) -> Vec<chat::Setting> {
    let said = json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default", "options": [
            {"value": "default", "name": "Manual"}, {"value": "acceptEdits", "name": "Accept edits"}, {"value": "plan", "name": "Plan"},
            {"value": "auto", "name": "Auto"}, {"value": "bypassPermissions", "name": "Bypass permissions"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "model-a", "options": [
            {"value": "model-a", "name": "model-a"}, {"value": "model-b", "name": "model-b"}]},
        {"id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "default", "options": [
            {"value": "default", "name": "Default"}, {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"},
            {"value": "high", "name": "High"}, {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}]},
        {"id": "ultracode", "name": "Ultracode", "category": "model_config", "type": "boolean", "currentValue": ultracode}
    ]});
    fixtures::learned(&said)
}

/// `codex-acp 2.3.0`, as to its options, with the collaboration mode that is given.
fn codex(collaboration: &str) -> Vec<chat::Setting> {
    let said: Value = json!({"configOptions": [
        {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "agent", "options": [
            {"value": "read-only", "name": "Read-only"}, {"value": "workspace-write", "name": "Workspace access"},
            {"value": "agent", "name": "Auto review"}, {"value": "agent-full-access", "name": "Full access"}]},
        {"id": "collaboration_mode", "name": "Collaboration mode", "category": "collaboration_mode", "type": "select", "currentValue": collaboration, "options": [
            {"value": "default", "name": "Default"}, {"value": "plan", "name": "Plan"}]},
        {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "model-a", "options": [
            {"value": "model-a", "name": "model-a"}, {"value": "model-b", "name": "model-b"}]},
        {"id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "ultra", "options": [
            {"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"},
            {"value": "xhigh", "name": "Xhigh"}, {"value": "max", "name": "Max"}, {"value": "ultra", "name": "Ultra"}]},
        {"id": "fast-mode", "name": "Fast mode", "category": "model_config", "type": "boolean", "currentValue": false}
    ]});
    fixtures::learned(&said)
}

/// What the window draws at 860 points once the agent has said who it is and what its settings are (the menu that is open is shut first).
fn agent_says(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) -> Boxes {
    close_menu(window, cx);
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.resize(gpui_kit::size(px(860.0), px(760.0)));
    window.bounds_changed(cx);
    drawn_again(window, cx)
}

/// What the first menu of the model's chip draws: a menu that is open is shut first, and the list of models is not opened.
fn the_first_menu(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        click_on(window, cx, "chat-setting-model");
        drawn_again(window, cx)
    })
    .unwrap()
}

/// A press on the row `row` of the first menu: what is drawn now, and what the window said to the agent because of it. The drawing is a second turn of the window,
/// as `fast_mode_home.rs` does it: a press that shuts the menu is seen in the frame after the one that handled it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) -> (Boxes, Vec<chat::Input>) {
    let said = cx
        .update_window(handle, |_, window, cx| {
            forget_told();
            click_on(window, cx, row);
            window.render_frame(cx);
            said_so()
        })
        .unwrap();
    let drawn = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    (drawn, said)
}

fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

#[gpui_kit::test]
fn claudes_ultracode_is_a_row_with_a_switch_and_is_a_chip_of_the_bar_only_while_it_is_on(cx: &mut TestAppContext) {
    let (who, off) = ("Claude", claude(false));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // Nothing of what the adapter offers is dropped, and the switch is the agent's own boolean with its words.
    assert!(off.iter().any(|setting| setting.id == "ultracode" && setting.current == "false" && setting.name == "Ultracode"), "{off:?}");
    // At rest the bar has the model and nothing else (the mode is a row of the model's menu): the switch is off. The three dots have nothing behind them.
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &off)).unwrap();
    assert!(bar.contains_key("chat-setting-model") && !bar.contains_key("chat-setting-mode"), "{:?}", names_with(&bar, "chat-"));
    for name in ["chat-setting-ultracode", "chat-more"] {
        assert!(!bar.contains_key(name), "{name} is not in the bar at rest: {:?}", names_with(&bar, "chat-"));
    }

    // The first menu has it as a row of its own below the second hairline, after the row of the mode, and Fast mode's place (the list of models) has nothing of it. (Mended for the owner's
    // A1399: the mode is a row of this menu again, the first below the hairline, as it was before A933d made it the chip of the foot line.)
    let first = the_first_menu(cx, handle);
    assert!(
        first.contains_key("chat-model-row-ultracode") && first.contains_key("chat-model-row-mode"),
        "the rows of the settings: {:?}",
        names_with(&first, "chat-")
    );
    let (list, said) = press(cx, handle, "chat-model-row-ultracode");
    assert!(said.is_empty(), "a press on the row opens its list and says nothing: {said:?}");
    assert!(
        list.contains_key("chat-setting-ultracode-switch") && list.contains_key("chat-menu-ultracode-switch-title"),
        "the list of the row is one row with a switch on it: {:?}",
        names_with(&list, "chat-")
    );
    assert!(
        !list.contains_key("chat-setting-ultracode-true") && !list.contains_key("chat-setting-ultracode-false"),
        "there is no On and no Off: {:?}",
        names_with(&list, "chat-")
    );
    // A press on the switch asks the agent for the other value, and shuts the menu.
    let (after, said) = press(cx, handle, "chat-setting-ultracode-switch");
    assert_eq!(said, [set("ultracode", "true")], "the switch sends the other value of the option");
    assert!(!after.contains_key("chat-setting-ultracode-switch"), "the menu is shut by it: {:?}", names_with(&after, "chat-"));

    // On: the bar has a short chip for it with its marker, and the row of the menu is the way to turn it off.
    let on = claude(true);
    let lit = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &on)).unwrap();
    assert!(lit.contains_key("chat-setting-ultracode") && lit.contains_key("chat-opt-ultracode-mark"), "Ultracode is on: {:?}", names_with(&lit, "chat-"));
    the_first_menu(cx, handle);
    press(cx, handle, "chat-model-row-ultracode");
    let (_, said) = press(cx, handle, "chat-setting-ultracode-switch");
    assert_eq!(said, [set("ultracode", "false")], "on, the row sends the other value: off");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn codexs_collaboration_mode_is_a_row_with_its_values_and_a_chip_only_while_it_is_not_default_and_fast_mode_keeps_its_place(cx: &mut TestAppContext) {
    let (who, rest) = ("Codex", codex("default"));
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &rest)).unwrap();
    for name in ["chat-setting-collaboration_mode", "chat-setting-fast-mode", "chat-more"] {
        assert!(!bar.contains_key(name), "{name} is not in the bar at rest: {:?}", names_with(&bar, "chat-"));
    }
    // The select that no card names is a row with its values, and a press on one of them is the agent's value id.
    let first = the_first_menu(cx, handle);
    assert!(first.contains_key("chat-model-row-collaboration-mode"), "{:?}", names_with(&first, "chat-"));
    // MENDED to the new fact: Fast mode is no row of the list of settings, it is the first button of the fixed row of the menu (`chat-model-foot`) and stands inside it.
    let (foot, fast) = (first.get("chat-model-foot").copied(), first.get("chat-model-row-fast-mode").copied());
    assert!(
        matches!((foot, fast), (Some(foot), Some(fast)) if fast.0 >= foot.0 - 0.5 && fast.1 >= foot.1 - 0.5 && fast.0 + fast.2 <= foot.0 + foot.2 + 0.5 && fast.1 + fast.3 <= foot.1 + foot.3 + 0.5),
        "Fast mode is a button of the fixed row of the first menu: {:?}",
        names_with(&first, "chat-")
    );
    let (list, _) = press(cx, handle, "chat-model-row-collaboration-mode");
    for row in ["chat-setting-collaboration_mode-default", "chat-setting-collaboration_mode-plan"] {
        assert!(list.contains_key(row), "{row} is in the list of the row: {:?}", names_with(&list, "chat-"));
    }
    let (_, said) = press(cx, handle, "chat-setting-collaboration_mode-plan");
    assert_eq!(said, [set("collaboration_mode", "plan")]);

    // Chosen, it is a chip of the bar with the agent's own words: it is not the default any more.
    let plan = codex("plan");
    let lit = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &plan)).unwrap();
    assert!(lit.contains_key("chat-setting-collaboration_mode"), "{:?}", names_with(&lit, "chat-"));

    // Fast mode is a button of the fixed row of the first menu, a switch like the one above, and sends the other value of its own id (a dash in it).
    let open = menu_boxes(cx, handle, &terminal, &view, who, &rest, chip_of(&rest, "model"));
    assert!(open.contains_key("chat-setting-fast-mode-switch"), "{:?}", names_with(&open, "chat-"));
    let (_, said) = press(cx, handle, "chat-setting-fast-mode-switch");
    assert_eq!(said, [set("fast-mode", "true")]);
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
