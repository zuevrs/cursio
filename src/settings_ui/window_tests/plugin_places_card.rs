//! The card that asks `Turn on "X"?` says which places of the window a plugin may fill when it declared `places` (b2702): one dim line, `Places: ...`, with the quiet words `declared, enforced`,
//! written from the table that the host checks (every place of the table is in it), and the line `Declares: ...` keeps only the words that Cursio does not keep. A plugin that did not declare
//! the word gets the card it had.

use super::*;
use crate::plugin_host::places;
use crate::plugin_proto::{PluginStatus, PluginSummary};

fn plugin(id: &str, capabilities: &[&str]) -> PluginSummary {
    PluginSummary { id: id.into(), name: id.into(), status: PluginStatus::Off, capabilities: capabilities.iter().map(|word| word.to_string()).collect(), ..Default::default() }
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
fn the_card_says_the_places_a_plugin_may_fill_from_the_table_and_that_the_word_is_enforced_and_only_where_it_was_declared(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    let list = vec![plugin("looks", &["places"]), plugin("mixed", &["panes.read", "places"]), plugin("notes", &["panes.read"]), plugin("script", &[])];
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(list, true, cx))).unwrap();

    // The word alone: the places line, and nothing that is only declared.
    ask(cx, handle, &view, "looks");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm") && boxes.has("plugin-confirm-places"), "the card is open and says the places; drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("plugin-confirm-declares"), "it declares nothing that is not kept");
    let told = said(cx, &view);
    // Mended to the new fact (b2607): the table has two rows more, so the literal sentence that stood here (a pin of the words of the card) is deleted; the line is the table's own words in its order.
    let words = places::TABLE.iter().map(|place| place.what).collect::<Vec<_>>().join(", ");
    assert!(told.contains(&format!("plugins asking places: {words} (declared, enforced)")), "{told}");
    for place in &places::TABLE {
        assert!(told.contains(place.what), "the line is written from the table, and `{}` is a row of it: {told}", place.id);
    }
    assert!(!told.contains("plugins asking declares"), "{told}");

    // With another word: each in its own line, and the one that is kept is not said to be unkept.
    ask(cx, handle, &view, "mixed");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("plugin-confirm-declares") && boxes.has("plugin-confirm-places"), "drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let told = said(cx, &view);
    assert!(told.contains("plugins asking declares: panes.read (declared, not enforced)"), "{told}");
    assert!(told.contains("plugins asking places: ") && !told.contains("places (declared, not enforced)") && !told.contains("panes.read, places"), "{told}");

    // Other words only, or none: no line of places.
    for id in ["notes", "script"] {
        ask(cx, handle, &view, id);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("plugin-confirm") && !boxes.has("plugin-confirm-places"), "{id}: a plugin that did not declare the word gets the card it had");
        let told = said(cx, &view);
        assert!(!told.contains("plugins asking places"), "{id}: {told}");
    }
}
