//! What the window keeps of how a layer goes with the session and of how a scene answers the hand (`plugin_scenes::read_layer`, `read_scene`), and what the scenes that ship say of both: each number held to
//! its bounds, a word of the manifest that names no answer refused, and every shipped scene naming one answer to the hand and going with the work.

use super::*;
use crate::config::Config;
use crate::plugin_host::ApprovalStore;
use crate::plugin_included::{self, Roots};
use crate::plugin_proto::{LayerAnswer, PluginBackgroundSpec, PointerAnswer};
use crate::testkit::scratch::Scratch;
use std::fs;

/// The start of a PNG whose header says one pixel by one: all that the reader looks at of a picture.
fn png_of_one_pixel() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&1u32.to_be_bytes());
    bytes.extend_from_slice(&1u32.to_be_bytes());
    bytes
}

fn read(answer: Option<LayerAnswer>) -> SceneLayer {
    let root = Scratch::new("scene-answer");
    root.create();
    let dir = root.join("sea");
    fs::create_dir_all(&dir).expect("the plugin's folder");
    fs::write(dir.join("fish.png"), png_of_one_pixel()).expect("the picture");
    let inside = fs::canonicalize(&dir).expect("the folder");
    read_layer(&inside, &PluginBackgroundLayer { picture: "fish.png".to_string(), depth: 1.0, opacity: None, motion: None, bleed: None, answer, frame: None, follows: None, strokes: None }).expect("a layer that reads")
}

#[test]
fn a_layer_that_says_nothing_answers_nothing_and_one_that_does_keeps_what_it_said() {
    assert_eq!(read(None).answer, LayerAnswer::default());
    let said = LayerAnswer { busy: 1.5, waiting: 0.3, lure: 0.04 };
    assert_eq!(read(Some(said)).answer, said);
}

#[test]
fn every_number_of_an_answer_is_held_to_its_bounds_and_one_that_is_no_number_says_nothing() {
    let wild = read(Some(LayerAnswer { busy: 90.0, waiting: 7.0, lure: 3.0 })).answer;
    assert_eq!((wild.busy, wild.waiting, wild.lure), (MAX_BUSY, 1.0, MAX_LURE));
    let low = read(Some(LayerAnswer { busy: -90.0, waiting: -7.0, lure: -3.0 })).answer;
    assert_eq!((low.busy, low.waiting, low.lure), (MIN_BUSY, -1.0, 0.0), "a layer cannot be made to stand still or to go back, and cannot lean away from a morsel");
    let none = read(Some(LayerAnswer { busy: f32::NAN, waiting: f32::INFINITY, lure: f32::NEG_INFINITY })).answer;
    assert_eq!((none.busy, none.waiting, none.lure), (0.0, 0.0, 0.0));
}

/// A layer with no picture: the carrier of a creature's way or of a pen, which only has a table of motion (one that goes and comes back, for a loop that ends where it began).
fn carrier(answer: Option<LayerAnswer>) -> SceneLayer {
    use crate::plugin_proto::{LayerMotion, MotionEase, MotionKey};
    let keys = vec![MotionKey { at: 0.0, ..MotionKey::default() }, MotionKey { at: 1.0, x: 0.5, ..MotionKey::default() }];
    let motion = LayerMotion { period: 20.0, ease: MotionEase::Linear, steps: 0, alternate: true, phase: 0.0, keys, pivot: None };
    let layer = PluginBackgroundLayer { picture: String::new(), depth: 1.0, opacity: None, motion: Some(motion), bleed: None, answer, frame: None, follows: None, strokes: None };
    read_layer(Path::new("/nowhere"), &layer).expect("a layer that only carries others and has a table")
}

#[test]
fn a_layer_with_no_picture_keeps_what_it_says_of_the_work_and_of_a_morsel_held_to_the_same_bounds() {
    assert_eq!(carrier(None).answer, LayerAnswer::default());
    let said = LayerAnswer { busy: 1.0, waiting: 0.0, lure: 0.06 };
    assert_eq!(carrier(Some(said)).answer, said, "a creature's way goes quicker with the work and leans to a morsel, with its pieces");
    let wild = carrier(Some(LayerAnswer { busy: 90.0, waiting: 7.0, lure: 3.0 })).answer;
    assert_eq!((wild.busy, wild.waiting, wild.lure), (MAX_BUSY, 1.0, MAX_LURE));
    let none = carrier(Some(LayerAnswer { busy: f32::NAN, waiting: f32::INFINITY, lure: f32::NEG_INFINITY })).answer;
    assert_eq!((none.busy, none.waiting, none.lure), (0.0, 0.0, 0.0));
}

#[test]
fn a_scene_blends_and_reacts_by_what_its_layers_answer_and_one_that_answers_nothing_does_neither() {
    let mut scene = SceneData::sample("sea", "reef", "Reef");
    assert!(!scene.reacts() && !scene.blends());
    scene.layers.push(read(Some(LayerAnswer { lure: 0.04, ..LayerAnswer::default() })));
    assert!(scene.reacts() && scene.blends(), "a layer that leans to a morsel is posed even with no table of motion");
    scene.layers.clear();
    scene.layers.push(read(Some(LayerAnswer { busy: 1.0, ..LayerAnswer::default() })));
    assert!(scene.reacts(), "a layer that goes quicker with the work answers it");
    assert!(!scene.blends(), "but with no table of motion it has nothing to pose: it is the window's clock that it needs");
}

#[test]
fn the_manifest_names_an_answer_to_the_hand_by_one_of_four_words_and_no_other_is_read() {
    for (word, kind) in [("ripples", PointerAnswer::Ripples), ("lure", PointerAnswer::Lure), ("grains", PointerAnswer::Grains), ("sparkle", PointerAnswer::Sparkle)] {
        let spec: PluginBackgroundSpec = toml::from_str(&format!("id = \"s\"\nname = \"S\"\npointer = \"{word}\"\n")).expect("a word that names an answer");
        assert_eq!(spec.pointer, Some(kind));
    }
    assert_eq!(toml::from_str::<PluginBackgroundSpec>("id = \"s\"\nname = \"S\"\n").expect("no answer").pointer, None, "a manifest that does not say has none: the scene is as it was");
    for word in ["fireworks", "RIPPLES", "", "sound"] {
        assert!(toml::from_str::<PluginBackgroundSpec>(&format!("id = \"s\"\nname = \"S\"\npointer = \"{word}\"\n")).is_err(), "{word:?} is no answer to the hand");
    }
}

/// Every scene that the two plugins ship, read the way the window reads them.
fn shipped() -> Vec<SceneData> {
    let scratch = Scratch::new("scenes-answers");
    let own = scratch.create().join("own");
    fs::create_dir_all(&own).expect("the person's folder");
    let plugins = crate::testkit::tree::root().join("plugins");
    let roots = Roots { own, included: Some(plugins.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(plugins.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    found.scenes.into_iter().filter(|scene| ["open-scenes", "project-grounds"].contains(&scene.plugin.as_str())).collect()
}

#[test]
fn every_scene_that_ships_names_one_answer_to_the_hand_and_goes_with_the_work() {
    let scenes = shipped();
    assert_eq!(scenes.len(), 50, "twenty Open Scenes in parts, eighteen more that a program draws, and twelve Project Grounds: {:?}", scenes.iter().map(SceneData::key).collect::<Vec<_>>());
    // A scene that a program draws answers the hand and goes with the work by its program, and has one still picture and no layers to move, so what is asked of the others is not asked of it.
    for scene in scenes.iter().filter(|scene| scene.shader.is_none()) {
        assert!(scene.pointer.is_some(), "{} names no answer to the hand", scene.key());
        assert!(scene.layers.iter().any(|layer| layer.motion.is_some() && layer.answer.busy > 0.0), "{} has no layer that goes quicker with the work", scene.key());
        for layer in &scene.layers {
            if layer.answer.lure > 0.0 {
                assert_eq!(scene.pointer, Some(PointerAnswer::Lure), "{}: a layer leans to a morsel that its scene never drops", scene.key());
                assert!(layer.motion.is_some(), "{}: a creature that leans is one that swims", scene.key());
            }
            assert!(layer.answer.busy >= MIN_BUSY && layer.answer.busy <= MAX_BUSY && layer.answer.lure <= MAX_LURE);
        }
    }
    let by = |kind: PointerAnswer| scenes.iter().filter(|scene| scene.pointer == Some(kind)).count();
    assert!(by(PointerAnswer::Ripples) > 0 && by(PointerAnswer::Lure) > 0 && by(PointerAnswer::Grains) > 0 && by(PointerAnswer::Sparkle) > 0, "each of the four answers is some scene's");
}

#[test]
fn the_scenes_that_wait_glow_where_stars_and_lights_are_and_the_creatures_of_the_lure_scenes_lean() {
    let scenes = shipped();
    let scene = |key: &str| scenes.iter().find(|scene| scene.key() == key).unwrap_or_else(|| panic!("{key} ships"));
    assert!(scene("open-scenes/braille-stars").layers.iter().any(|layer| layer.answer.waiting > 0.0), "stars brighten in the breath of waiting");
    assert!(scene("open-scenes/night-reef").layers.iter().any(|layer| layer.answer.waiting > 0.0), "and the glow of a reef");
    assert!(scene("open-scenes/koi-mosaic").layers.iter().filter(|layer| layer.answer.lure > 0.0).count() >= 2, "both koi lean to a morsel");
    assert!(scene("open-scenes/night-reef").layers.iter().filter(|layer| layer.answer.lure > 0.0).count() >= 1);
    assert!(scene("project-grounds/dunes").pointer == Some(PointerAnswer::Grains) && scene("open-scenes/dither-dunes").pointer == Some(PointerAnswer::Grains), "sand is poured");
}

#[test]
fn a_ground_has_no_light_of_its_own_so_its_hills_let_its_sky_through_in_the_breath_of_waiting() {
    for scene in shipped().iter().filter(|scene| scene.plugin == "project-grounds") {
        let moving: Vec<_> = scene.layers.iter().filter(|layer| layer.motion.is_some()).collect();
        assert!(!moving.is_empty(), "{} has hills that drift", scene.key());
        for layer in moving {
            assert!(layer.answer.waiting < 0.0 && layer.answer.waiting >= -1.0, "{}: a hill that drifts lets the sky through while the person is waited for", scene.key());
        }
        assert!(scene.layers.iter().filter(|layer| layer.motion.is_none()).all(|layer| layer.answer.waiting == 0.0), "{}: the sky itself stands as it is", scene.key());
    }
}
