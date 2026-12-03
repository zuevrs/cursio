//! A scene that names a program of the app (`shader`), says which kind of window it is made for (`dark`) and which scene is its twin for the other kind (`twin`): the manifest's words are read as they are
//! written, a name that is not a plain id is dropped (the scene is then its still picture), and nothing else about the scene changes.

use super::*;
use crate::plugin_host::parse_manifest;
use crate::plugin_proto::BACKGROUNDS_SINCE;
use crate::testkit::scratch::Scratch;
use std::fs;

/// The start of a PNG whose header says 1 by 1: all that a layer is asked to be.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1]);
    bytes
}

fn read(extra: &str) -> SceneData {
    let root = Scratch::new("scene-program");
    root.create();
    let dir = root.join("sheet");
    fs::create_dir_all(&dir).expect("the plugin's folder");
    fs::write(dir.join("still.png"), png()).expect("the still");
    let text = format!(
        "id = \"sheet\"\nname = \"sheet\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n[[backgrounds]]\nid = \"one\"\nname = \"One\"\n{extra}[[backgrounds.layers]]\npicture = 'still.png'\n"
    );
    let manifest = parse_manifest(&text, "sheet").unwrap_or_else(|why| panic!("{text:?}: {why}"));
    let found = read_pack(&manifest, &dir);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    found.scenes.into_iter().next().expect("one scene")
}

#[test]
fn a_scene_that_names_a_program_and_a_dark_window_is_read_with_both() {
    let scene = read("shader = \"semicolony\"\ndark = true\n");
    assert_eq!(scene.shader.as_deref(), Some("semicolony"));
    assert_eq!(scene.dark, Some(true));
}

#[test]
fn a_scene_that_says_nothing_has_no_program_no_kind_of_window_and_no_twin() {
    let scene = read("");
    assert_eq!(scene.shader, None);
    assert_eq!(scene.dark, None, "not said is not light: the card measures the picture of such a scene");
    assert_eq!(scene.twin, None);
    assert_eq!(read("dark = false\n").dark, Some(false), "light is a word of its own");
}

#[test]
fn a_twin_is_the_plain_id_of_another_scene_and_a_word_that_is_not_one_is_left_out() {
    assert_eq!(read("twin = \"one-night\"\n").twin.as_deref(), Some("one-night"));
    assert_eq!(read("twin = \"  one-night \"\n").twin.as_deref(), Some("one-night"), "the blanks at the ends of an id are not part of it");
    for bad in ["One Night", "../one", "one/night", "", "  "] {
        assert_eq!(read(&format!("twin = \"{bad}\"\n")).twin, None, "{bad:?}");
    }
}

#[test]
fn a_program_name_that_is_not_a_plain_id_is_left_out_and_the_scene_stays_a_still_picture() {
    for bad in ["Semicolony", "semi colony", "../semicolony", "semicolony/x", "", "  "] {
        let scene = read(&format!("shader = \"{bad}\"\n"));
        assert_eq!(scene.shader, None, "{bad:?}");
        assert_eq!(scene.layers.len(), 1, "the scene is whole all the same");
    }
    assert_eq!(read("shader = \"  semicolony \"\n").shader.as_deref(), Some("semicolony"), "the blanks at the ends of a name are not part of it");
}

#[test]
fn a_program_in_a_manifest_is_not_a_reason_for_the_scene_to_move_by_its_layers() {
    let scene = read("shader = \"field-lines\"\n");
    assert!(!scene.moves() && !scene.blends() && !scene.reacts() && !scene.travels(), "the program moves the picture, the layers stay where they are");
}
