//! The card that asks `Turn on "X"?` says what a plugin declares in one dim line, `Declares: ...`, with the quiet words `declared, not enforced`,
//! and only where the plugin declares something: a plugin that says nothing gets the card it had.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};

fn plugin(id: &str, capabilities: &[&str]) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: id.into(),
        status: PluginStatus::Off,
        capabilities: capabilities.iter().map(|word| word.to_string()).collect(),
        ..Default::default()
    }
}

fn ask(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.plugins.asking = Some(id.to_string());
            cx.notify();
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_that_asks_to_turn_a_plugin_on_says_what_it_declares_and_that_nothing_is_enforced_and_only_where_it_declares(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.set_plugins(vec![plugin("notes", &["panes.read", "ui.panel"]), plugin("script", &[])], true, cx))
    })
    .unwrap();

    ask(cx, handle, &view, "notes");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm"), "the card is open; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("plugin-confirm-declares"), "the line is drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("plugins asking declares: panes.read, ui.panel (declared, not enforced)"), "{told}");
    assert!(!told.to_lowercase().contains("enforced by cursio") && !told.contains("verified"), "the card does not say that anything is checked: {told}");

    ask(cx, handle, &view, "script");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm") && !boxes.has("plugin-confirm-declares"), "a plugin that declares nothing gets the card it had");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking: turn on script") && !told.contains("plugins asking declares"), "{told}");
}
