//! A Thread of dsh as the adapter of 2026-10-29 shapes it (fix130, g2): a `session/new` with the options `model` and `reasoning_effort`, NO `modes` and NO
//! option of the category `mode` (dsh 0.1.5-rc.2 started as `dsh --profile acp`, which is `deepseek-harness-acp 0.0.1`; the owner's canary of that day). The
//! card of dsh still names two modes, `agent` and `plan`, for the older package `@deepseek-ai/dsh-acp` and for a newer dsh, so this
//! says what the Thread does TODAY with none: nothing is drawn for a mode, in the bar or in the first menu, and the older frame beside it is the proof that the
//! test would see a mode if there were one. No agent runs: the settings are what `learn_settings` made of a `session/new` shaped as the fact (ids and names only;
//! the models are `model-a` and `model-b`), and nothing is said to an agent.

use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use serde_json::{Value, json};

/// The `session/new` of `deepseek-harness-acp 0.0.1`: its models in ONE group, and four levels of reasoning; no `modes` key at all.
fn session_new() -> Value {
    json!({
        "sessionId": "session-a",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "[\"group-a\",\"model-a\"]", "options": [
                {"group": "group-a", "name": "Group A", "options": [
                    {"value": "[\"group-a\",\"model-a\"]", "name": "model-a"},
                    {"value": "[\"group-a\",\"model-b\"]", "name": "model-b"}
                ]}
            ]},
            {"id": "reasoning_effort", "name": "Reasoning effort", "category": "thought_level", "type": "select", "currentValue": "high", "options": [
                {"value": "off", "name": "Off"},
                {"value": "low", "name": "Low"},
                {"value": "high", "name": "High"},
                {"value": "max", "name": "Max"}
            ]}
        ]
    })
}

/// The names that a mode is drawn by: its chip, its row of the first menu and the rows of its list, as the probes of the window call them. The model's own
/// names begin with the same letters (`chat-setting-model`, `chat-model-row-model`), so the three that stand alone are compared whole.
fn mode_names(boxes: &Boxes) -> Vec<String> {
    let alone = ["chat-setting-mode", "chat-opt-mode", "chat-model-row-mode"];
    let lists = ["chat-setting-mode-", "chat-opt-mode-", "chat-menu-mode-"];
    boxes.keys().filter(|name| alone.contains(&name.as_str()) || lists.iter().any(|prefix| name.starts_with(prefix))).cloned().collect()
}

#[gpui_kit::test]
fn a_dsh_thread_whose_adapter_offers_no_modes_has_no_mode_chip_and_no_mode_row(cx: &mut TestAppContext) {
    let items = fixtures::learned(&session_new());
    assert!(items.iter().any(|setting| setting.id == "model") && items.iter().any(|setting| setting.id == "reasoning_effort"), "{items:?}");
    assert!(items.iter().all(|setting| setting.id != "mode" && setting.category != "mode"), "the adapter offers no mode, so the Thread learns none: {items:?}");
    let footer = chat_options::footer("dsh", &items);
    assert!(footer.mode.is_none(), "no mode to give the bar or the menu");
    assert!(footer.model.is_some(), "the model it has");

    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let open = menu_boxes(cx, handle, &terminal, &view, "dsh", &items, chip_of(&items, "model"));
    assert!(open.keys().any(|name| name.starts_with("chat-setting-model-")), "the list of models is open: {:?}", names_with(&open, "chat-"));
    assert!(mode_names(&open).is_empty(), "nothing of a mode is drawn, in the bar or in the menu: {:?}", names_with(&open, "chat-"));
    let bar = cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        drawn_again(window, cx)
    })
    .unwrap();
    assert!(bar.contains_key("chat-setting-model"), "the model is in the bar: {:?}", names_with(&bar, "chat-"));
    assert!(mode_names(&bar).is_empty() && !bar.contains_key("chat-more"), "and nothing else of the settings: {:?}", names_with(&bar, "chat-"));
}

#[gpui_kit::test]
fn the_frame_of_the_older_dsh_package_has_its_mode_chip_so_the_test_above_can_see_one(cx: &mut TestAppContext) {
    // `@deepseek-ai/dsh-acp`, the frame of `chat_options.rs` that the two rows of the card were read from: it offers modes, so the bar has the chip for the mode it begins in, and the
    // first menu has no row that says it again (mended for the owner's A933d: the chip is the one door while the foot line has room for it). It is the same window, the same agent
    // name and the same probes as above, so `mode_names` sees the chip here where it saw nothing there.
    let items = fixtures::learned(&fixtures::dsh());
    assert!(chat_options::footer("dsh", &items).mode.is_some(), "the older frame offers modes");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let open = menu_boxes(cx, handle, &terminal, &view, "dsh", &items, chip_of(&items, "model"));
    assert!(!open.contains_key("chat-model-row-mode"), "the first menu has no row of the mode: {:?}", names_with(&open, "chat-"));
    assert!(mode_names(&open).iter().any(|name| name == "chat-setting-mode"), "and the chip of the mode is in the foot line: {:?}", names_with(&open, "chat-"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
