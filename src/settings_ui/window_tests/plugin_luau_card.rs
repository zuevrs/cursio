//! The card that asks `Turn on "X"?` for a plugin of kind `luau` (b2707): the code runs inside the window and no program is started, so the card
//! does not say where a program runs with the user's access. The tests read which parts are drawn and what the page says to a script, never
//! the words of the sentence (a word of the window is not pinned).

use super::*;
use crate::plugin_proto::{PluginKind, PluginStatus, PluginSummary};

fn plugin(id: &str, kind: PluginKind) -> PluginSummary {
    PluginSummary { id: id.into(), name: id.into(), status: PluginStatus::Off, kind, ..Default::default() }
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
fn the_card_of_a_luau_plugin_says_that_it_runs_in_the_window_and_a_program_keeps_the_card_it_had(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_plugins(vec![plugin("code", PluginKind::Luau), plugin("script", PluginKind::Process)], true, cx)
        })
    })
    .unwrap();

    ask(cx, handle, &view, "code");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm"), "the card is open; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("plugin-confirm-luau"), "the card of Luau code says where it runs; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugin-confirm-runs"), "no program is started, so there is no sentence about where one runs");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking runs: window"), "a script reads where the code runs: {told}");

    ask(cx, handle, &view, "script");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm"), "the card is open");
    assert!(boxes.has("plugin-confirm-runs") && !boxes.has("plugin-confirm-luau"), "a program gets the card it had");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking: turn on script") && !told.contains("plugins asking runs"), "{told}");
}
