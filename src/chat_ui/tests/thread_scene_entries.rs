//! A plugin's scene in the list of backgrounds of an empty Thread (`chat_ui::backdrops`, b2695): it is one entry more under its own key (`plugin-id/scene-id`, an owned string) that is drawn from
//! DATA, the list is the five of ours and then the registry of the scenes of the plugins that are on, a key is found LATE (when the Thread is drawn), and the slot that the Threads read holds
//! the KEY, not a place in a list that changes as plugins come and go. A key whose plugin is off draws the field of letters and the setting keeps the key as it was written.

use crate::chat_ui::backdrops::{self, Draw, LIST, Name};
use crate::chat_ui::glyph_field::{background, set_background};
use crate::config::ThreadBackground;
use crate::plugin_host::{ApprovalStore, discover_one};
use crate::plugin_scenes::{SceneData, scenes_on};
use crate::testkit::scratch::Scratch;
use std::sync::Arc;

/// The scenes given to the list for the length of a test, and none (the field of letters, the five) when the guard goes: a thread that a test leaves a registry on is the next test's.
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
        set_background(ThreadBackground::Glyphs);
    }
}

#[test]
fn a_plugins_scene_is_one_entry_more_in_the_list_under_its_own_key_and_is_drawn_from_data() {
    let _given = Given::scenes(&[("forest", "dawn", "Forest dawn"), ("forest", "night", "Forest night")]);
    let keys: Vec<String> = backdrops::all().iter().map(|entry| entry.key.to_string()).collect();
    assert_eq!(keys, ["glyphs", "off", "aurora", "dots", "dusk", "forest/dawn", "forest/night"], "the five of ours, then the scenes in the order the plugins gave them");
    assert_eq!(LIST.len(), 5, "the five of ours stay the one static list; the scenes are the registry's");

    let entry = backdrops::find("forest/dawn").expect("a scene is found by its key");
    assert_eq!(&*entry.key, "forest/dawn");
    assert!(matches!(entry.name, Name::Plugin(_)), "its name is the plugin's own words: the window has no row of a table for them");
    assert_eq!(&*entry.label(), "Forest dawn", "and they are shown as they were written");
    assert_eq!(entry.setting(), ThreadBackground::Scene("forest/dawn".to_string()), "the setting that picks it is its key");
    assert_eq!(backdrops::of(entry.setting()).key, entry.key, "and the entry is found by that setting");
    let Draw::Scene(data) = &entry.draw else { panic!("a scene is drawn from data") };
    assert_eq!((data.key(), data.name.as_str(), data.layers.len()), ("forest/dawn".to_string(), "Forest dawn", 1), "the data is what the plugin gave");

    for unknown in ["forest/dusk", "other/dawn", "dawn", "forest", "forest/", "/dawn", ""] {
        assert!(backdrops::find(unknown).is_none(), "{unknown:?} names nothing in the list");
    }
    for ours in LIST.iter() {
        assert!(!matches!(ours.draw, Draw::Scene(_)) && matches!(ours.name, Name::Own(_)), "{}: ours are not scenes, and their names are the window's words", ours.key);
    }
}

#[test]
fn a_key_is_found_when_the_thread_is_drawn_and_one_that_finds_nothing_draws_the_field_and_stays_as_written() {
    let key = ThreadBackground::from_word("forest/dawn").expect("a key is read as it stands, whatever plugins there are");
    // The plugin is off: the list has no such entry, the Thread has the field of letters, the row ticks what is drawn, and the setting is not rewritten.
    assert!(matches!(backdrops::drawing(&key), Draw::Field), "a key that finds nothing draws the first entry");
    assert_eq!(&*backdrops::of(&key).key, "glyphs");
    assert_eq!(backdrops::shown(&key), ThreadBackground::Glyphs);
    assert_eq!(key.word(), "forest/dawn", "the key is as it was written");

    // The plugin comes on: the same key finds its scene, with no change of the setting.
    let _given = Given::scenes(&[("forest", "dawn", "Forest dawn")]);
    assert!(matches!(backdrops::drawing(&key), Draw::Scene(_)));
    assert_eq!(backdrops::shown(&key), key, "the row ticks the scene");

    // And off again: the field once more, and the key still there.
    backdrops::set_scenes(Vec::new());
    assert!(matches!(backdrops::drawing(&key), Draw::Field));
    assert_eq!(key.word(), "forest/dawn");
    assert_eq!(ThreadBackground::from_word("forest/dawn"), Some(key), "and the file's word is read the same");
}

#[test]
fn what_the_threads_draw_is_held_as_the_key_and_not_as_a_place_in_a_list_that_changes() {
    assert_eq!(background(), ThreadBackground::Glyphs, "a slot that was never set holds the field of letters");
    let key = ThreadBackground::Scene("forest/dawn".to_string());
    set_background(&key);
    let _given = Given::scenes(&[("aaa", "first", "First")]);
    assert_eq!(background(), key, "an entry that comes into the list before the scene does not move the setting to another background");
    backdrops::set_scenes(vec![Arc::new(SceneData::sample("forest", "dawn", "Forest dawn")), Arc::new(SceneData::sample("zzz", "last", "Last"))]);
    assert_eq!(background(), key, "nor does the scene's own place changing");
    assert!(matches!(backdrops::drawing(background()), Draw::Scene(data) if data.key() == "forest/dawn"));
    backdrops::set_scenes(Vec::new());
    assert_eq!(background(), key, "nor does the plugin's going off: the slot keeps the key");
    assert!(matches!(backdrops::drawing(background()), Draw::Field), "the Thread draws the field for as long");

    set_background(ThreadBackground::Dusk);
    assert_eq!(background(), ThreadBackground::Dusk, "one of the five is held as it is");
}

#[test]
fn a_plugin_that_is_turned_off_and_on_again_gives_the_scene_back_to_a_choice_that_never_left() {
    // The files are real: `scenes_on` reads a folder as the window does, and what it finds is what the list is given.
    let root = Scratch::new("scenes-off-on");
    root.create();
    let dir = root.join("forest");
    std::fs::create_dir_all(&dir).expect("the plugin's folder");
    std::fs::write(
        dir.join("plugin.toml"),
        format!(
            "id = \"forest\"\nname = \"Forest\"\nversion = \"0.1.0\"\nprotocol = 1\ncapabilities = [\"places\"]\n[engines]\ncursio = \"{}\"\n[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\n[[backgrounds.layers]]\npicture = \"sky.png\"\n",
            crate::plugin_proto::BACKGROUNDS_SINCE
        ),
    )
    .expect("the manifest");
    // The start of a PNG whose header says 1 by 1: a layer is held to the size that its header says (`plugin_scenes::read_layer`).
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1]);
    std::fs::write(dir.join("sky.png"), png).expect("the picture");
    let mut approvals = ApprovalStore::default();
    approvals.approve("forest", discover_one("forest", &dir).manifest_sha256.as_deref().expect("a manifest"), "test", 1);
    let _given = Given::scenes(&[]);
    let give = |enabled: &[&str]| {
        let enabled: Vec<String> = enabled.iter().map(|id| id.to_string()).collect();
        backdrops::set_scenes(scenes_on(&root, &enabled, &approvals, false).scenes.into_iter().map(Arc::new).collect());
    };

    // What the file said at the start: the key, as it was written, before the plugin is on or not.
    let key = ThreadBackground::from_word("forest/dawn").expect("a key is read as it stands");
    assert!(matches!(backdrops::drawing(&key), Draw::Field), "the plugin is not on yet: the field of letters");

    give(&["forest"]);
    assert!(matches!(backdrops::drawing(&key), Draw::Scene(data) if data.layers.len() == 1 && data.name == "Forest dawn"), "turned on, the same key draws the scene that the files gave");
    assert_eq!(backdrops::shown(&key), key, "and the row ticks it");

    give(&[]);
    assert!(matches!(backdrops::drawing(&key), Draw::Field), "turned off, the field of letters");
    assert_eq!(key, ThreadBackground::from_word("forest/dawn").expect("still a key"), "the choice is not lost: nothing wrote the file");
    assert_eq!(key.word(), "forest/dawn");

    give(&["forest"]);
    assert!(matches!(backdrops::drawing(&key), Draw::Scene(_)), "turned on again, the scene is back with no choice made");
}
