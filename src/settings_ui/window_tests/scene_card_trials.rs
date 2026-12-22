//! The card of the scenes and a copy of a plugin that is not on yet: what an agent changed in the copy is a tile beside the original's, it is behind the Thread only while the card points at it, choosing it
//! writes nothing and asks for the review that turns the copy on, and the link in the head asks for an agent for the plugin that stands, or for a new look where none does.

use super::scene_card_small::{Given, card_in_a_window, settle};
use super::*;
use crate::chat_ui::backdrops::{self, Draw};
use crate::chat_ui::scene_card::{Choice, SceneCard, SceneCardEvent, Scope, ThreadFront, changes};
use crate::config::ThreadBackground;
use crate::plugin_scenes::SceneData;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

/// A scene of a copy that is not on, given to the list for the length of a test, and none when the guard goes. It is the scene of a plugin that is on, under the id of another plugin: its pictures are drawn.
struct Tried;

impl Tried {
    fn like(original: &Arc<SceneData>, plugin: &str) -> Tried {
        backdrops::set_trials(vec![Arc::new(SceneData { plugin: plugin.to_string(), ..SceneData::clone(original) })]);
        Tried
    }
}

impl Drop for Tried {
    fn drop(&mut self) {
        backdrops::set_trials(Vec::new());
        backdrops::set_preview(None);
    }
}

fn described(cx: &mut TestAppContext, card: &Entity<SceneCard>) -> String {
    cx.update(|cx| card.read(cx).describe())
}

/// What the card tells the window, as short words, in the order it said them.
fn heard(cx: &mut TestAppContext, card: &Entity<SceneCard>) -> Rc<RefCell<Vec<String>>> {
    let told = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = told.clone();
    cx.update(|cx| {
        cx.subscribe(card, move |_, event: &SceneCardEvent, _| {
            sink.borrow_mut().push(match event {
                SceneCardEvent::Try(Some(setting)) => format!("try {}", setting.word()),
                SceneCardEvent::Try(None) => "try nothing".to_string(),
                SceneCardEvent::Save(_) => "save".to_string(),
                SceneCardEvent::Close => "close".to_string(),
                SceneCardEvent::SaveThread { .. } => "save thread".to_string(),
                SceneCardEvent::FollowProject { .. } => "follow project".to_string(),
                // The choice that goes with it is the one the card writes for that scene, for every Thread or for the Thread that the card is on: what the window keeps for the answer to the review.
                SceneCardEvent::Trial { plugin, key, then } => {
                    let setting = ThreadBackground::Scene(key.clone());
                    let kept = if *then == Choice::File(changes(setting.clone(), Scope::All, None)) {
                        "as chosen"
                    } else if *then == (Choice::Thread { thread: "thread-seven".to_string(), setting }) {
                        "for the thread"
                    } else {
                        "other"
                    };
                    format!("trial {plugin} {key} {kept}")
                }
                SceneCardEvent::Make => "make".to_string(),
                SceneCardEvent::Change(plugin) => format!("change {plugin}"),
            })
        })
        .detach()
    });
    told
}

#[gpui_kit::test]
fn the_scene_of_a_copy_that_is_off_is_a_tile_beside_the_originals_and_choosing_it_writes_nothing_and_asks_for_the_review(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-trial");
    let original = given.plugin.scenes[1].clone();
    let copy_key = format!("demo-copy/{}", original.id);
    let _tried = Tried::like(&original, "demo-copy");
    let (_guard, handle, card) = card_in_a_window(cx);
    settle(cx, handle);
    let said = described(cx, &card);
    assert!(said.contains(&copy_key) && said.contains(&original.key()), "the copy's scene stands beside the original's: {said}");
    let names = said.lines().find(|line| line.contains("scene card names:")).expect("the names");
    assert!(names.contains("(demo-copy)"), "two scenes named alike say which plugin each is of: {names}");

    let told = heard(cx, &card);
    let at = backdrops::all_for_card().iter().position(|entry| entry.key == copy_key).expect("the tile is in the card's list");
    cx.update(|cx| card.update(cx, |card, cx| card.point_at(at, cx)));
    // The window wears what the card tries, as the shell does it; the scene of the copy is drawn from now, and only while it is tried.
    let setting = ThreadBackground::Scene(copy_key.clone());
    backdrops::set_preview(Some(setting.clone()));
    assert!(matches!(backdrops::drawing(&setting), Draw::Scene(_)), "the scene is drawn while the card points at it");
    cx.update(|cx| card.update(cx, |card, cx| card.choose(at, cx)));
    assert_eq!(
        *told.borrow(),
        [format!("try {copy_key}"), format!("trial demo-copy {copy_key} as chosen")],
        "choosing it asks for the review and writes nothing, and hands over the very choice that was made for the window to keep"
    );

    backdrops::set_preview(None);
    assert!(matches!(backdrops::drawing(&setting), Draw::Field), "a setting that names it draws nothing of it: the copy is not on");
    assert!(backdrops::find(&copy_key).is_none(), "and no key finds it");
}

#[gpui_kit::test]
fn a_scene_of_a_copy_that_is_off_picked_for_this_thread_hands_over_the_choice_of_that_thread_and_writes_nothing(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-trial-thread");
    let original = given.plugin.scenes[1].clone();
    let copy_key = format!("demo-copy/{}", original.id);
    let _tried = Tried::like(&original, "demo-copy");
    let (_guard, handle, card) = card_in_a_window(cx);
    settle(cx, handle);
    cx.update(|cx| {
        card.update(cx, |card, cx| {
            card.set_thread(Some(ThreadFront { id: "thread-seven".to_string(), own: None }), cx);
            card.choose_scope(Scope::Thread, cx);
        })
    });
    settle(cx, handle);

    let told = heard(cx, &card);
    let at = backdrops::all_for_card().iter().position(|entry| entry.key == copy_key).expect("the tile is in the card's list");
    cx.update(|cx| card.update(cx, |card, cx| card.choose(at, cx)));
    assert_eq!(
        *told.borrow(),
        [format!("trial demo-copy {copy_key} for the thread")],
        "the choice that waits for the review is the Thread's own, so that the answer to it gives the Thread its scene and no other Thread"
    );
}

#[gpui_kit::test]
fn a_scene_that_the_list_has_already_is_not_given_twice_by_the_copies(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-trial-twice");
    let original = given.plugin.scenes[0].clone();
    let key = original.key();
    let (_guard, handle, card) = card_in_a_window(cx);
    settle(cx, handle);
    let before = described(cx, &card);
    assert!(!before.contains("demo-copy"), "{before}");
    // A copy that was turned on has its scenes in the list already: the same key is not a tile twice.
    let _tried = Tried::like(&original, &original.plugin);
    cx.update(|cx| card.update(cx, |card, cx| card.scenes_changed(cx)));
    settle(cx, handle);
    let after = described(cx, &card);
    assert_eq!(after.matches(&key).count(), before.matches(&key).count(), "the key is listed as often as it was: {after}");
}

#[gpui_kit::test]
fn the_link_in_the_head_asks_for_the_plugin_that_stands_and_for_a_new_look_where_none_does(cx: &mut TestAppContext) {
    let given = Given::scenes("scene-card-agent-link");
    let key = given.plugin.scenes[0].key();
    let plugin = given.plugin.scenes[0].plugin.clone();
    let (_guard, handle, card) = card_in_a_window(cx);
    settle(cx, handle);
    let told = heard(cx, &card);

    assert!(described(cx, &card).contains("scene card agent: make"), "the field of letters stands: a new look is what the link asks for");
    cx.update(|cx| card.update(cx, |card, cx| card.ask_agent(cx)));

    cx.update(|cx| card.update(cx, |card, cx| card.set_general(ThreadBackground::Scene(key.clone()), cx)));
    assert!(described(cx, &card).contains(&format!("scene card agent: change {plugin}")), "a scene of a plugin stands: that plugin is what the link asks for");
    cx.update(|cx| card.update(cx, |card, cx| card.ask_agent(cx)));
    assert_eq!(*told.borrow(), ["make", &format!("change {plugin}")]);
}
