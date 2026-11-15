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

#[gpui_kit::test]
fn the_card_that_asks_to_turn_a_plugin_on_says_that_it_checks_a_turn_at_its_end_and_never_allows_and_only_for_a_plugin_that_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let checking = PluginSummary { checks_turns: true, ..plugin("checker", &[]) };
    let both = PluginSummary { checks_turns: true, ..plugin("both", &["panes.read"]) };
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| view.set_plugins(vec![checking, both, plugin("script", &[])], true, cx))
    })
    .unwrap();

    // The line stands alone for a plugin that declares nothing else: it is a reason for the card's dim lines to be there at all.
    ask(cx, handle, &view, "checker");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm") && boxes.has("plugin-confirm-checks"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugin-confirm-declares"), "it declares no capability");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking checks: Checks a turn at its end: can hold Done, never allow"), "{told}");

    // And with the capabilities it declares: both lines.
    ask(cx, handle, &view, "both");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-declares") && boxes.has("plugin-confirm-checks"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());

    ask(cx, handle, &view, "script");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm") && !boxes.has("plugin-confirm-checks"), "a plugin that does not check turns gets the card it had");
    let told = said(cx, &view);
    assert!(!told.contains("plugins asking checks"), "{told}");
}
