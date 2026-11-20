//! Settings, Appearance: two plugins that give a scene of the same name (b2966). The list of the row `Empty Thread background` would have two rows that read alike, so each of the two says which plugin it is
//! from, and the rows that are not alike are as they were (`backdrops::labels`). The plugin is written into a folder by the test (`testkit::scene_plugin`); nothing of it runs.

use super::cursor_rows::into_view;
use super::*;
use crate::chat_ui::backdrops;
use crate::plugin_scenes::SceneData;
use crate::testkit::scene_plugin::{self, PALE, PLUGIN};
use std::sync::Arc;

/// The scenes that a test gave to the list, taken away when the guard goes: a registry that a test leaves is the next test's.
struct Given;

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
    }
}

/// The name that the list gives the row of a word: `thread-background-WORD`, made of the word's name as the chips make their slugs.
fn row_of(name: &str) -> String {
    format!("thread-background-{}", crate::probe::slug(name, || name.to_string()))
}

#[gpui_kit::test]
fn two_scenes_of_one_name_from_two_plugins_stand_in_the_list_with_their_plugins_named_and_the_other_rows_are_as_they_were(cx: &mut TestAppContext) {
    let fixture = scene_plugin::install("settings-scene-alike");
    let _given = Given;
    let (pale, night) = (fixture.scene(PALE), fixture.scene(scene_plugin::NIGHT));
    // A second plugin gives a scene with the very same name and pictures: the same data under another plugin's id.
    let twin = Arc::new(SceneData { plugin: "lake".to_string(), ..(*pale).clone() });
    backdrops::set_scenes(vec![pale.clone(), twin, night.clone()]);
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    into_view(cx, handle, &view, "select-thread-background");
    click(cx, handle, "select-thread-background");
    let boxes = drawn(cx, handle);
    let alike = |plugin: &str| row_of(&format!("{} ({plugin})", pale.name));
    assert!(boxes.has(&alike(PLUGIN)) && boxes.has(&alike("lake")), "each of the two names its plugin: {:?}", boxes.0.keys().filter(|name| name.starts_with("thread-background-")).collect::<Vec<_>>());
    assert!(!boxes.has(&row_of(&pale.name)), "and neither is left with the bare name that the other has");
    assert!(boxes.has(&row_of(&night.name)), "a scene that has no other of its name is called what its plugin wrote");
    assert!(boxes.has(&row_of("Glyphs")) && boxes.has(&row_of("Dusk")), "the five of the window are in the list as they were");
}
