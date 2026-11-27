//! The row `Scene` of a plugin's card on the Plugins page (A1145): which plugins have one. A plugin has it where the list of backgrounds has a scene that names the plugin, whatever else the plugin
//! declares in its `[[settings]]`; the five backgrounds of the window are no plugin's. The row in a window is `window_tests::scene_background_rows`.

use super::*;
use crate::chat_ui::backdrops;
use crate::plugin_scenes::SceneData;
use std::sync::Arc;

/// The scenes given to the list for the length of a test, and none when the guard goes: a registry that a test leaves is the next test's.
struct Given;

impl Given {
    fn scenes(list: &[(&str, &str, &str)]) -> Given {
        backdrops::set_scenes(list.iter().map(|(plugin, id, name)| Arc::new(SceneData::sample(plugin, id, name))).collect());
        Given
    }
}

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
    }
}

#[test]
fn a_plugin_has_the_row_scene_where_the_list_has_a_scene_that_names_it() {
    let _given = Given::scenes(&[("forest", "dawn", "Forest dawn"), ("forest", "night", "Forest night"), ("harbor", "fog", "Fog")]);
    let list = backdrops::all();
    assert!(scene_rows::gives_scenes(&list, "forest"), "a plugin that gives two scenes");
    assert!(scene_rows::gives_scenes(&list, "harbor"), "and one that gives one");
    assert!(!scene_rows::gives_scenes(&list, "notes"), "a plugin that gives none has no such row");
    assert!(!scene_rows::gives_scenes(&list, "fore"), "a plugin is its whole id, not the start of one");
    assert!(!scene_rows::gives_scenes(&list, ""), "and no id is no plugin");
}

#[test]
fn the_five_of_the_window_are_no_plugins_and_a_plugin_that_is_off_gives_no_scene() {
    let given = Given::scenes(&[("forest", "dawn", "Forest dawn")]);
    for ours in ["glyphs", "off", "aurora", "dots", "dusk", "project-grounds"] {
        assert!(!scene_rows::gives_scenes(&backdrops::all(), ours), "{ours} is not a plugin that gives a scene");
    }
    drop(given);
    assert!(!scene_rows::gives_scenes(&backdrops::all(), "forest"), "the registry holds the scenes of the plugins that are on: with it empty, no card has the row");
}
