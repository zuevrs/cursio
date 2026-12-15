//! A line of the catalogue says a state in a word and keeps its button for what can be done: a plugin that is here and up to date says that it is, with no button that cannot be pressed; one that is not
//! here has the button that puts it in, and one that has a newer version out has the button that updates it (`plugins_list.rs`).

use super::*;
use crate::plugin_install::CatalogEntry;
use crate::plugin_proto::{PluginStatus, PluginSummary};

fn entry(id: &str) -> CatalogEntry {
    CatalogEntry { id: id.into(), name: id.into(), description: format!("{id} does a thing"), source: format!("owner/{id}"), reference: None, tags: Vec::new(), catalog: "main".into() }
}

fn here(id: &str, behind: bool) -> PluginSummary {
    PluginSummary { id: id.into(), name: id.into(), status: PluginStatus::Off, behind, ..Default::default() }
}

#[gpui_kit::test]
fn an_entry_that_is_here_and_up_to_date_has_a_word_and_the_others_have_a_button(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.plugins.catalogs_loaded = true;
            view.plugins.catalog_entries = vec![entry("fresh"), entry("fresh-not"), entry("older")];
            view.set_plugins(vec![here("fresh", false), here("older", true)], true, cx);
        })
    })
    .unwrap();
    fold_open(cx, handle, &view, super::plugins_page::MORE_ID);
    let boxes = drawn(cx, handle);
    let drawn_names = || boxes.0.keys().collect::<Vec<_>>();
    assert!(boxes.has("catalog-installed-fresh"), "an entry that is here and up to date says so; drawn: {:?}", drawn_names());
    assert!(!boxes.has("catalog-install-fresh"), "and has no button to press; drawn: {:?}", drawn_names());
    assert!(boxes.has("catalog-install-fresh-not") && !boxes.has("catalog-installed-fresh-not"), "an entry that is not here has the button that puts it in; drawn: {:?}", drawn_names());
    assert!(boxes.has("catalog-install-older") && !boxes.has("catalog-installed-older"), "an entry that has a newer version out has the button that updates it; drawn: {:?}", drawn_names());
}
