//! The card that asks `Turn on "X"?` says which languages of an answer a plugin may draw when it declared `blocks`: one dim line, `Blocks: ...`, with the quiet words `declared, enforced`, written
//! from what the plugin named, and the line `Declares: ...` keeps only the words that Cursio does not keep. A plugin that did not declare the word, or that names no language, gets the card it had.

use super::*;
use crate::plugin_proto::{PluginBlockSpec, PluginKind, PluginStatus, PluginSummary};

fn plugin(id: &str, capabilities: &[&str], langs: &[&str]) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: id.into(),
        kind: PluginKind::Luau,
        status: PluginStatus::Off,
        capabilities: capabilities.iter().map(|word| word.to_string()).collect(),
        blocks: langs.iter().map(|lang| PluginBlockSpec { lang: lang.to_string(), call: None }).collect(),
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
fn the_card_says_the_blocks_a_plugin_may_draw_and_that_the_word_is_enforced_and_only_where_it_was_declared(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let list = vec![
        plugin("charts", &["blocks"], &["metrics", "flow"]),
        plugin("mixed", &["panes.read", "blocks"], &["tests"]),
        plugin("wordless", &["panes.read"], &["metrics"]),
        plugin("empty", &["blocks"], &[]),
    ];
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();

    // The word alone: the line of the languages, and nothing that is only declared.
    ask(cx, handle, &view, "charts");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm") && boxes.has("plugin-confirm-blocks"), "the card is open and says the blocks; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugin-confirm-declares"), "the word is kept, so it is not said to be only declared");
    let told = said(cx, &view);
    assert!(told.contains("plugins asking blocks: metrics, flow (declared, enforced)"), "{told}");

    // With another word: each in its own line, and the one that is kept is not said to be unkept.
    ask(cx, handle, &view, "mixed");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-declares") && boxes.has("plugin-confirm-blocks"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("plugins asking declares: panes.read (declared, not enforced)"), "{told}");
    assert!(told.contains("plugins asking blocks: tests (declared, enforced)") && !told.contains("blocks (declared, not enforced)"), "{told}");

    // No word, or no language: no line of blocks.
    for id in ["wordless", "empty"] {
        ask(cx, handle, &view, id);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("plugin-confirm") && !boxes.has("plugin-confirm-blocks"), "{id}: a plugin that did not say it draws gets the card it had");
        let told = said(cx, &view);
        assert!(!told.contains("plugins asking blocks"), "{id}: {told}");
    }
}
