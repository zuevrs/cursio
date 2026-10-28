//! The card that asks `Turn on "X"?` says how the plugin builds and where it came from, in two dim lines under the words that say it runs
//! its own code, and only where the data is there (fix108 `o5`, L5 of fix103). A plugin that has neither gets the card it had.

use super::*;
use crate::plugin_proto::{PluginStatus, PluginSummary};

fn plugin(id: &str, build: Option<&str>, from: Option<&str>) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: id.into(),
        status: PluginStatus::Off,
        build_words: build.map(str::to_string),
        came_from: from.map(str::to_string),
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
fn the_card_that_asks_to_turn_a_plugin_on_says_how_it_builds_and_where_it_came_from_and_only_where_it_knows(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_plugins(
                vec![
                    plugin("notes", Some("cargo build --release"), Some("https://example.com/owner/notes.git at 0123456")),
                    plugin("script", None, None),
                    plugin("made", Some("make -C src"), None),
                ],
                true,
                cx,
            )
        })
    })
    .unwrap();

    ask(cx, handle, &view, "notes");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm"), "the card is open; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("plugin-confirm-build") && boxes.has("plugin-confirm-from"), "both lines are drawn; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("plugins asking build: cargo build --release"), "{told}");
    assert!(told.contains("plugins asking from: https://example.com/owner/notes.git at 0123456"), "{told}");

    ask(cx, handle, &view, "script");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm"), "the card is open");
    assert!(!boxes.has("plugin-confirm-build") && !boxes.has("plugin-confirm-from"), "a plugin with neither gets the card it had");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking: turn on script") && !told.contains("plugins asking build") && !told.contains("plugins asking from"), "{told}");

    ask(cx, handle, &view, "made");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-build") && !boxes.has("plugin-confirm-from"), "no line where the data is not there");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking build: make -C src") && !told.contains("plugins asking from"), "{told}");
}
