//! What the window keeps of a layer's opacity and table of motion when it reads a scene (`plugin_scenes::read_layer`): the opacity at rest held between nothing and the whole, and a table that the window could
//! not work out kept out, so that the layer stands where it lies. The manifest's own check refuses such a table when the plugin is turned on; a manifest that was built by hand is not trusted to have passed it.

use super::*;
use crate::plugin_proto::{LayerMotion, MotionEase, MotionKey};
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

fn drift(period: f32) -> LayerMotion {
    LayerMotion {
        period,
        ease: MotionEase::Smooth,
        steps: 0,
        alternate: true,
        phase: 0.25,
        keys: vec![MotionKey { at: 0.0, x: 0.0, y: 0.0, opacity: None, ..MotionKey::default() }, MotionKey { at: 1.0, x: 0.04, y: 0.0, opacity: None, ..MotionKey::default() }],
        pivot: None,
    }
}

fn read(opacity: Option<f32>, motion: Option<LayerMotion>) -> SceneLayer {
    let root = Scratch::new("scene-motion");
    root.create();
    let dir = root.join("forest");
    fs::create_dir_all(&dir).expect("the plugin's folder");
    fs::write(dir.join("cloud.png"), png_of_one_pixel()).expect("the picture");
    let inside = fs::canonicalize(&dir).expect("the folder");
    read_layer(&inside, &PluginBackgroundLayer { picture: "cloud.png".to_string(), depth: 1.0, opacity, motion, bleed: None, answer: None, frame: None, follows: None, strokes: None }).expect("a layer that reads")
}

#[test]
fn a_layer_keeps_the_opacity_it_has_at_rest_held_between_nothing_and_the_whole() {
    assert_eq!(read(None, None).rest, 1.0, "a layer that says nothing shows whole");
    assert_eq!(read(Some(0.4), None).rest, 0.4);
    assert_eq!(read(Some(0.0), None).rest, 0.0, "a layer that only a moving scene shows");
    assert_eq!(read(Some(7.0), None).rest, 1.0);
    assert_eq!(read(Some(-1.0), None).rest, 0.0);
    assert_eq!(read(Some(f32::NAN), None).rest, 0.0, "a number that is no number shows nothing");
}

#[test]
fn a_table_that_holds_is_kept_with_what_it_says_and_one_that_does_not_leaves_the_layer_where_it_lies() {
    let kept = read(Some(0.4), Some(drift(40.0))).motion.expect("a table that holds");
    assert_eq!((kept.period, kept.phase, kept.keys.len()), (40.0, 0.25, 2));
    assert!(read(None, Some(drift(0.5))).motion.is_none(), "a loop of half a second is not one the window works out");
    let mut round = drift(40.0);
    round.alternate = false;
    assert!(read(None, Some(round)).motion.is_none(), "a loop that does not come back to where it began has a seam");
    let mut far = drift(40.0);
    far.keys[1].x = 5.0;
    assert!(read(None, Some(far)).motion.is_none(), "a key that takes the picture further than it is wide");
}

#[test]
fn a_scene_blends_and_moves_by_what_its_layers_kept() {
    let mut scene = SceneData::sample("forest", "dawn", "Dawn");
    assert!(!scene.blends() && !scene.moves());
    scene.layers.push(read(Some(0.0), Some(drift(40.0))));
    assert!(scene.blends() && scene.moves());
    scene.answers.pace = Pace::Off;
    assert!(scene.blends() && !scene.moves(), "the person turned the motion off: the layers stay as they are composed");
}
