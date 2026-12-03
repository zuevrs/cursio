//! The card of the scenes while a plugin comes or goes under it (b4917): its list was the backgrounds there were when it opened, so a plugin that was turned on while it stood open gave no tile, and one that
//! was taken away left a tile that stood for nothing. The plugin is the fixture of `scene_card` (two scenes).

use super::scene_card_small::{Given, card_in_a_window, settle};
use super::*;
use crate::chat_ui::backdrops;
use crate::chat_ui::scene_card::{SceneCard, SceneCardEvent};
use std::cell::RefCell;
use std::rc::Rc;

fn described(cx: &mut TestAppContext, card: &Entity<SceneCard>) -> String {
    cx.update(|cx| card.read(cx).describe())
}

/// The key of the background that stands and the key of the one that is pointed at, from what the card says of itself.
fn stands_and_pointed(text: &str) -> (String, String) {
    let line = text.lines().find(|line| line.contains("scene card: stands")).unwrap_or_else(|| panic!("the card says where it stands: {text}"));
    let rest = line.split("stands ").nth(1).expect("what stands");
    let (stands, rest) = rest.split_once(", pointed ").expect("what is pointed at");
    let (pointed, _) = rest.split_once(", tiles ").expect("the tiles");
    (stands.to_string(), pointed.to_string())
}

#[gpui_kit::test]
fn a_card_that_is_open_when_a_plugin_is_turned_on_gets_its_scenes_and_loses_them_when_it_is_taken_away(cx: &mut TestAppContext) {
    let (_guard, handle, card) = card_in_a_window(cx);
    settle(cx, handle);
    let before = described(cx, &card);
    assert!(!before.contains(crate::testkit::scene_plugin::PLUGIN), "no plugin gives a scene yet: {before}");

    // The plugin is turned on while the card stands open: the window tells the card after it has read the plugins again.
    let given = Given::scenes("scene-card-comes");
    let keys: Vec<String> = given.plugin.scenes.iter().map(|scene| scene.key()).collect();
    assert_eq!(keys.len(), 2);
    cx.update(|cx| card.update(cx, |card, cx| card.scenes_changed(cx)));
    settle(cx, handle);
    let with = described(cx, &card);
    for key in &keys {
        assert!(with.contains(key.as_str()), "{key} is a tile of the card now: {with}");
    }

    // Told again with nothing changed, the card is as it was, and the pointer is where it stood.
    cx.update(|cx| card.update(cx, |card, cx| card.scenes_changed(cx)));
    assert_eq!(stands_and_pointed(&described(cx, &card)), stands_and_pointed(&with));

    // The plugin is taken away: its tiles are gone.
    drop(given);
    cx.update(|cx| card.update(cx, |card, cx| card.scenes_changed(cx)));
    settle(cx, handle);
    let after = described(cx, &card);
    assert!(!after.contains(crate::testkit::scene_plugin::PLUGIN), "the plugin's tiles are gone: {after}");
    assert_eq!(stands_and_pointed(&after), stands_and_pointed(&before));
}

#[gpui_kit::test]
fn a_pointer_that_is_on_a_scene_whose_plugin_goes_is_taken_to_the_one_that_stands_and_what_was_tried_is_let_go(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-goes");
    let keys: Vec<String> = given.plugin.scenes.iter().map(|scene| scene.key()).collect();
    let (_guard, handle, card) = card_in_a_window(cx);
    settle(cx, handle);
    let told = Rc::new(RefCell::new(Vec::<bool>::new()));
    let sink = told.clone();
    cx.update(|cx| cx.subscribe(&card, move |_, event: &SceneCardEvent, _| sink.borrow_mut().push(matches!(event, SceneCardEvent::Try(None)))).detach());

    let at = backdrops::all().iter().position(|entry| entry.key == keys[0]).expect("the scene is in the list");
    cx.update(|cx| card.update(cx, |card, cx| card.point_at(at, cx)));
    let (stands, pointed) = stands_and_pointed(&described(cx, &card));
    assert_eq!(pointed, keys[0], "the pointer is on the scene");
    assert_ne!(stands, pointed);
    assert_eq!(*told.borrow(), [false], "what was tried is one background, and the window wears it");

    // The plugin that gave the scene is taken away while the pointer is on it.
    drop(given);
    cx.update(|cx| card.update(cx, |card, cx| card.scenes_changed(cx)));
    settle(cx, handle);
    let (stands, pointed) = stands_and_pointed(&described(cx, &card));
    assert_eq!(pointed, stands, "the pointer is on the one that stands now");
    assert_eq!(*told.borrow(), [false, true], "and what was tried is let go of: the window wears what the file says");
}
