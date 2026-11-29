//! Settings, Appearance: two plugins that give a scene of the same name (b2966). Two scenes that read alike would be told apart by nothing in the row `Empty Thread background`, so each of the two says which
//! plugin it is from where the row names it, and a scene or a word of ours that is not alike is named as it was (`backdrops::labels`; the card's own names are read in `scene_card.rs`). The plugin is written
//! into a folder by the test (`testkit::scene_plugin`); nothing of it runs.

use super::cursor_rows::into_view;
use super::*;
use crate::chat_ui::backdrops;
use crate::config::ThreadBackground;
use crate::plugin_scenes::SceneData;
use crate::testkit::scene_plugin::{self, NIGHT, PALE, PLUGIN};
use std::sync::Arc;

/// The scenes that a test gave to the list, taken away when the guard goes: a registry that a test leaves is the next test's.
struct Given;

impl Drop for Given {
    fn drop(&mut self) {
        backdrops::set_scenes(Vec::new());
    }
}

/// The name that the row gives the words of a background: `thread-background-name-WORD`, made of the word's name as the chips make their slugs.
fn row_of(name: &str) -> String {
    format!("thread-background-name-{}", crate::probe::slug(name, || name.to_string()))
}

/// What the row calls the words of the background that stands, for a file that has chosen `setting` (the picture and the button have names of their own, and are not among them).
fn named_in_the_row(cx: &mut TestAppContext, setting: ThreadBackground) -> Vec<String> {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config { thread_background: setting, ..Config::default() });
    into_view(cx, handle, &view, "thread-background-choose");
    drawn(cx, handle).0.keys().filter(|name| name.starts_with("thread-background-name-")).cloned().collect()
}

#[gpui_kit::test]
fn two_scenes_of_one_name_from_two_plugins_are_named_in_the_row_with_their_plugins_and_the_other_names_are_as_they_were(cx: &mut TestAppContext) {
    let fixture = scene_plugin::install("settings-scene-alike");
    let _given = Given;
    let (pale, night) = (fixture.scene(PALE), fixture.scene(NIGHT));
    // A second plugin gives a scene with the very same name and pictures: the same data under another plugin's id.
    let twin = Arc::new(SceneData { plugin: "lake".to_string(), ..(*pale).clone() });
    backdrops::set_scenes(vec![pale.clone(), twin.clone(), night.clone()]);
    let alike = |plugin: &str| row_of(&format!("{} ({plugin})", pale.name));
    assert_eq!(named_in_the_row(cx, ThreadBackground::Scene(pale.key())), [alike(PLUGIN)], "the first of the two names its plugin");
    assert_eq!(named_in_the_row(cx, ThreadBackground::Scene(twin.key())), [alike("lake")], "and the second names its own");
    assert_eq!(named_in_the_row(cx, ThreadBackground::Scene(night.key())), [row_of(&night.name)], "a scene that has no other of its name is called what its plugin wrote");
    assert_eq!(named_in_the_row(cx, ThreadBackground::Dusk), [row_of("Dusk")], "the words of ours are as they were");
}
